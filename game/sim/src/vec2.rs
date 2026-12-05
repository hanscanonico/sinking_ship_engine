//! A plane vector of the sim: two doubles, a value (`Vec2.cs`).

use std::cmp::Ordering;
use std::fmt;
use std::ops::{Add, Div, Index, Mul, Neg, Sub};

use crate::sim_math::SimMath;
use crate::sim_text::SimText;

/// A plane vector of the sim (C# `Vec2`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Vec2 {
    pub x: f64,
    pub y: f64,
}

impl Vec2 {
    pub const ZERO: Vec2 = Vec2::new(0.0, 0.0);

    /// Godot's UP, DOWN, LEFT and RIGHT: y grows downward in its 2D.
    pub const UP: Vec2 = Vec2::new(0.0, -1.0);
    pub const DOWN: Vec2 = Vec2::new(0.0, 1.0);
    pub const LEFT: Vec2 = Vec2::new(-1.0, 0.0);
    pub const RIGHT: Vec2 = Vec2::new(1.0, 0.0);
    pub const ONE: Vec2 = Vec2::new(1.0, 1.0);
    pub const INF: Vec2 = Vec2::new(f64::INFINITY, f64::INFINITY);

    pub const fn new(x: f64, y: f64) -> Self {
        Vec2 { x, y }
    }

    /// The unit vector at an angle in radians from the x axis toward y.
    pub fn from_angle(angle: f64) -> Vec2 {
        Vec2::new(SimMath::cos(angle), SimMath::sin(angle))
    }

    pub fn length_squared(self) -> f64 {
        self.x * self.x + self.y * self.y
    }

    pub fn length(self) -> f64 {
        SimMath::sqrt(self.length_squared())
    }

    /// This vector, shortened to at most the given length (C#'s default is 1).
    pub fn limit_length(self, max_length: f64) -> Vec2 {
        let length = self.length();
        if length > 0.0 && max_length < length {
            return self / length * max_length;
        }

        self
    }

    pub fn dot(self, other: Vec2) -> f64 {
        (self.x * other.x) + (self.y * other.y)
    }

    pub fn distance_to(self, to: Vec2) -> f64 {
        SimMath::sqrt(((self.x - to.x) * (self.x - to.x)) + ((self.y - to.y) * (self.y - to.y)))
    }

    /// Godot's normalized: this vector at length one, itself where it has none.
    pub fn normalized(self) -> Vec2 {
        let mut l = (self.x * self.x) + (self.y * self.y);
        if l != 0.0 {
            l = SimMath::sqrt(l);
            return Vec2::new(self.x / l, self.y / l);
        }

        self
    }

    /// Godot's move_toward: this vector moved toward another by delta, never past it.
    pub fn move_toward(self, to: Vec2, delta: f64) -> Vec2 {
        let vd = to - self;
        let len = vd.length();
        if len <= delta || len < SimMath::EPSILON {
            to
        } else {
            self + (vd / len * delta)
        }
    }

    /// Godot's angle: the angle from +x to this vector, atan2(y, x).
    pub fn angle(self) -> f64 {
        SimMath::atan2(self.y, self.x)
    }

    /// Godot's angle_to: the signed angle from this vector to another.
    pub fn angle_to(self, to: Vec2) -> f64 {
        SimMath::atan2((self.x * to.y) - (self.y * to.x), self.dot(to))
    }

    /// Godot's is_zero_approx: both components within its epsilon of zero.
    pub fn is_zero_approx(self) -> bool {
        SimMath::is_zero_approx(self.x) && SimMath::is_zero_approx(self.y)
    }

    /// Godot's orthogonal: (y, -x).
    pub fn orthogonal(self) -> Vec2 {
        Vec2::new(self.y, -self.x)
    }

    /// Godot's Vector2.cross: the z of the two as 3D vectors' cross product.
    pub fn cross(self, other: Vec2) -> f64 {
        (self.x * other.y) - (self.y * other.x)
    }

    /// Godot's Vector2.floor.
    pub fn floor(self) -> Vec2 {
        Vec2::new(SimMath::floor(self.x), SimMath::floor(self.y))
    }

    pub fn distance_squared_to(self, to: Vec2) -> f64 {
        ((self.x - to.x) * (self.x - to.x)) + ((self.y - to.y) * (self.y - to.y))
    }

    /// Godot's Vector2.rotated: turned by an angle, in radians.
    pub fn rotated(self, by: f64) -> Vec2 {
        let sine = SimMath::sin(by);
        let cosine = SimMath::cos(by);
        Vec2::new(
            (self.x * cosine) - (self.y * sine),
            (self.x * sine) + (self.y * cosine),
        )
    }

    /// Each component held between two vectors' own.
    pub fn clamp(self, min: Vec2, max: Vec2) -> Vec2 {
        Vec2::new(
            SimMath::clamp(self.x, min.x, max.x),
            SimMath::clamp(self.y, min.y, max.y),
        )
    }

    /// Godot's lerp: each component from + (to - from) * weight.
    pub fn lerp(self, to: Vec2, weight: f64) -> Vec2 {
        Vec2::new(
            SimMath::lerp(self.x, to.x, weight),
            SimMath::lerp(self.y, to.y, weight),
        )
    }

    pub fn is_equal_approx(self, other: Vec2) -> bool {
        SimMath::is_equal_approx(self.x, other.x) && SimMath::is_equal_approx(self.y, other.y)
    }

