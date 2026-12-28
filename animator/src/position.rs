use std::ops::{Add, Mul};

use crate::to_float::ToFloat;
use fraction::{DynaFraction, One, Sign, Zero};
use naviz_parser::config::{architecture::ZoneConfig, position::Position as Coordinates};

/// A playback position, rounded to [f32] after interpolation.
#[derive(Clone, Copy)]
pub(crate) struct AtomPosition(pub f64, pub f64);

impl From<Coordinates> for AtomPosition {
    fn from((x, y): Coordinates) -> Self {
        Self(x.f64(), y.f64())
    }
}

/// A fraction that can grow beyond `u64` when adding times or squaring distances.
pub(crate) type Exact = DynaFraction<u64>;

/// Converts the shortest decimal representation of `value` to a fraction.
/// `Fraction::from` rounds small positive durations below [f64::EPSILON] to zero.
pub(crate) fn decimal(value: f64) -> Exact {
    value.to_string().parse().expect("finite playback value")
}

struct Move {
    start: Exact,
    end: Exact,
    to: Coordinates,
}

/// An atom's motion before rounding times and positions for playback.
pub(crate) struct Motion {
    initial: Coordinates,
    moves: Vec<Move>,
}

impl Motion {
    /// Starts a motion history at `initial`.
    pub(crate) fn new(initial: Coordinates) -> Self {
        Self {
            initial,
            moves: Vec::new(),
        }
    }

    /// Returns the index after all moves that start at or before `time`.
    fn insertion_index(&self, time: &Exact) -> usize {
        if self.moves.last().is_none_or(|m| &m.start <= time) {
            self.moves.len()
        } else {
            self.moves.partition_point(|m| &m.start <= time)
        }
    }

    /// Inserts a move in order of its start time.
    pub(crate) fn add(&mut self, start: Exact, end: Exact, to: Coordinates) {
        let i = self.insertion_index(&start);
        self.moves.insert(i, Move { start, end, to });
    }

    /// Returns the last declared position and the move in progress, if any.
    fn segment(&self, time: &Exact) -> (Coordinates, Option<&Move>) {
        let i = self.insertion_index(time);
        let Some((current, earlier)) = self.moves[..i].split_last() else {
            return (self.initial, None);
        };
        if time >= &current.end {
            return (current.to, None);
        }
        let from = earlier.last().map_or(self.initial, |m| m.to);
        (from, (time > &current.start).then_some(current))
    }

    /// Checks the gate's zones at the scheduled time, unless the gate names the atom.
    pub(crate) fn gate_target(
        &self,
        time: &Exact,
        zones: &[&ZoneConfig],
        direct: bool,
    ) -> Option<ScheduledPosition> {
        let (from, active) = self.segment(time);
        // Check resting atoms in the original coordinate type.
        if active.is_none() {
            let (x, y) = from;
            let selected = direct
                || zones
                    .iter()
                    .any(|z| z.from.0 <= x && x <= z.to.0 && z.from.1 <= y && y <= z.to.1);
            return selected.then(|| ScheduledPosition::at(from, None, time));
        }
        let position = ScheduledPosition::at(from, active, time);
        (direct || zones.iter().any(|zone| position.in_zone(zone))).then_some(position)
    }

    /// Gets the distance to `destination` for a move starting at `time`.
    pub(crate) fn distance_at(&self, time: &Exact, destination: Coordinates) -> Exact {
        let (from, active) = self.segment(time);
        let ScheduledPosition(x, y) = ScheduledPosition::at(from, active, time);
        let dx = Exact::from_fraction(destination.0) - x;
        let dy = Exact::from_fraction(destination.1) - y;
        // A single-axis displacement between declared positions is exact.
        if active.is_none() {
            if dx.is_zero() {
                return dy.abs();
            }
            if dy.is_zero() {
                return dx.abs();
            }
        }
        // Diagonals can have irrational lengths. Bound the precision of interrupted
        // moves too, since each interpolation cubes the previous denominator.
        decimal(dx.f64().hypot(dy.f64()))
    }
}

/// An atom's position at the start of an instruction.
pub(crate) struct ScheduledPosition(Exact, Exact);

impl ScheduledPosition {
    fn at(from: Coordinates, active: Option<&Move>, time: &Exact) -> Self {
        let Some(current) = active else {
            return Self(Exact::from_fraction(from.0), Exact::from_fraction(from.1));
        };
        // The constant-jerk curve with zero speed at both ends is 3u² - 2u³.
        let u = (time - &current.start) / (&current.end - &current.start);
        let progress = &u * &u * (Exact::from(3) - &u * Exact::from(2));
        let interpolate = |a, b| {
            let a = Exact::from_fraction(a);
            let delta = &Exact::from_fraction(b) - &a;
            a + &delta * &progress
        };
        Self(
            interpolate(from.0, current.to.0),
            interpolate(from.1, current.to.1),
        )
    }

    pub(crate) fn coordinates(&self) -> [f64; 2] {
        [self.0.f64(), self.1.f64()]
    }

    pub(crate) fn within_radius(&self, other: &Self, radius: &InteractionRadius) -> bool {
        let dx = &self.0 - &other.0;
        let dy = &self.1 - &other.1;
        // MQT QMAP computes its radius from integer trap offsets with double-precision hypot.
        if dx.denom().is_some_and(One::is_one) && dy.denom().is_some_and(One::is_one) {
            return dx.f64().hypot(dy.f64()) <= radius.value;
        }
        radius.value >= 0. && &dx * &dx + &dy * &dy <= radius.squared
    }

    pub(crate) fn in_zone(&self, zone: &ZoneConfig) -> bool {
        let exact = Exact::from_fraction;
        self.0 >= exact(zone.from.0)
            && self.1 >= exact(zone.from.1)
            && self.0 <= exact(zone.to.0)
            && self.1 <= exact(zone.to.1)
    }
}

pub(crate) struct InteractionRadius {
    value: f64,
    squared: Exact,
}

impl From<&Exact> for InteractionRadius {
    fn from(radius: &Exact) -> Self {
        Self {
            value: match radius {
                Exact::Rational(Sign::Plus, _) => radius.f64(),
                _ => f64::NAN,
            },
            squared: radius * radius,
        }
    }
}

impl InteractionRadius {
    pub(crate) fn window(&self, center: f64) -> std::ops::RangeInclusive<f64> {
        // Round both inputs outwards. Only the exact check can reject a boundary pair.
        let width = self.value.next_up();
        (center.next_down() - width)..=(center.next_up() + width)
    }
}

/// A position with an x- and a y-value
#[derive(Default, Clone, Copy)]
pub struct Position {
    pub x: f32,
    pub y: f32,
}

impl From<Position> for naviz_state::Position {
    fn from(value: Position) -> Self {
        (value.x, value.y)
    }
}

impl From<naviz_parser::config::position::Position> for Position {
    fn from(value: naviz_parser::config::position::Position) -> Self {
        let x = value.0.f32();
        let y = value.1.f32();
        Self { x, y }
    }
}

impl Mul<f32> for Position {
    type Output = Self;
    fn mul(self, rhs: f32) -> Self::Output {
        Self {
            x: self.x * rhs,
            y: self.y * rhs,
        }
    }
}

impl Add<Position> for Position {
    type Output = Self;
    fn add(self, rhs: Position) -> Self::Output {
        Self {
            x: self.x + rhs.x,
            y: self.y + rhs.y,
        }
    }
}
