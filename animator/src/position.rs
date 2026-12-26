use std::ops::{Add, Mul};

use crate::to_float::ToFloat;
use fraction::{CheckedSub, DynaFraction, Fraction, One, Ratio, Sign, ToPrimitive};
use naviz_parser::config::architecture::ZoneConfig;

/// Keyframes retain the coordinates declared by the program until a frame is interpolated.
#[derive(Clone, Copy)]
pub(crate) enum AtomPosition {
    Exact((Fraction, Fraction)),
    Interpolated(f64, f64),
}

impl AtomPosition {
    pub(crate) fn coordinates(self) -> (f64, f64) {
        match self {
            Self::Exact((x, y)) => (x.f64(), y.f64()),
            Self::Interpolated(x, y) => (x, y),
        }
    }

    pub(crate) fn distance(self, other: Self) -> f64 {
        if let (Self::Exact((x, y)), Self::Exact((other_x, other_y))) = (self, other) {
            let delta = |a: Fraction, b: Fraction| {
                a.checked_sub(&b)
                    .map_or_else(|| a.f64() - b.f64(), ToFloat::f64)
            };
            return delta(x, other_x).hypot(delta(y, other_y));
        }
        let (x, y) = self.coordinates();
        let (other_x, other_y) = other.coordinates();
        (x - other_x).hypot(y - other_y)
    }

    pub(crate) fn gate_position(self) -> GatePosition {
        match self {
            Self::Exact((x, y)) => GatePosition(Exact::from_fraction(x), Exact::from_fraction(y)),
            Self::Interpolated(x, y) => GatePosition(exact_float(x), exact_float(y)),
        }
    }
}

// Input coordinates fit in u64 fractions. Their differences and squares can need larger integers.
type Exact = DynaFraction<u64>;

fn exact_float(value: f64) -> Exact {
    let Some(ratio) = Ratio::from_float(value) else {
        return Exact::from_fraction(Fraction::from(value));
    };
    let (numerator, denominator) = ratio.into();
    Exact::new_generic(Sign::Plus, numerator, denominator).expect("a finite float is a ratio")
}

/// A position at the start of a gate, including positions between two keyframes.
pub(crate) struct GatePosition(Exact, Exact);

impl GatePosition {
    pub(crate) fn interpolate(from: AtomPosition, to: AtomPosition, progress: f32) -> Self {
        let Self(x, y) = from.gate_position();
        let Self(to_x, to_y) = to.gate_position();
        let progress = exact_float(progress.into());
        let dx = &to_x - &x;
        let dy = &to_y - &y;
        Self(x + &dx * &progress, y + &dy * &progress)
    }

    pub(crate) fn axis(&self, vertical: bool) -> &Exact {
        if vertical {
            &self.1
        } else {
            &self.0
        }
    }

    pub(crate) fn within_radius(&self, other: &Self, radius: &InteractionRadius) -> bool {
        let dx = &self.0 - &other.0;
        let dy = &self.1 - &other.1;
        // MQT QMAP computes its radius from integer trap offsets with double-precision hypot.
        if dx.denom().is_some_and(One::is_one) && dy.denom().is_some_and(One::is_one) {
            return dx.to_f64().unwrap().hypot(dy.to_f64().unwrap()) <= radius.value;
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
    pub(crate) width: Exact,
}

impl From<&Exact> for InteractionRadius {
    fn from(radius: &Exact) -> Self {
        let value = match radius {
            Exact::Rational(sign, ratio) if sign.is_positive() => ratio.to_f64().unwrap(),
            _ => f64::NAN,
        };
        Self {
            value,
            squared: radius * radius,
            // Integer offsets use f64 and may round down into range. Fractional
            // offsets use the exact radius, even below one micrometer.
            width: radius.clone().max(Exact::from(value.next_up() as u64)),
        }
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
