//! A rectangle in a plane (Godot's Rect2): its least corner and its size, a value
//! (`Rect2.cs`).
//!
//! Held as Godot holds one — each number the 32-bit float nearest it, and every sum of its
//! own (its end, its middle, what it merges and holds) rounded to one: a deck's end is
//! where the next deck starts only as Godot adds them, and two that touch there must touch
//! here, where a body stands on the seam. The one place the sim rounds what it works out.

use std::fmt;

use crate::sim_math::SimMath;
use crate::vec2::Vec2;

/// A rectangle in a plane (C# `Rect2`).
#[derive(Clone, Copy, Debug, Default)]
pub struct Rect2 {
    pub position: Vec2,
    pub size: Vec2,

    /// Its end, worked out once as it is made, never again each time it is asked: the
    /// spatial questions ask it of every area they pass, each time two roundings to 32 bits.
    end: Vec2,
}

impl Rect2 {
    /// A rectangle by its corner and size, each number held as a 32-bit float.
    pub fn new(position: Vec2, size: Vec2) -> Self {
        let position = held(position);
        let size = held(size);
        Rect2 {
            position,
            size,
            end: held(position + size),
        }
    }

    /// A rectangle by its corner's x and y, its width and its height (C#'s second constructor).
    pub fn from_xywh(x: f64, y: f64, width: f64, height: f64) -> Self {
        let position = Vec2::new(SimMath::round_to_single(x), SimMath::round_to_single(y));
        let size = Vec2::new(
            SimMath::round_to_single(width),
            SimMath::round_to_single(height),
        );
        Rect2 {
            position,
            size,
            end: held(position + size),
        }
    }

    /// Its greatest corner: its position plus its size.
    pub fn end(&self) -> Vec2 {
        self.end
    }

    /// Godot's get_area: its width by its depth, as one 32-bit float.
    pub fn get_area(&self) -> f64 {
        SimMath::round_to_single(self.size.x * self.size.y)
    }

    /// Its middle: its position plus half its size.
    pub fn get_center(&self) -> Vec2 {
        held(self.position + (self.size * 0.5))
    }

    /// Godot's merge: the least rectangle round this one and another.
    pub fn merge(&self, other: Rect2) -> Rect2 {
        let low = Vec2::new(
            SimMath::min(other.position.x, self.position.x),
            SimMath::min(other.position.y, self.position.y),
        );
        let other_end = other.end();
        let end = self.end();
        let high = Vec2::new(
            SimMath::max(other_end.x, end.x),
            SimMath::max(other_end.y, end.y),
        );
        Rect2::new(low, high - low)
    }

    /// Godot's expand: this rectangle grown to hold a point.
    pub fn expand(&self, to: Vec2) -> Rect2 {
        let mut begin_x = self.position.x;
        let mut begin_y = self.position.y;
        let end = self.end();
        let mut end_x = end.x;
        let mut end_y = end.y;
        if to.x < begin_x {
            begin_x = to.x;
        }

        if to.y < begin_y {
            begin_y = to.y;
        }

        if to.x > end_x {
            end_x = to.x;
        }

        if to.y > end_y {
            end_y = to.y;
        }

        Rect2::from_xywh(begin_x, begin_y, end_x - begin_x, end_y - begin_y)
    }

    /// Godot's intersects: whether two rectangles overlap — or touch, with their borders.
    pub fn intersects(&self, other: Rect2, include_borders: bool) -> bool {
        let end = self.end();
        let other_end = other.end();
        if include_borders {
            if self.position.x > other_end.x {
                return false;
            }

            if end.x < other.position.x {
                return false;
            }

            if self.position.y > other_end.y {
                return false;
            }

            if end.y < other.position.y {
                return false;
            }
        } else {
            if self.position.x >= other_end.x {
                return false;
            }

            if end.x <= other.position.x {
                return false;
            }

            if self.position.y >= other_end.y {
                return false;
            }

            if end.y <= other.position.y {
                return false;
            }
        }

        true
    }

    /// Godot's encloses: whether another rectangle lies wholly in this one, edges with it.
    pub fn encloses(&self, other: Rect2) -> bool {
        let end = self.end();
        let other_end = other.end();
        other.position.x >= self.position.x
            && other.position.y >= self.position.y
            && other_end.x <= end.x
            && other_end.y <= end.y
    }

    /// This rectangle with every side moved out by an amount.
    pub fn grow(&self, amount: f64) -> Rect2 {
        let by = SimMath::round_to_single(amount);
        Rect2::from_xywh(
            self.position.x - by,
            self.position.y - by,
            self.size.x + (by * 2.0),
            self.size.y + (by * 2.0),
        )
    }

