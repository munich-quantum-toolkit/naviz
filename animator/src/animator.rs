use std::{borrow::Cow, collections::VecDeque, sync::Arc};

use fraction::Fraction;
use naviz_parser::{
    config::{
        architecture::ArchitectureConfig,
        visual::{
            LeftRightPosition, OperationConfigConfigConfig, TopBottomPosition, VisualConfig,
            ZoneConfigConfig,
        },
    },
    input::concrete::{InstructionGroup, Instructions, SetupInstruction, TimedInstruction},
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
    interpolator::{
        Constant, ConstantJerkFixedAverageVelocity, ConstantJerkFixedMaxVelocity,
        ConstantTransitionPoint, DurationCalculable, InterpolationFunction, MaxVelocity, Triangle,
    },
    position::{AtomPosition, GatePosition, InteractionRadius, Position},
    timeline::{Time, Timeline},
    to_float::ToFloat,
};

/// The timelines for a single atom
pub struct AtomTimelines {
    position: Timeline<(), AtomPosition, f32, ConstantJerkFixedAverageVelocity>,
    overlay_color: Timeline<(), Color, f32, Triangle>,
    size: Timeline<(), f32, f32, Triangle>,
    shuttling: Timeline<ConstantTransitionPoint, bool, f32, Constant>,
}

impl AtomTimelines {
    /// Creates new AtomTimelines from the passed default values
    pub fn new(position: Position, overlay_color: Color, size: f32, shuttling: bool) -> Self {
        Self::with_position(
            AtomPosition::Interpolated(position.x.into(), position.y.into()),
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
            overlay_color: Timeline::new(overlay_color),
            size: Timeline::new(size),
            shuttling: Timeline::new(shuttling),
        }
    }

    /// Gets the values of these timelines at the passed time
    pub fn get(&self, time: Time) -> (Position, Color, f32, bool) {
        let (x, y) = self.position.get(time).coordinates();
        (
            Position {
                x: x as f32,
                y: y as f32,
            },
            self.overlay_color.get(time),
            self.size.get(time),
            self.shuttling.get(time),
        )
    }

    fn gate_position(&self, time: Time) -> GatePosition {
        self.position.sample(
            time,
            AtomPosition::gate_position,
            |fraction, (), from, to| {
                let progress = ConstantJerkFixedAverageVelocity().interpolate(fraction, (), 0., 1.);
                GatePosition::interpolate(from, to, progress)
            },
        )
    }
}

/// An atom-state in the animator
struct Atom {
    /// id of the atom
    id: String,
    /// display name (label) of the atom
    name: String,
    /// the timelines of the atom
    timelines: AtomTimelines,
}

/// The animator.
/// Contains the calculated [Atom]-states and static [Config].
///
/// Use [Animator::state] to get the animated state
/// and [Animator::config] to get the [Config].
pub struct Animator {
    atoms: Vec<Atom>,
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
        // Create the atoms
        let mut atoms: Vec<_> = input
            .setup
            .iter()
            .map(|a| match a {
                SetupInstruction::Atom { position, id } => Atom {
                    id: id.clone(),
                    name: get_name(&visual.atom.legend.name, id),
                    timelines: AtomTimelines::with_position(
                        AtomPosition::Exact(*position),
                        Color::default(),
                        visual.atom.radius.f32(),
                        false,
                    ),
                },
            })
            .collect();

        // Accumulate times in double precision. Adding exact decimal fractions
        // can overflow even when each individual duration fits in a u64 ratio.
        let mut absolute_timeline: VecDeque<(_, VecDeque<_>)> = input
            .instructions
            .into_iter()
            .map(|(t, i)| (t.f64(), i.into()))
            .collect();

        // Extract the positions / coordinates
        let setup_positions = input.setup.iter().map(|a| match a {
            SetupInstruction::Atom { position, .. } => position,
        });
        let setup_xs = setup_positions.clone().map(|p| p.0);
        let setup_ys = setup_positions.clone().map(|p| p.0);

        // (tl_x, tl_y, br_x, br_y)
        let mut content_extent = (
            setup_xs.clone().min().unwrap_or_default(),
            setup_ys.clone().min().unwrap_or_default(),
            setup_xs.clone().max().unwrap_or_default(),
            setup_ys.clone().max().unwrap_or_default(),
        );

        let mut duration_total = 0.0_f64;

