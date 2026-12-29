use std::{
    borrow::Cow,
    cell::LazyCell,
    collections::{HashMap, VecDeque},
    ops::Range,
    sync::Arc,
};

use fraction::{Fraction, Zero};
use naviz_parser::{
    config::{
        architecture::ArchitectureConfig,
        position::Position as Coordinates,
        visual::{
            LeftRightPosition, OperationConfigConfigConfig, TopBottomPosition, VisualConfig,
            ZoneConfigConfig,
        },
    },
    input::concrete::{AbsoluteTimeline, Instructions, SetupInstruction, TimedInstruction},
};
use naviz_state::{
    config::{
        AtomsConfig, Config, FontConfig, GridConfig, GridLegendConfig, HPosition, LegendConfig,
        LegendEntry, LegendSection, LineConfig, TimeConfig, TrapConfig, VPosition, ZoneConfig,
    },
    state::{AtomState, State},
};
use regex::Regex;

use crate::{
    color::Color,
    exact::{decimal, Exact},
    interpolator::{
        Constant, ConstantJerkFixedAverageVelocity, ConstantJerkFixedMaxVelocity,
        ConstantTransitionPoint, Endpoint, InterpolationFunction, Triangle,
    },
    position::{AtomPosition, InteractionRadius, Motion, Position},
    timeline::{Time, Timeline},
    to_float::ToFloat,
};

#[derive(Clone, Copy)]
struct Overlay(Color, f32);

impl InterpolationFunction<(), Overlay> for Triangle {
    const ENDPOINT: Endpoint = Endpoint::FROM;

    fn interpolate(&self, t: Time, (): (), from: Overlay, to: Overlay) -> Overlay {
        Overlay(
            self.interpolate(t, (), from.0, to.0),
            self.interpolate(t, (), from.1, to.1),
        )
    }
}

/// The timelines for a single atom
pub struct AtomTimelines {
    position: Timeline<(), AtomPosition, f32, ConstantJerkFixedAverageVelocity>,
    overlay: Timeline<(), Overlay, f32, Triangle>,
    shuttling: Timeline<ConstantTransitionPoint, bool, f32, Constant>,
}

impl AtomTimelines {
    /// Creates new AtomTimelines from the passed default values
    pub fn new(position: Position, overlay_color: Color, size: f32, shuttling: bool) -> Self {
        Self::with_position(
            AtomPosition(position.x.into(), position.y.into()),
            overlay_color,
            size,
            shuttling,
        )
    }

    fn with_position(
        position: AtomPosition,
        overlay_color: Color,
        size: f32,
        shuttling: bool,
    ) -> Self {
        Self {
            position: Timeline::new_with_interpolation(
                position,
                ConstantJerkFixedAverageVelocity(),
            ),
            overlay: Timeline::new(Overlay(overlay_color, size)),
            shuttling: Timeline::new(shuttling),
        }
    }

    /// Gets the values of these timelines at the passed time
    pub fn get(&self, time: Time) -> (Position, Color, f32, bool) {
        let AtomPosition(x, y) = self.position.get(time);
        let Overlay(color, size) = self.overlay.get(time);
        (
            Position {
                x: x as f32,
                y: y as f32,
            },
            color,
            size,
            self.shuttling.get(time),
        )
    }
}

/// An atom while the animator builds the playback timelines.
struct Atom<'a> {
    /// The atom identifier from the program.
    id: &'a str,
    /// The atom's motion at scheduled instruction times.
    motion: Motion,
    /// The atom's playback timelines.
    timelines: AtomTimelines,
}

/// The playback timelines and static [Config] for an animation.
///
/// Use [Animator::state] to get the animated state and [Animator::config] to get the [Config].
pub struct Animator {
    /// The display name and playback timelines of each atom in setup order.
    atoms: Vec<(String, AtomTimelines)>,
    config: Arc<Config>,

    /// The total durations of the animations
    duration: f64,

    time_unit: String,
    visual: VisualConfig,
}