    /// Whether a point is in it: its least sides in, its greatest out.
    pub fn has_point(&self, point: Vec2) -> bool {
        let end = self.end();
        if point.x < self.position.x {
            return false;
        }

        if point.y < self.position.y {
            return false;
        }

        if point.x >= end.x {
            return false;
        }

        if point.y >= end.y {
            return false;
        }

        true
    }
}

/// Two rectangles are equal by their corner and size (as C#'s `Equals`).
impl PartialEq for Rect2 {
    fn eq(&self, other: &Rect2) -> bool {
        self.position == other.position && self.size == other.size
    }
}

/// As C#'s `ToString`: "[P: (x, y), S: (w, h)]".
impl fmt::Display for Rect2 {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "[P: {}, S: {}]", self.position, self.size)
    }
}

/// A vector as a Godot vector holds it: each number the 32-bit float nearest it.
fn held(value: Vec2) -> Vec2 {
    Vec2::new(
        SimMath::round_to_single(value.x),
        SimMath::round_to_single(value.y),
    )
}

// Its data hash's walk (MatchConfig.Describe), here where its cache can be named.
crate::match_config::describe_fields!(crate::rect2::Rect2 {
    "Position=" => position,
    ",Size=" => size,
} unhashed: end);

#[cfg(test)]
mod tests {
    use super::Rect2;
    use crate::vec2::Vec2;

    const FLOAT: f64 = 2e-6;

    fn near(found: f64, expected: f64) {
        assert!((found - expected).abs() <= FLOAT, "{found} for {expected}");
    }

    /// Godot 4.7.1's own answers (MathsTests.RectGrowsAndHoldsPointsAsGodotDoes).
    #[test]
    fn rect_grows_and_holds_points_as_godot_does() {
        let rect = Rect2::from_xywh(-11.6, -4.0, 6.6, 8.0);
        near(rect.end().x, -5.0000005);
        near(rect.end().y, 4.0);
        let grown = rect.grow(0.001);
        near(grown.position.x, -11.601001);
        near(grown.position.y, -4.001);
        near(grown.size.x, 6.6019998);
        near(grown.size.y, 8.002);

        // Its least sides in, its greatest out.
        assert!(rect.has_point(Vec2::new(-11.6, -4.0)));
        assert!(!rect.has_point(Vec2::new(-5.0, 4.0)));
        assert!(!rect.has_point(Vec2::new(-5.0, 0.0)));
        assert!(rect.has_point(Vec2::new(-8.0, 3.999)));
        assert!(!rect.has_point(Vec2::new(-11.7, 0.0)));
    }

    #[test]
    fn its_numbers_and_sums_are_thirty_two_bit_floats() {
        let rect = Rect2::new(Vec2::new(0.1, 0.2), Vec2::new(0.3, 0.7));
        assert_eq!(rect.position, Vec2::new(0.1f32 as f64, 0.2f32 as f64));
        assert_eq!(rect.size, Vec2::new(0.3f32 as f64, 0.7f32 as f64));
        assert_eq!(
            rect.end(),
            Vec2::new((0.1f32 + 0.3f32) as f64, (0.2f32 + 0.7f32) as f64)
        );
        assert_eq!(rect.get_area(), (0.3f32 * 0.7f32) as f64);
        assert_eq!(
            rect.get_center(),
            Vec2::new(
                (0.1f32 + 0.3f32 * 0.5) as f64,
                (0.2f32 + 0.7f32 * 0.5) as f64
            )
        );
        assert_eq!(rect, Rect2::from_xywh(0.1, 0.2, 0.3, 0.7));
    }

    #[test]
    fn rectangles_merge_meet_and_hold() {
        let a = Rect2::from_xywh(0.0, 0.0, 2.0, 2.0);
        let b = Rect2::from_xywh(2.0, 1.0, 1.0, 3.0);
        assert_eq!(a.merge(b), Rect2::from_xywh(0.0, 0.0, 3.0, 4.0));
        assert!(!a.intersects(b, false));
        assert!(a.intersects(b, true));
        assert!(a.intersects(Rect2::from_xywh(1.0, 1.0, 5.0, 5.0), false));
        assert!(a.merge(b).encloses(a));
        assert!(!a.encloses(b));
        assert_eq!(
            a.expand(Vec2::new(-1.0, 5.0)),
            Rect2::from_xywh(-1.0, 0.0, 3.0, 5.0)
        );
        assert_eq!(a.to_string(), "[P: (0, 0), S: (2, 2)]");
    }
}
