//! A space vector of the sim: three doubles, a value (`Vec3.cs`). Ship space has x toward
//! the bow, y up and z to starboard.

use std::fmt;
use std::ops::{Add, Div, Index, Mul, Neg, Sub};

use crate::sim_math::SimMath;
use crate::sim_text::SimText;

/// A space vector of the sim (C# `Vec3`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Vec3 {
    pub x: f64,
    pub y: f64,
    pub z: f64,
}

impl Vec3 {
    pub const ZERO: Vec3 = Vec3::new(0.0, 0.0, 0.0);
    pub const UP: Vec3 = Vec3::new(0.0, 1.0, 0.0);
    pub const DOWN: Vec3 = Vec3::new(0.0, -1.0, 0.0);
    pub const RIGHT: Vec3 = Vec3::new(1.0, 0.0, 0.0);

    /// Godot's FORWARD: toward -z.
    pub const FORWARD: Vec3 = Vec3::new(0.0, 0.0, -1.0);

    /// Godot's BACK: +z.
    pub const BACK: Vec3 = Vec3::new(0.0, 0.0, 1.0);

    pub const INF: Vec3 = Vec3::new(f64::INFINITY, f64::INFINITY, f64::INFINITY);

    pub const fn new(x: f64, y: f64, z: f64) -> Self {
        Vec3 { x, y, z }
    }

    pub fn dot(self, other: Vec3) -> f64 {
        (self.x * other.x) + (self.y * other.y) + (self.z * other.z)
    }

    /// The lesser of each component.
    pub fn min(self, other: Vec3) -> Vec3 {
        Vec3::new(
            SimMath::min(self.x, other.x),
            SimMath::min(self.y, other.y),
            SimMath::min(self.z, other.z),
        )
    }

    /// The greater of each component.
    pub fn max(self, other: Vec3) -> Vec3 {
        Vec3::new(
            SimMath::max(self.x, other.x),
            SimMath::max(self.y, other.y),
            SimMath::max(self.z, other.z),
        )
    }

    /// This vector at another x.
    pub fn with_x(self, x: f64) -> Vec3 {
        Vec3::new(x, self.y, self.z)
    }

    /// This vector at another height.
    pub fn with_y(self, y: f64) -> Vec3 {
        Vec3::new(self.x, y, self.z)
    }

    /// This vector at another z.
    pub fn with_z(self, z: f64) -> Vec3 {
        Vec3::new(self.x, self.y, z)
    }

    /// Godot's lerp: each component from + (to - from) * weight.
    pub fn lerp(self, to: Vec3, weight: f64) -> Vec3 {
        Vec3::new(
            SimMath::lerp(self.x, to.x, weight),
            SimMath::lerp(self.y, to.y, weight),
            SimMath::lerp(self.z, to.z, weight),
        )
    }

    pub fn cross(self, with: Vec3) -> Vec3 {
        Vec3::new(
            (self.y * with.z) - (self.z * with.y),
            (self.z * with.x) - (self.x * with.z),
            (self.x * with.y) - (self.y * with.x),
        )
    }

    pub fn length_squared(self) -> f64 {
        (self.x * self.x) + (self.y * self.y) + (self.z * self.z)
    }

    pub fn length(self) -> f64 {
        SimMath::sqrt(self.length_squared())
    }

    pub fn distance_to(self, to: Vec3) -> f64 {
        (to - self).length()
    }

    pub fn distance_squared_to(self, to: Vec3) -> f64 {
        (to - self).length_squared()
    }

    /// Godot's normalized: this vector at length one, none where it has none.
    pub fn normalized(self) -> Vec3 {
        let length_sq = self.length_squared();
        if length_sq == 0.0 {
            return Vec3::ZERO;
        }

        let length = SimMath::sqrt(length_sq);
        Vec3::new(self.x / length, self.y / length, self.z / length)
    }

    /// Godot's angle_to: the angle to another vector, in radians.
    pub fn angle_to(self, to: Vec3) -> f64 {
        SimMath::atan2(self.cross(to).length(), self.dot(to))
    }

    /// Each component held between two vectors' own.
    pub fn clamp(self, min: Vec3, max: Vec3) -> Vec3 {
        Vec3::new(
            SimMath::clamp(self.x, min.x, max.x),
            SimMath::clamp(self.y, min.y, max.y),
            SimMath::clamp(self.z, min.z, max.z),
        )
    }

    /// This vector with one component another, by its axis: 0 x, 1 y, any other z.
    pub fn with(self, axis: usize, value: f64) -> Vec3 {
        match axis {
            0 => Vec3::new(value, self.y, self.z),
            1 => Vec3::new(self.x, value, self.z),
            _ => Vec3::new(self.x, self.y, value),
        }
    }