impl Animator {
    /// Creates the [Animator]: calculates the timelines and the [Config]
    pub fn new(
        architecture: ArchitectureConfig,
        visual: VisualConfig,
        input: Instructions,
    ) -> Self {
        Self::from_architecture(&architecture, visual, input)
    }

    /// Creates an animator without taking ownership of the architecture.
    pub fn from_architecture(
        architecture: &ArchitectureConfig,
        visual: VisualConfig,
        input: Instructions,
    ) -> Self {
        // Preserve setup order and include every occurrence of a repeated ID.
        let by_id = LazyCell::new(|| {
            let mut index = HashMap::with_capacity(input.setup.len());
            for (i, SetupInstruction::Atom { id, .. }) in input.setup.iter().enumerate() {
                index.entry(id.as_str()).or_insert(i..i).end = i + 1;
            }
            index
        });
        let indices = |id: &str| by_id.get(id).cloned().unwrap_or_default();
        let mut atoms: Vec<_> = input
            .setup
            .iter()
            .map(|SetupInstruction::Atom { position, id }| Atom {
                id,
                motion: Motion::new(*position),
                timelines: AtomTimelines::with_position(
                    (*position).into(),
                    Color::default(),
                    visual.atom.radius.f32(),
                    false,
                ),
            })
            .collect();

        let mut setup = input
            .setup
            .iter()
            .map(|SetupInstruction::Atom { position, .. }| *position);
        let (x, y) = setup.next().unwrap_or_default();
        let mut content_extent = (x, y, x, y);
        let mut include = |(x, y)| {
            content_extent.0 = content_extent.0.min(x);
            content_extent.1 = content_extent.1.min(y);
            content_extent.2 = content_extent.2.max(x);
            content_extent.3 = content_extent.3.max(y);
        };
        setup
            .chain(architecture.zone.values().flat_map(|z| [z.from, z.to]))
            .chain(architecture.trap.values().map(|t| t.position))
            .for_each(&mut include);

        let scheduled = schedule(input.instructions, architecture, &mut atoms, indices);
        let mut duration_total = Exact::zero();
        for (start, end, instruction) in scheduled {
            if let Some((_, position)) = destination(&instruction) {
                include(position);
            }
            let targets = targeted(&mut atoms, &instruction, &start, architecture, indices)
                .map(|atom| &mut atom.timelines);
            let time = start.f32();
            insert_animation(targets, &instruction, time, end.f32() - time, &visual);
            duration_total = duration_total.max(end);
        }
        let atoms = atoms
            .into_iter()
            .map(|atom| (get_name(&visual.atom.legend.name, atom.id), atom.timelines))
            .collect();

        // Apply the display margin after conversion so full-range fractions cannot overflow.
        let margin = visual.coordinate.margin.f64();
        let (left, top, right, bottom) = content_extent;

        // Draw zones and list them in the legend in the same order on every export.
        let mut zones: Vec<_> = architecture.zone.iter().collect();
        zones.sort_unstable_by_key(|(id, _)| *id);

        let mut legend_entries = Vec::new();
        if visual.zone.legend.display {
            legend_entries.push(LegendSection {
                name: visual.zone.legend.title.clone(),
                entries: zones
                    .iter()
                    .filter_map(|&(id, _)| {
                        get_first_match_with_regex(&visual.zone.config, id)
                            .filter(|(_, zone)| !zone.name.is_empty())
                            .map(|(regex, zone)| LegendEntry {
                                text: regex.replace(id, &zone.name).into_owned(),
                                color: Some(zone.color.rgba()),
                            })
                    })
                    .collect(),
            });
        }
        if visual.operation.legend.display {
            legend_entries.push(LegendSection {
                name: visual.operation.legend.title.clone(),
                entries: [
                    (
                        &visual.operation.config.rz.name,
                        visual.operation.config.rz.color,
                    ),
                    (
                        &visual.operation.config.ry.name,
                        visual.operation.config.ry.color,
                    ),
                    (
                        &visual.operation.config.cz.name,
                        visual.operation.config.cz.color,
                    ),
                ]
                .into_iter()
                .filter(|(name, _)| !name.is_empty())
                .map(|(name, color)| LegendEntry {
                    text: name.clone(),
                    color: Some(color.rgba()),
                })
                .collect(),
            });
        }
        if visual.machine.legend.display {
            legend_entries.push(LegendSection {
                name: visual.machine.legend.title.clone(),
                entries: [
                    (&visual.machine.trap.name, visual.atom.trapped.color),
                    (&visual.machine.shuttle.name, visual.atom.shuttling.color),
                ]
                .into_iter()
                .filter(|(name, _)| !name.is_empty())
                .map(|(name, color)| LegendEntry {
                    text: name.clone(),
                    color: Some(color.rgba()),
                })
                .collect(),
            });
        }

        // Create static config
        let config = Config {
            machine: naviz_state::config::MachineConfig {
                grid: GridConfig {
                    step: (
                        visual.coordinate.tick.x.f32(),
                        visual.coordinate.tick.y.f32(),
                    ),
                    line: LineConfig {
                        width: visual.coordinate.tick.line.thickness.f32(),
                        segment_length: visual.coordinate.tick.line.dash.length.f32(),
                        duty: Into::<Fraction>::into(visual.coordinate.tick.line.dash.duty).f32(),
                        color: visual.coordinate.tick.color.rgba(),
                    },
                    display_ticks: visual.coordinate.tick.display,
                    legend: GridLegendConfig {
                        step: (
                            visual.coordinate.number.x.distance.f32(),
                            visual.coordinate.number.y.distance.f32(),
                        ),
                        font: FontConfig {
                            size: visual.coordinate.number.font.size.f32(),
                            color: visual.coordinate.number.font.color.rgba(),
                            family: visual.coordinate.number.font.family.to_owned(),
                        },
                        labels: (
                            visual.coordinate.axis.x.clone(),
                            visual.coordinate.axis.y.clone(),
                        ),
                        position: (
                            match visual.coordinate.number.x.position {
                                TopBottomPosition::Bottom => VPosition::Bottom,
                                TopBottomPosition::Top => VPosition::Top,
                            },
                            match visual.coordinate.number.y.position {
                                LeftRightPosition::Left => HPosition::Left,
                                LeftRightPosition::Right => HPosition::Right,
                            },
                        ),
                        display_labels: visual.coordinate.axis.display,
                        display_numbers: visual.coordinate.number.display,
                    },
                },
                traps: TrapConfig {
                    positions: architecture
                        .trap
                        .values()
                        .map(|t| (t.position.0.f32(), t.position.1.f32()))
                        .collect(),
                    radius: visual.machine.trap.radius.f32(),
                    line_width: visual.machine.trap.line_width.f32(),
                    color: visual.machine.trap.color.rgba(),
                },
                zones: zones
                    .into_iter()
                    .map(|(id, zone)| {
                        let start: (f32, f32) = (zone.from.0.f32(), zone.from.1.f32());
                        let end: (f32, f32) = (zone.to.0.f32(), zone.to.1.f32());
                        let size = (end.0 - start.0, end.1 - start.1);
                        let default_line = ZoneConfigConfig {
                            color: naviz_parser::common::color::Color {
                                r: 0,
                                g: 0,
                                b: 0,
                                a: 0,
                            },
                            line: naviz_parser::config::visual::LineConfig {
                                dash: naviz_parser::config::visual::DashConfig {
                                    length: Default::default(),
                                    duty: naviz_parser::common::percentage::Percentage(
                                        Default::default(),
                                    ),
                                },
                                thickness: Default::default(),
                            },
                            name: "".to_owned(),
                        };
                        let line =
                            get_first_match(&visual.zone.config, id).unwrap_or(&default_line);
                        ZoneConfig {
                            start,
                            size,
                            line: LineConfig {
                                width: line.line.thickness.f32(),
                                segment_length: line.line.dash.length.f32(),
                                duty: line.line.dash.duty.0.f32(),
                                color: line.color.rgba(),
                            },
                        }
                    })
                    .collect(),
            },
            atoms: AtomsConfig {
                label: FontConfig {
                    size: visual.atom.legend.font.size.f32(),
                    color: visual.atom.legend.font.color.rgba(),
                    family: visual.atom.legend.font.family.to_owned(),
                },
                shuttle: LineConfig {
                    width: visual.machine.shuttle.line.thickness.f32(),
                    segment_length: visual.machine.shuttle.line.dash.length.f32(),
                    duty: Into::<Fraction>::into(visual.machine.shuttle.line.dash.duty).f32(),
                    color: visual.machine.shuttle.color.rgba(),
                },
            },
            content_extent: (
                ((left.f64() - margin) as f32, (top.f64() - margin) as f32),
                (
                    (right.f64() + margin) as f32,
                    (bottom.f64() + margin) as f32,
                ),
            ),
            legend: LegendConfig {
                font: FontConfig {
                    size: visual.sidebar.font.size.f32(),
                    color: visual.sidebar.font.color.rgba(),
                    family: visual.sidebar.font.family.to_owned(),
                },
                heading_skip: visual.sidebar.padding.heading.f32(),
                entry_skip: visual.sidebar.padding.entry.f32(),
                color_circle_radius: visual.sidebar.color_radius.f32(),
                color_padding: visual.sidebar.padding.color.f32(),
                entries: legend_entries,
            },
            time: TimeConfig {
                font: FontConfig {
                    size: visual.time.font.size.f32(),
                    color: visual.time.font.color.rgba(),
                    family: visual.time.font.family.clone(),
                },
                display: visual.time.display,
            },
        };

        Self {
            atoms,
            config: Arc::new(config),
            duration: duration_total.f64(),
            time_unit: architecture.time.unit.clone(),
            visual,
        }
    }

