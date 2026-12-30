use std::ops::{Add, Mul};

use crate::to_float::ToFloat;
use naviz_parser::config::position::Position as Coordinates;

/// How far outside a zone or the interaction radius an atom still counts as inside.
///
/// This absorbs rounding errors for atoms exactly on a decimal boundary.
pub(crate) const TOLERANCE: f64 = 1e-10;

/// A position on an atom's path, rounded to [f32] after interpolation.
#[derive(Clone, Copy)]
pub(crate) struct AtomPosition(pub [f64; 2]);

impl From<Coordinates> for AtomPosition {
    fn from((x, y): Coordinates) -> Self {
        Self([x.f64(), y.f64()])
    }
}

impl AtomPosition {
    pub(crate) fn distance(self, other: Self) -> f64 {
        (self.0[0] - other.0[0]).hypot(self.0[1] - other.0[1])
    }

    pub(crate) fn between(self, from: Self, to: Self) -> bool {
        (0..2).all(|i| from.0[i] - TOLERANCE <= self.0[i] && self.0[i] <= to.0[i] + TOLERANCE)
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
