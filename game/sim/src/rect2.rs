//! Godot's Rect2 in 32-bit floats, sums rounded too, so decks that touch in Godot touch here.

use std::fmt;

use crate::sim_math::SimMath;
use crate::vec2::Vec2;

#[derive(Clone, Copy, Debug, Default)]
pub struct Rect2 {
    pub position: Vec2,
    pub size: Vec2,

    /// Worked out once: every spatial question asks it, two roundings to 32 bits each time.
    end: Vec2,
}

impl Rect2 {
    pub fn new(position: Vec2, size: Vec2) -> Self {
        let position = held(position);
        let size = held(size);
        Rect2 {
            position,
            size,
            end: held(position + size),
        }
    }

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

    pub fn end(&self) -> Vec2 {
        self.end
    }

    /// From where to where it reaches along x, or along y.
    pub fn span(&self, along_x: bool) -> (f64, f64) {
        if along_x {
            (self.position.x, self.end.x)
        } else {
            (self.position.y, self.end.y)
        }
    }

    /// Between two opposite corners, whichever they are.
    pub fn between(a: Vec2, b: Vec2) -> Rect2 {
        Rect2::from_xywh(
            SimMath::min(a.x, b.x),
            SimMath::min(a.y, b.y),
            (a.x - b.x).abs(),
            (a.y - b.y).abs(),
        )
    }

    /// Round it from its least.
    pub fn corners(&self) -> [Vec2; 4] {
        [
            self.position,
            Vec2::new(self.end.x, self.position.y),
            self.end,
            Vec2::new(self.position.x, self.end.y),
        ]
    }

    /// The least and the greatest corner of what two share; past each other if nothing.
    pub fn shared(a: Rect2, b: Rect2) -> (Vec2, Vec2) {
        (
            Vec2::new(
                SimMath::max(a.position.x, b.position.x),
                SimMath::max(a.position.y, b.position.y),
            ),
            Vec2::new(
                SimMath::min(a.end.x, b.end.x),
                SimMath::min(a.end.y, b.end.y),
            ),
        )
    }

    pub fn get_area(&self) -> f64 {
        SimMath::round_to_single(self.size.x * self.size.y)
    }

    pub fn get_center(&self) -> Vec2 {
        held(self.position + (self.size * 0.5))
    }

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

    /// Edges count as inside.
    pub fn encloses(&self, other: Rect2) -> bool {
        let end = self.end();
        let other_end = other.end();
        other.position.x >= self.position.x
            && other.position.y >= self.position.y
            && other_end.x <= end.x
            && other_end.y <= end.y
    }

    pub fn grow(&self, amount: f64) -> Rect2 {
        let by = SimMath::round_to_single(amount);
        Rect2::from_xywh(
            self.position.x - by,
            self.position.y - by,
            self.size.x + (by * 2.0),
            self.size.y + (by * 2.0),
        )
    }

    /// The middle of one of the `of` equal parts it falls into each way.
    pub fn middle_of(&self, part: [usize; 2], of: [usize; 2]) -> Vec2 {
        let along = |size: f64, way: usize| size * (part[way] as f64 + 0.5) / of[way] as f64;
        self.position + Vec2::new(along(self.size.x, 0), along(self.size.y, 1))
    }

    /// All its sides in.
    #[inline]
    pub fn covers(&self, x: f64, y: f64) -> bool {
        let end = self.end();
        x >= self.position.x && x <= end.x && y >= self.position.y && y <= end.y
    }

    /// Its least sides in, its greatest out.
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

impl PartialEq for Rect2 {
    fn eq(&self, other: &Rect2) -> bool {
        self.position == other.position && self.size == other.size
    }
}

impl fmt::Display for Rect2 {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "[P: {}, S: {}]", self.position, self.size)
    }
}

/// Each number the 32-bit float nearest it, as a Godot vector holds it.
fn held(value: Vec2) -> Vec2 {
    Vec2::new(
        SimMath::round_to_single(value.x),
        SimMath::round_to_single(value.y),
    )
}

// MatchConfig's describe walk, here where the private `end` can be named.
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