    /// This vector as a Godot vector holds it: each number the 32-bit float nearest it.
    /// For the few places a rounding of Godot's decides something of the ship's own shape
    /// — which deck a wall's top is walked as — never a body's place (docs/porting.md).
    pub fn held(self) -> Vec3 {
        Vec3::new(
            SimMath::round_to_single(self.x),
            SimMath::round_to_single(self.y),
            SimMath::round_to_single(self.z),
        )
    }
}

/// The component along an axis: 0 x, 1 y, 2 z; any other panics, as C# throws.
impl Index<usize> for Vec3 {
    type Output = f64;

    fn index(&self, axis: usize) -> &f64 {
        match axis {
            0 => &self.x,
            1 => &self.y,
            2 => &self.z,
            _ => panic!("axis {axis} is out of range"),
        }
    }
}

impl Add for Vec3 {
    type Output = Vec3;

    fn add(self, b: Vec3) -> Vec3 {
        Vec3::new(self.x + b.x, self.y + b.y, self.z + b.z)
    }
}

impl Sub for Vec3 {
    type Output = Vec3;

    fn sub(self, b: Vec3) -> Vec3 {
        Vec3::new(self.x - b.x, self.y - b.y, self.z - b.z)
    }
}

impl Neg for Vec3 {
    type Output = Vec3;

    fn neg(self) -> Vec3 {
        Vec3::new(-self.x, -self.y, -self.z)
    }
}

impl Mul<f64> for Vec3 {
    type Output = Vec3;

    fn mul(self, scale: f64) -> Vec3 {
        Vec3::new(self.x * scale, self.y * scale, self.z * scale)
    }
}

impl Mul<Vec3> for f64 {
    type Output = Vec3;

    fn mul(self, a: Vec3) -> Vec3 {
        Vec3::new(a.x * self, a.y * self, a.z * self)
    }
}

/// Component by component, as Godot multiplies two vectors.
impl Mul<Vec3> for Vec3 {
    type Output = Vec3;

    fn mul(self, b: Vec3) -> Vec3 {
        Vec3::new(self.x * b.x, self.y * b.y, self.z * b.z)
    }
}

impl Div<f64> for Vec3 {
    type Output = Vec3;

    fn div(self, divisor: f64) -> Vec3 {
        Vec3::new(self.x / divisor, self.y / divisor, self.z / divisor)
    }
}

/// As C#'s `ToString`: "(x, y, z)", each number as .NET's "R" writes it.
impl fmt::Display for Vec3 {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "({}, {}, {})",
            SimText::round_trip(self.x),
            SimText::round_trip(self.y),
            SimText::round_trip(self.z)
        )
    }
}

#[cfg(test)]
mod tests {
    use super::Vec3;

    #[test]
    fn vectors_answer_as_godot_does() {
        let a = Vec3::new(1.0, 5.0, -2.0);
        let b = Vec3::new(2.0, 3.0, -2.5);
        assert_eq!(a.min(b), Vec3::new(1.0, 3.0, -2.5));
        assert_eq!(a.max(b), Vec3::new(2.0, 5.0, -2.0));
        assert_eq!(a * b, Vec3::new(2.0, 15.0, 5.0));
        assert_eq!(a[1], 5.0);
        assert_eq!(a.with_y(7.0), Vec3::new(1.0, 7.0, -2.0));
        assert_eq!(a.with_z(7.0), Vec3::new(1.0, 5.0, 7.0));
        assert_eq!(a.with_x(7.0), Vec3::new(7.0, 5.0, -2.0));
        assert_eq!(a.with(2, 0.5), Vec3::new(1.0, 5.0, 0.5));
    }

    #[test]
    fn a_vector_measures_and_turns() {
        let a = Vec3::new(2.0, 3.0, 6.0);
        assert_eq!(a.length(), 7.0);
        assert_eq!(a.normalized(), Vec3::new(2.0 / 7.0, 3.0 / 7.0, 6.0 / 7.0));
        assert_eq!(Vec3::ZERO.normalized(), Vec3::ZERO);
        assert_eq!(Vec3::RIGHT.cross(Vec3::UP), Vec3::BACK);
        assert_eq!(a.distance_to(Vec3::ZERO), 7.0);
        assert_eq!(a.dot(Vec3::new(1.0, 1.0, 1.0)), 11.0);
        assert_eq!(-a + a, Vec3::ZERO);
        assert_eq!(a / 2.0, Vec3::new(1.0, 1.5, 3.0));
        assert!((Vec3::RIGHT.angle_to(Vec3::UP) - std::f64::consts::FRAC_PI_2).abs() < 1e-15);
        assert_eq!(a.to_string(), "(2, 3, 6)");
    }

    #[test]
    #[should_panic]
    fn a_fourth_axis_is_refused() {
        let _ = Vec3::ZERO[3];
    }
}