    /// This vector with one component another, by its axis: 0 x, any other y.
    pub fn with(self, axis: usize, value: f64) -> Vec2 {
        if axis == 0 {
            Vec2::new(value, self.y)
        } else {
            Vec2::new(self.x, value)
        }
    }

    /// Godot's order of two vectors: by x, then by y (C#'s `Compare`, -1/0/1 as an ordering).
    pub fn compare(a: Vec2, b: Vec2) -> Ordering {
        if a.x == b.x {
            return if a.y < b.y {
                Ordering::Less
            } else if a.y > b.y {
                Ordering::Greater
            } else {
                Ordering::Equal
            };
        }

        if a.x < b.x {
            Ordering::Less
        } else {
            Ordering::Greater
        }
    }

    /// This vector as a Godot vector holds it: each number the 32-bit float nearest it.
    /// For the few places a rounding of Godot's decides something of the ship's own shape
    /// — which deck a wall's top is walked as — never a body's place (docs/porting.md).
    pub fn held(self) -> Vec2 {
        Vec2::new(
            SimMath::round_to_single(self.x),
            SimMath::round_to_single(self.y),
        )
    }
}

/// A component by its axis, 0 for x and any other for y.
impl Index<usize> for Vec2 {
    type Output = f64;

    fn index(&self, axis: usize) -> &f64 {
        if axis == 0 {
            &self.x
        } else {
            &self.y
        }
    }
}

impl Add for Vec2 {
    type Output = Vec2;

    fn add(self, b: Vec2) -> Vec2 {
        Vec2::new(self.x + b.x, self.y + b.y)
    }
}

impl Sub for Vec2 {
    type Output = Vec2;

    fn sub(self, b: Vec2) -> Vec2 {
        Vec2::new(self.x - b.x, self.y - b.y)
    }
}

impl Neg for Vec2 {
    type Output = Vec2;

    fn neg(self) -> Vec2 {
        Vec2::new(-self.x, -self.y)
    }
}

impl Mul<f64> for Vec2 {
    type Output = Vec2;

    fn mul(self, scale: f64) -> Vec2 {
        Vec2::new(self.x * scale, self.y * scale)
    }
}

impl Mul<Vec2> for f64 {
    type Output = Vec2;

    fn mul(self, a: Vec2) -> Vec2 {
        Vec2::new(a.x * self, a.y * self)
    }
}

impl Div<f64> for Vec2 {
    type Output = Vec2;

    fn div(self, divisor: f64) -> Vec2 {
        Vec2::new(self.x / divisor, self.y / divisor)
    }
}

/// As C#'s `ToString`: "(x, y)", each number as .NET's "R" writes it.
impl fmt::Display for Vec2 {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "({}, {})",
            SimText::round_trip(self.x),
            SimText::round_trip(self.y)
        )
    }
}

#[cfg(test)]
mod tests {
    use super::Vec2;
    use std::cmp::Ordering;

    #[test]
    fn a_vector_answers_as_godot_does() {
        let a = Vec2::new(3.0, 4.0);
        assert_eq!(a.length(), 5.0);
        assert_eq!(a.limit_length(1.0), Vec2::new(0.6, 0.8));
        assert_eq!(a.normalized(), Vec2::new(0.6, 0.8));
        assert_eq!(Vec2::ZERO.normalized(), Vec2::ZERO);
        assert_eq!(a.orthogonal(), Vec2::new(4.0, -3.0));
        assert_eq!(a.cross(Vec2::new(1.0, 0.0)), -4.0);
        assert_eq!(a.dot(Vec2::new(1.0, 2.0)), 11.0);
        assert_eq!(a.move_toward(Vec2::ZERO, 10.0), Vec2::ZERO);
        assert_eq!(a.move_toward(Vec2::ZERO, 2.5), Vec2::new(1.5, 2.0));
        assert_eq!(a.with(1, 9.0), Vec2::new(3.0, 9.0));
        assert_eq!(a[0], 3.0);
        assert_eq!(a[1], 4.0);
        assert_eq!(-a, Vec2::new(-3.0, -4.0));
        assert_eq!(2.0 * a, a * 2.0);
        assert_eq!(a / 2.0, Vec2::new(1.5, 2.0));
        assert_eq!(a.distance_to(Vec2::ZERO), 5.0);
        assert_eq!(a.distance_squared_to(Vec2::ZERO), 25.0);
        assert_eq!(Vec2::new(1.5, -2.5).floor(), Vec2::new(1.0, -3.0));
        assert_eq!(
            Vec2::new(0.1, 0.2).held(),
            Vec2::new(0.1f32 as f64, 0.2f32 as f64)
        );
        assert_eq!(a.to_string(), "(3, 4)");
        assert_eq!(Vec2::new(0.5, -1e20).to_string(), "(0.5, -1E+20)");
    }

    #[test]
    fn vectors_order_by_x_then_y() {
        assert_eq!(
            Vec2::compare(Vec2::new(1.0, 5.0), Vec2::new(2.0, 0.0)),
            Ordering::Less
        );
        assert_eq!(
            Vec2::compare(Vec2::new(1.0, 5.0), Vec2::new(1.0, 0.0)),
            Ordering::Greater
        );
        assert_eq!(
            Vec2::compare(Vec2::new(1.0, 5.0), Vec2::new(1.0, 5.0)),
            Ordering::Equal
        );
    }
}
