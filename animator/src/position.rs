use std::ops::{Add, Mul};

use crate::to_float::ToFloat;
use fraction::{DynaFraction, Fraction, One, Sign};
use naviz_parser::config::{architecture::ZoneConfig, position::Position as Coordinates};

/// A position on an atom's path.
#[derive(Clone, Copy)]
pub(crate) struct AtomPosition {
    pub xy: [f64; 2],
    /// The coordinates from the program, unless the atom is moving.
    declared: Option<Coordinates>,
}

impl From<Coordinates> for AtomPosition {
    fn from(declared: Coordinates) -> Self {
        Self {
            xy: [declared.0.f64(), declared.1.f64()],
            declared: Some(declared),
        }
    }
}

impl AtomPosition {
    pub(crate) fn interpolated(xy: [f64; 2]) -> Self {
        Self { xy, declared: None }
    }

    pub(crate) fn distance(&self, other: &Self) -> f64 {
        (self.xy[0] - other.xy[0]).hypot(self.xy[1] - other.xy[1])
    }

    /// The coordinates for comparisons with zone boundaries and the interaction radius.
    ///
    /// Rounding a moving atom to 1e-9 absorbs floating-point errors at decimal boundaries.
    fn exact(&self) -> Coordinates {
        self.declared.unwrap_or_else(|| {
            // shortcut: saturates beyond 9.2e9, use wider fractions if programs move atoms there
            let [x, y] = self
                .xy
                .map(|v| Fraction::from((v * 1e9).round() as i64) / Fraction::from(1_000_000_000));
            (x, y)
        })
    }

    pub(crate) fn in_zone(&self, zone: &ZoneConfig) -> bool {
        let (x, y) = self.exact();
        zone.from.0 <= x && x <= zone.to.0 && zone.from.1 <= y && y <= zone.to.1
    }
}

// Input coordinates fit in u64 fractions. Their differences and squares can need larger integers.
type Exact = DynaFraction<u64>;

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
    pub(crate) fn contains(&self, a: &AtomPosition, b: &AtomPosition) -> bool {
        let (a, b) = (a.exact(), b.exact());
        let dx = Exact::from_fraction(a.0) - Exact::from_fraction(b.0);
        let dy = Exact::from_fraction(a.1) - Exact::from_fraction(b.1);
        // MQT QMAP computes its radius from integer trap offsets with double-precision hypot.
        if dx.denom().is_some_and(One::is_one) && dy.denom().is_some_and(One::is_one) {
            return dx.f64().hypot(dy.f64()) <= self.value;
        }
        self.value >= 0. && &dx * &dx + &dy * &dy <= self.squared
    }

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
