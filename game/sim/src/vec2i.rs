//! A plane vector of whole numbers: a value (`Vec2i.cs`).

use std::fmt;

use crate::vec2::Vec2;

/// A plane vector of whole numbers (C# `Vec2i`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Vec2i {
    pub x: i32,
    pub y: i32,
}

impl Vec2i {
    pub const ZERO: Vec2i = Vec2i::new(0, 0);

    pub const fn new(x: i32, y: i32) -> Self {
        Vec2i { x, y }
    }

    pub fn length_squared(self) -> i64 {
        ((self.x as i64) * (self.x as i64)) + ((self.y as i64) * (self.y as i64))
    }

    pub fn to_vec2(self) -> Vec2 {
        Vec2::new(self.x as f64, self.y as f64)
    }
}

/// As C#'s `ToString`: "(x, y)".
impl fmt::Display for Vec2i {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "({}, {})", self.x, self.y)
    }
}