        // Animate the atoms
        while let Some((time, mut relative_timeline)) = absolute_timeline.pop_front() {
            if let Some((_, offset, group)) = relative_timeline.pop_front() {
                let InstructionGroup {
                    variable,
                    instructions,
                } = group;

                // Duration of the group
                let mut duration = 0.0_f64;
                // Start time of the group
                let start_time = time + offset.f64();

                // The invariable duration (if not set to `variable`)
                let invariable_duration = (!variable).then_some(()).and_then(|()| {
                    instructions
                        .iter()
                        .map(|i| get_duration(i, &atoms, architecture, start_time))
                        .reduce(f64::max)
                });

                for instruction in instructions {
                    // Duration of the current instruction (or the group if not `variable`)
                    let current_duration = invariable_duration.unwrap_or_else(|| {
                        get_duration(&instruction, &atoms, architecture, start_time)
                    });
                    // Update duration of group
                    duration = duration.max(current_duration);

                    // update extent
                    if let Some(position) = get_position(&instruction) {
                        content_extent.0 = content_extent.0.min(position.0);
                        content_extent.1 = content_extent.1.min(position.1);
                        content_extent.2 = content_extent.2.max(position.0);
                        content_extent.3 = content_extent.3.max(position.1);
                    }

                    targeted(&mut atoms, &instruction, start_time, architecture).for_each(|a| {
                        insert_animation(
                            &mut a.timelines,
                            &instruction,
                            start_time,
                            current_duration,
                            &visual,
                        )
                    });
                }

                let next_from_start = relative_timeline
                    .front()
                    .map(|(x, _, _)| *x)
                    .unwrap_or_default();
                // Update duration of whole animation by duration of group
                let end_time = start_time + duration;
                duration_total = duration_total.max(end_time);
                let next_time = if next_from_start {
                    start_time
                } else {
                    end_time
                };
                let idx = absolute_timeline
                    .binary_search_by(|(t, _)| t.total_cmp(&next_time))
                    .unwrap_or_else(|idx| idx);
                absolute_timeline.insert(idx, (next_time, relative_timeline));
            }
        }

        // Grow content extent to fit zones and traps
        for (x, y) in architecture
            .zone
            .iter()
            .flat_map(|z| [z.1.from, z.1.to])
            .chain(architecture.trap.iter().map(|t| t.1.position))
        {
            content_extent.0 = content_extent.0.min(x);
            content_extent.1 = content_extent.1.min(y);
            content_extent.2 = content_extent.2.max(x);
            content_extent.3 = content_extent.3.max(y);
        }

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
                .map(
                    |Atom {
                         id: _,
                         name,
                         timelines,
                     }| (timelines.get(time), name),
                )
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

/// Extracts the position of a [TimedInstruction],
/// if the instruction has a position,
/// otherwise returns [None].
fn get_position(instruction: &TimedInstruction) -> Option<(Fraction, Fraction)> {
    match instruction {
        TimedInstruction::Load { position, .. } | TimedInstruction::Store { position, .. } => {
            *position
        }
        TimedInstruction::Move { position, .. } => Some(*position),
        _ => None,
    }
}

/// Filters the passed `atoms`-slice to only contain the atoms that are targeted
/// by the  passed `instruction` at the specified `start_time` (time the instruction starts)
/// and returns an iterator over all qualifying atoms.
fn targeted<'a>(
    atoms: &'a mut [Atom],
    instruction: &'a TimedInstruction,
    start_time: f64,
    architecture: &'a ArchitectureConfig,
) -> impl Iterator<Item = &'a mut Atom> {
    let time = (start_time as f32).into();
    enum Match<'a> {
        /// Match a single atom by ID
        Atom(&'a str),
        /// Match multiple atoms by id or zones by config
        AtomsOrZones {
            atoms: Vec<&'a str>,
            zones: Vec<&'a naviz_parser::config::architecture::ZoneConfig>,
        },
        /// Match by index
        Index(Vec<usize>),
    }
    let m = match instruction {
        // Instructions that only target individual atoms
        TimedInstruction::Load { id, .. }
        | TimedInstruction::Store { id, .. }
        | TimedInstruction::Move { id, .. } => Match::Atom(id),
        // Instructions that target arbitrary targets
        TimedInstruction::Rz { targets, .. } | TimedInstruction::Ry { targets, .. } => {
            Match::AtomsOrZones {
                zones: targets
                    .iter()
                    .filter_map(|id| architecture.zone.get(id))
                    .collect(),
                atoms: targets.iter().map(AsRef::as_ref).collect(),
            }
        }
        // Instructions that target arbitrary targets and require interaction distance
        TimedInstruction::Cz { targets, .. } => {
            let zones: Vec<_> = targets
                .iter()
                .filter_map(|id| architecture.zone.get(id))
                .collect();

            // Get the position for each atom (identified by index) that is targeted at the start_time
            let in_zone: Vec<_> = atoms
                .iter()
                .enumerate()
                .filter_map(|(idx, a)| {
                    let position = a.timelines.gate_position(time);
                    (targets.contains(&a.id) || zones.iter().any(|zone| position.in_zone(zone)))
                        .then_some((idx, position))
                })
                .collect();

            // Generate the targeted atom indices using nested loop.
            // Assuming that at any time only clusters of two atoms exist,
            // at most all atoms will be added to this vector
            // as no atom will be added multiple times in the below loop.
            // Therefore, we preallocate this size
            let mut targeted = Vec::with_capacity(in_zone.len());
            let radius = InteractionRadius::from(&architecture.distance.interaction);
            for a in 0..in_zone.len() {
                for b in (a + 1)..in_zone.len() {
                    let (a, a_pos) = &in_zone[a];
                    let (b, b_pos) = &in_zone[b];
                    // Two atoms are close -> add both
                    if a_pos.within_radius(b_pos, &radius) {
                        targeted.push(*a);
                        targeted.push(*b);
                    }
                }
            }
            Match::Index(targeted)
        }
    };
    atoms
        .iter_mut()
        .enumerate()
        .filter(move |(idx, a)| match &m {
            Match::Atom(id) => &a.id == id,
            Match::AtomsOrZones { atoms, zones } => {
                atoms.contains(&&*a.id)
                    || (!zones.is_empty() && {
                        let position = a.timelines.gate_position(time);
                        zones.iter().any(|zone| position.in_zone(zone))
                    })
            }
            Match::Index(indices) => indices.contains(idx),
        })
        .map(|(_, a)| a)
}