    /// The calculated [Config]
    pub fn config(&self) -> Arc<Config> {
        self.config.clone()
    }

    /// The total duration of the animations in this [Animator]
    pub fn duration(&self) -> f64 {
        self.duration
    }

    /// Gets the [State] at the passed [Time]
    pub fn state(&self, time: Time) -> State {
        State {
            atoms: self
                .atoms
                .iter()
                .map(|(name, timelines)| (timelines.get(time), name))
                .map(
                    |((position, overlay_color, size, shuttling), name)| AtomState {
                        position: position.into(),
                        size,
                        color: overlay_color
                            .over(&if shuttling {
                                self.visual.atom.shuttling.color.into()
                            } else {
                                self.visual.atom.trapped.color.into()
                            })
                            .0,
                        shuttle: shuttling,
                        label: name.clone(),
                    },
                )
                .collect(),
            time: self.format_time(time),
        }
    }

    /// The background color
    pub fn background(&self) -> [u8; 4] {
        self.visual.viewport.color.rgba()
    }

    /// Format the given [Time] into a time-string according to the [TimeConfig] in the current [VisualConfig].
    fn format_time(&self, time: Time) -> String {
        if !self.visual.time.display {
            // Don't display the time
            return String::new();
        }

        format!(
            "{}{:.*} {}",
            self.visual.time.prefix,
            self.visual.time.precision.f64().abs().floor() as usize,
            time,
            self.time_unit,
        )
    }
}

