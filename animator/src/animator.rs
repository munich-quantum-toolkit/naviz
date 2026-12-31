use std::{
    borrow::Cow,
    cell::LazyCell,
    collections::{HashMap, VecDeque},
    ops::Range,
    sync::Arc,
};

use fraction::Fraction;
use naviz_parser::{
    config::{
        architecture::ArchitectureConfig,
        visual::{
            LeftRightPosition, OperationConfigConfigConfig, TopBottomPosition, VisualConfig,
            ZoneConfigConfig,
        },
    },
    input::concrete::{Instructions, SetupInstruction, TimedInstruction},
};
use naviz_state::{
    config::{
        AtomsConfig, Config, FontConfig, GridConfig, GridLegendConfig, HPosition, LegendConfig,
        LegendEntry, LegendSection, LineConfig, TimeConfig, TrapConfig, VPosition, ZoneConfig,
    },
    state::{AtomState, MeasurementRing, State},
};
use regex::Regex;

use crate::{
    color::Color,
    interpolator::{
        Constant, ConstantJerkFixedAverageVelocity, ConstantJerkFixedMaxVelocity,
        ConstantTransitionPoint, Endpoint, InterpolationFunction, Triangle,
    },
    position::{AtomPosition, Position},
    timeline::{add_time, Time, Timeline},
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

/// Expands a ring around an atom, then fades it out.
struct Measurement {
    atom_radius: f32,
}

impl InterpolationFunction<(), Option<MeasurementRing>> for Measurement {
    const ENDPOINT: Endpoint = Endpoint::FROM;

    fn interpolate(
        &self,
        t: Time,
        (): (),
        _: Option<MeasurementRing>,
        to: Option<MeasurementRing>,
    ) -> Option<MeasurementRing> {
        let mut ring = to?;
        let progress = t.0 as f32;
        ring.radius =
            self.atom_radius + (ring.radius - self.atom_radius) * (0.5 + progress).min(1.);
        ring.color[3] = (f32::from(ring.color[3]) * (2. * (1. - progress)).min(1.)) as u8;
        Some(ring)
    }
}

/// The timelines for a single atom
pub struct AtomTimelines {
    position: Timeline<(), AtomPosition, f64, ConstantJerkFixedAverageVelocity>,
    overlay: Timeline<(), Overlay, f64, Triangle>,
    measurement: Timeline<(), Option<MeasurementRing>, f64, Measurement>,
    shuttling: Timeline<ConstantTransitionPoint, bool, f64, Constant>,
}

impl AtomTimelines {
    /// Creates new AtomTimelines from the passed default values
    pub fn new(position: Position, overlay_color: Color, size: f32, shuttling: bool) -> Self {
        Self::with_position(
            AtomPosition([position.x.into(), position.y.into()]),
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
            measurement: Timeline::new_with_interpolation(None, Measurement { atom_radius: size }),
            shuttling: Timeline::new(shuttling),
        }
    }

    /// Gets the values of these timelines at the passed time
    pub fn get(&self, time: Time) -> (Position, Color, f32, bool) {
        let AtomPosition([x, y]) = self.position.get(time);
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
    /// The atom's playback timelines.
    timelines: AtomTimelines,
}

/// The playback timelines and static [Config] for an animation.
///
/// Use [Animator::state] to get the animated state and [Animator::config] to get the [Config].
pub struct Animator {
    /// The display name and playback timelines of each atom in setup order.
    atoms: Vec<(String, AtomTimelines)>,
    /// The rendering configuration shared by all frames.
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

        // Sum relative times before adding the absolute start to avoid rounding each step.
        let mut pending: VecDeque<_> = input
            .instructions
            .into_iter()
            .map(|(start, groups)| (start.f64(), 0., VecDeque::from(groups)))
            .collect();
        let overlay = |config: &OperationConfigConfigConfig| {
            Overlay(
                config.color.into(),
                config.radius.get(visual.atom.radius).f32(),
            )
        };
        let operations = &visual.operation.config;
        let rz = overlay(&operations.rz);
        let ry = overlay(&operations.ry);
        let cz = overlay(&operations.cz);
        let radius = architecture.distance.interaction.f64();
        let mut gates = Vec::new();
        let mut measurements = Vec::new();
        let mut duration_total = 0.0_f64;
        let mut durations = Vec::new();

        // Schedule each group and record atom motion before resolving targets.
        while let Some((origin, elapsed, mut relative)) = pending.pop_front() {
            let absolute = |offset| add_time(origin, offset);
            let start = absolute(elapsed);
            let Some((_, _, group)) = relative.pop_front() else {
                continue;
            };
            for instr in &group.instructions {
                durations.push(get_duration(instr, &atoms, architecture, start, indices));
            }
            let elapsed_end = add_time(elapsed, durations.iter().copied().fold(0., f64::max));
            let end = absolute(elapsed_end);
            duration_total = duration_total.max(end);

            for (instruction, duration) in group.instructions.into_iter().zip(durations.drain(..)) {
                // Only variable groups allow instructions to finish before the group ends.
                // Use the scheduled end so that the next instruction starts at rest.
                let finish = if group.variable {
                    absolute(add_time(elapsed, duration))
                } else {
                    end
                };
                let duration = finish - start;
                let (id, position, transfer) = match instruction {
                    TimedInstruction::Load { id, position } => {
                        (id, position, Some((ConstantTransitionPoint::Start, true)))
                    }
                    TimedInstruction::Store { id, position } => {
                        (id, position, Some((ConstantTransitionPoint::End, false)))
                    }
                    TimedInstruction::Move { id, position } => (id, Some(position), None),
                    TimedInstruction::Rz { targets, .. } => {
                        gates.push((start, duration, targets, rz, None));
                        continue;
                    }
                    TimedInstruction::Ry { targets, .. } => {
                        gates.push((start, duration, targets, ry, None));
                        continue;
                    }
                    TimedInstruction::Cz { targets } => {
                        gates.push((start, duration, targets, cz, Some(radius)));
                        continue;
                    }
                    TimedInstruction::Measure { targets } => {
                        measurements.push((start, duration, targets));
                        continue;
                    }
                };
                position.into_iter().for_each(&mut include);
                for atom in atoms[indices(&id)].iter_mut().filter(|atom| atom.id == id) {
                    if let Some(position) = position {
                        let keyframe = (start, duration, (), position.into());
                        atom.timelines.position.add(keyframe);
                    }
                    if let Some((point, shuttling)) = transfer {
                        let keyframe = (start, duration, point, shuttling);
                        atom.timelines.shuttling.add(keyframe);
                    }
                }
            }

            if let Some((from_start, offset, _)) = relative.front() {
                let base = if *from_start { elapsed } else { elapsed_end };
                let next = add_time(base, offset.f64());
                let time = absolute(next);
                let idx =
                    pending.partition_point(|&(base, offset, _)| add_time(base, offset) < time);
                pending.insert(idx, (origin, next, relative));
            }
        }

        // A negative offset can schedule a move before a gate listed earlier, so add all moves first.
        for (start, duration, targets, overlay, radius) in gates {
            for atom in targeted(&mut atoms, &targets, start, radius, architecture, indices) {
                atom.timelines.overlay.add((start, duration, overlay));
            }
        }
        let has_measurements = !measurements.is_empty();
        let Overlay(color, radius) = overlay(&operations.measure);
        let ring = MeasurementRing {
            color: color.0,
            radius,
        };
        for (start, duration, targets) in measurements {
            for atom in targeted(&mut atoms, &targets, start, None, architecture, indices) {
                atom.timelines
                    .measurement
                    .add((start, duration, Some(ring)));
            }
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
                entries: [&operations.rz, &operations.ry, &operations.cz]
                    .into_iter()
                    .chain(has_measurements.then_some(&operations.measure))
                    .filter(|operation| !operation.name.is_empty())
                    .map(|operation| LegendEntry {
                        text: operation.name.clone(),
                        color: Some(operation.color.rgba()),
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
            duration: duration_total,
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
                .map(|(name, timelines)| {
                    let (position, overlay_color, size, shuttling) = timelines.get(time);
                    AtomState {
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
                        measurement: timelines.measurement.get(time),
                    }
                })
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

/// Returns the minimum duration of an instruction.
///
/// For a move, the distance is measured from the atom's position at `start`.
fn get_duration(
    instruction: &TimedInstruction,
    atoms: &[Atom],
    architecture: &ArchitectureConfig,
    start: f64,
    indices: impl Fn(&str) -> Range<usize>,
) -> f64 {
    match instruction {
        TimedInstruction::Load { .. } => architecture.time.load,
        TimedInstruction::Store { .. } => architecture.time.store,
        TimedInstruction::Move { position, id } => atoms[indices(id)].first().map_or(0., |atom| {
            let from = atom.timelines.position.get(start.into());
            ConstantJerkFixedMaxVelocity::move_duration(
                from.distance((*position).into()),
                architecture.movement.max_speed,
            )
        }),
        TimedInstruction::Rz { .. } => architecture.time.rz,
        TimedInstruction::Ry { .. } => architecture.time.ry,
        TimedInstruction::Cz { .. } => architecture.time.cz,
        TimedInstruction::Measure { .. } => 1.,
    }
}

/// Selects the atoms affected by a gate or measurement starting at `start`.
///
/// A CZ gate requires another selected atom within the interaction `radius`.
fn targeted<'a, 'id>(
    mut atoms: &'a mut [Atom<'id>],
    targets: &'a [String],
    start: f64,
    radius: Option<f64>,
    architecture: &'a ArchitectureConfig,
    indices: impl Fn(&str) -> Range<usize>,
) -> impl Iterator<Item = &'a mut Atom<'id>> {
    let zones: Vec<_> = targets
        .iter()
        .filter_map(|id| architecture.zone.get(id))
        .map(|zone| (zone.from.into(), zone.to.into()))
        .collect();
    if let ([], [id]) = (zones.as_slice(), targets) {
        atoms = &mut atoms[indices(id)];
    }
    let position = move |atom: &Atom| {
        let named = targets.iter().any(|id| id == atom.id);
        if !named && zones.is_empty() {
            return None;
        }
        let position = atom.timelines.position.get(start.into());
        (named || zones.iter().any(|&(from, to)| position.between(from, to))).then_some(position)
    };
    let cz = radius.map(|radius| {
        let mut in_zone: Vec<_> = atoms
            .iter()
            .enumerate()
            .filter_map(|(idx, atom)| Some((idx, position(atom)?)))
            .collect();

        let mut targeted = vec![false; atoms.len()];
        // Sweep along the longer axis so columns work as well as rows.
        let span = |axis: usize| {
            let coords = in_zone.iter().map(|(_, p)| p.0[axis]);
            Some(coords.clone().reduce(f64::max)? - coords.reduce(f64::min)?)
        };
        let axis = usize::from(span(1) > span(0));
        in_zone.sort_unstable_by(|(_, a), (_, b)| a.0[axis].total_cmp(&b.0[axis]));
        // The widest tolerance bounds the search. Each pair uses its own tolerance.
        let tolerance = in_zone
            .iter()
            .map(|(_, p)| p.tolerance())
            .fold(0., f64::max);
        let window = radius + tolerance;
        let mut first = 0;
        for &(a, p) in &in_zone {
            if targeted[a] {
                continue;
            }
            // An earlier atom with a partner can still be this atom's only neighbor.
            for &(b, q) in &in_zone[first..] {
                let gap = q.0[axis] - p.0[axis];
                if gap < -window {
                    first += 1;
                } else if gap > window {
                    break;
                } else if a != b && p.within_radius(q, radius) {
                    targeted[a] = true;
                    targeted[b] = true;
                    break;
                }
            }
        }
        targeted
    });
    atoms.iter_mut().enumerate().filter_map(move |(idx, atom)| {
        let selected = match &cz {
            Some(targeted) => targeted[idx],
            None => position(atom).is_some(),
        };
        selected.then_some(atom)
    })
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