/// Gets the duration of the passed `instruction` when starting at the passed `time`,
fn get_duration(
    instruction: &TimedInstruction,
    atoms: &[Atom],
    architecture: &ArchitectureConfig,
    time: f64,
) -> f64 {
    match instruction {
        TimedInstruction::Load { .. } => architecture.time.load,
        TimedInstruction::Store { .. } => architecture.time.store,
        TimedInstruction::Move { position, id } => (|| {
            let start = atoms
                .iter()
                .find(|a| &a.id == id)?
                .timelines
                .position
                .get((time as f32).into());
            let distance = start.distance(AtomPosition::Exact(*position));

            Some(
                ConstantJerkFixedMaxVelocity::new_fixed(MaxVelocity(
                    architecture.movement.max_speed as f32,
                ))
                .duration((), 0., distance as f32),
            )
        })()
        .map(f64::from)
        .unwrap_or_default(),
        TimedInstruction::Rz { .. } => architecture.time.rz,
        TimedInstruction::Ry { .. } => architecture.time.ry,
        TimedInstruction::Cz { .. } => architecture.time.cz,
    }
}

/// Inserts an animation for the passed `instruction` into the passed `timelines`
fn insert_animation(
    timelines: &mut AtomTimelines,
    instruction: &TimedInstruction,
    start_time: f64,
    duration: f64,
    visual: &VisualConfig,
) {
    fn add_operation(
        timelines: &mut AtomTimelines,
        time: f32,
        duration: f32,
        config: &OperationConfigConfigConfig,
        visual: &VisualConfig,
    ) {
        timelines
            .overlay_color
            .add((time, duration, config.color.into()));
        timelines
            .size
            .add((time, duration, config.radius.get(visual.atom.radius).f32()));
    }

    fn add_load_store(timelines: &mut AtomTimelines, time: f32, duration: f32, load: bool) {
        if load {
            timelines
                .shuttling
                .add((time, duration, ConstantTransitionPoint::Start, true));
        } else {
            timelines
                .shuttling
                .add((time, duration, ConstantTransitionPoint::End, false));
        }
    }

    let time = start_time as f32;
    if let Some(position) = get_position(instruction) {
        // The next instruction may start at this endpoint. Round both times on the same clock.
        let move_duration = (start_time + duration) as f32 - time;
        timelines
            .position
            .add((time, move_duration, (), AtomPosition::Exact(position)));
    }
    let duration = duration as f32;
    match instruction {
        TimedInstruction::Load { .. } => {
            add_load_store(timelines, time, duration, true);
        }
        TimedInstruction::Store { .. } => {
            add_load_store(timelines, time, duration, false);
        }
        TimedInstruction::Move { .. } => {}
        TimedInstruction::Rz { .. } => {
            add_operation(
                timelines,
                time,
                duration,
                &visual.operation.config.rz,
                visual,
            );
        }
        TimedInstruction::Ry { .. } => {
            add_operation(
                timelines,
                time,
                duration,
                &visual.operation.config.ry,
                visual,
            );
        }
        TimedInstruction::Cz { .. } => {
            add_operation(
                timelines,
                time,
                duration,
                &visual.operation.config.cz,
                visual,
            );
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