/// Resolves the [AbsoluteTimeline] into start times, end times, and instructions.
///
/// A negative offset can schedule a move before a gate listed earlier, so record all moves first.
fn schedule(
    instructions: AbsoluteTimeline,
    architecture: &ArchitectureConfig,
    atoms: &mut [Atom],
    indices: impl Fn(&str) -> Range<usize>,
) -> Vec<(Exact, Exact, TimedInstruction)> {
    let mut pending: VecDeque<(_, VecDeque<_>)> = instructions
        .into_iter()
        .map(|(start, groups)| (Exact::from_fraction(start), groups.into()))
        .collect();
    let mut scheduled = Vec::with_capacity(pending.len());
    let mut durations = Vec::new();

    let load = decimal(architecture.time.load);
    let store = decimal(architecture.time.store);
    let rz = decimal(architecture.time.rz);
    let ry = decimal(architecture.time.ry);
    let cz = decimal(architecture.time.cz);
    let time_per_distance =
        ConstantJerkFixedMaxVelocity::time_per_distance(architecture.movement.max_speed);

    while let Some((start, mut relative)) = pending.pop_front() {
        let Some((_, _, group)) = relative.pop_front() else {
            continue;
        };

        let duration = |instruction: &TimedInstruction| match instruction {
            TimedInstruction::Load { .. } => load.clone(),
            TimedInstruction::Store { .. } => store.clone(),
            TimedInstruction::Move { position, id } => atoms[indices(id)]
                .first()
                .map(|atom| &atom.motion.distance_at(&start, *position) * &time_per_distance)
                .unwrap_or_default(),
            TimedInstruction::Rz { .. } => rz.clone(),
            TimedInstruction::Ry { .. } => ry.clone(),
            TimedInstruction::Cz { .. } => cz.clone(),
        };

        // Only variable groups allow instructions to finish before the group ends.
        durations.extend(group.instructions.iter().map(duration));
        let end = &start + durations.iter().max().unwrap_or(&Exact::zero());
        for (instruction, duration) in group.instructions.into_iter().zip(durations.drain(..)) {
            let finish = if group.variable {
                &start + &duration
            } else {
                end.clone()
            };
            if let Some((id, position)) = destination(&instruction) {
                for atom in atoms[indices(id)].iter_mut().filter(|atom| atom.id == id) {
                    atom.motion.add(start.clone(), finish.clone(), position);
                }
            }
            scheduled.push((start.clone(), finish, instruction));
        }

        if let Some((from_start, offset, _)) = relative.front() {
            let base = if *from_start { &start } else { &end };
            let next = base + &Exact::from_fraction(*offset);
            let idx = pending.partition_point(|(time, _)| time < &next);
            pending.insert(idx, (next, relative));
        }
    }

    scheduled.sort_by(|a, b| a.0.cmp(&b.0));
    scheduled
}

/// Returns the atom and its destination if the instruction moves it.
fn destination(instruction: &TimedInstruction) -> Option<(&str, Coordinates)> {
    match instruction {
        TimedInstruction::Load { id, position } | TimedInstruction::Store { id, position } => {
            position.map(|p| (id.as_str(), p))
        }
        TimedInstruction::Move { id, position } => Some((id, *position)),
        _ => None,
    }
}

/// Selects the atoms affected when the instruction starts.
fn targeted<'a, 'id>(
    mut atoms: &'a mut [Atom<'id>],
    instruction: &'a TimedInstruction,
    time: &'a Exact,
    architecture: &'a ArchitectureConfig,
    indices: impl Fn(&str) -> Range<usize>,
) -> impl Iterator<Item = &'a mut Atom<'id>> {
    let (targets, zones): (&[String], Vec<_>) = match instruction {
        TimedInstruction::Load { id, .. }
        | TimedInstruction::Store { id, .. }
        | TimedInstruction::Move { id, .. } => (std::slice::from_ref(id), vec![]),
        TimedInstruction::Rz { targets, .. }
        | TimedInstruction::Ry { targets, .. }
        | TimedInstruction::Cz { targets } => (
            targets,
            targets
                .iter()
                .filter_map(|id| architecture.zone.get(id))
                .collect(),
        ),
    };
    if let ([], [id]) = (zones.as_slice(), targets) {
        atoms = &mut atoms[indices(id)];
    }
    let named = move |atom: &Atom| targets.iter().any(|id| id == atom.id);
    let cz = matches!(instruction, TimedInstruction::Cz { .. }).then(|| {
        let mut in_zone: Vec<_> = atoms
            .iter()
            .enumerate()
            .filter_map(|(idx, a)| {
                let position = if named(a) {
                    a.motion.position_at(time)
                } else {
                    a.motion.position_in_zones(time, &zones)?
                };
                Some((idx, position.coordinates(), position))
            })
            .collect();

        let mut targeted = vec![false; atoms.len()];
        let radius = InteractionRadius::from(&architecture.distance.interaction);
        // Sweep along the longer axis so columns work as well as rows.
        let span = |axis: usize| {
            let coords = in_zone.iter().map(|(_, p, _)| p[axis]);
            Some(coords.clone().reduce(f64::max)? - coords.reduce(f64::min)?)
        };
        let axis = usize::from(span(1) > span(0));
        in_zone.sort_unstable_by(|(_, a, _), (_, b, _)| a[axis].total_cmp(&b[axis]));
        let mut first = 0;
        for (i, (a, xy, a_pos)) in in_zone.iter().enumerate() {
            if targeted[*a] {
                continue;
            }
            let window = radius.window(xy[axis]);
            let band = radius.window(xy[1 - axis]);
            while first < i && in_zone[first].1[axis] < *window.start() {
                first += 1;
            }
            if let Some((b, _, _)) = in_zone[first..]
                .iter()
                .take_while(|(_, p, _)| p[axis] <= *window.end())
                .find(|(b, p, b_pos)| {
                    a != b && band.contains(&p[1 - axis]) && a_pos.within_radius(b_pos, &radius)
                })
            {
                targeted[*a] = true;
                targeted[*b] = true;
            }
        }
        targeted
    });
    atoms.iter_mut().enumerate().filter_map(move |(idx, atom)| {
        let selected = match &cz {
            Some(targeted) => targeted[idx],
            None => named(atom) || atom.motion.position_in_zones(time, &zones).is_some(),
        };
        selected.then_some(atom)
    })
}

/// Adds the keyframes for one instruction to all its targets.
fn insert_animation<'a>(
    mut targets: impl Iterator<Item = &'a mut AtomTimelines>,
    instruction: &TimedInstruction,
    time: f32,
    duration: f32,
    visual: &VisualConfig,
) {
    let mut gate = |config: &OperationConfigConfigConfig| {
        let overlay = LazyCell::new(|| {
            Overlay(
                config.color.into(),
                config.radius.get(visual.atom.radius).f32(),
            )
        });
        for timelines in targets.by_ref() {
            timelines.overlay.add((time, duration, *overlay));
        }
    };
    let transfer = match instruction {
        TimedInstruction::Rz { .. } => return gate(&visual.operation.config.rz),
        TimedInstruction::Ry { .. } => return gate(&visual.operation.config.ry),
        TimedInstruction::Cz { .. } => return gate(&visual.operation.config.cz),
        TimedInstruction::Load { .. } => Some((ConstantTransitionPoint::Start, true)),
        TimedInstruction::Store { .. } => Some((ConstantTransitionPoint::End, false)),
        TimedInstruction::Move { .. } => None,
    };
    let position = destination(instruction).map(|(_, p)| AtomPosition::from(p));
    for timelines in targets {
        if let Some(position) = position {
            timelines.position.add((time, duration, (), position));
        }
        if let Some((point, shuttling)) = transfer {
            timelines.shuttling.add((time, duration, point, shuttling));
        }
    }
}

/// Gets a name based of an id (from a regex-string-map)
fn get_name(names: &[(Regex, String)], id: &str) -> String {
    names
        .iter()
        .find_map(|(regex, replace)| match regex.replace(id, replace) {
            Cow::Borrowed(_) => None, // borrowed => original input => did not match
            Cow::Owned(n) => Some(n),
        })
        .unwrap_or_default()
}

/// Gets the first entry of the passed `input`-map where the id matches the regex.
fn get_first_match_with_regex<'t, T>(input: &'t [(Regex, T)], id: &str) -> Option<&'t (Regex, T)> {
    input.iter().find(|(r, _)| r.is_match(id))
}

/// Gets the first item of the passed `input`-map where the id matches the regex.
fn get_first_match<'t, T>(input: &'t [(Regex, T)], id: &str) -> Option<&'t T> {
    get_first_match_with_regex(input, id).map(|(_, t)| t)
}
