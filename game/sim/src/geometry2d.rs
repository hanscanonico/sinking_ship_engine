//! The two questions of Godot's Geometry2D the sim asks, by its own formulas
//! (`Geometry2D.cs`).

use crate::sim_math::SimMath;
use crate::vec2::Vec2;

/// Godot's Geometry2D, as far as the sim asks it (C# `Geometry2D`).
pub struct Geometry2D;

impl Geometry2D {
    /// The point of the segment from a to b nearest a point.
    pub fn get_closest_point_to_segment(point: Vec2, a: Vec2, b: Vec2) -> Vec2 {
        let p = point - a;
        let n = b - a;
        let l2 = n.length_squared();
        if l2 < 1e-20 {
            return a;
        }

        let d = n.dot(p) / l2;
        if d <= 0.0 {
            return a;
        }

        if d >= 1.0 {
            return b;
        }

        a + (n * d)
    }

    /// Whether two segments cross (Godot's segment_intersects_segment, asked only whether
    /// it gives a point): never two that are parallel or lie along one line.
    #[allow(clippy::nonminimal_bool)]
    pub fn segment_intersects_segment(from_a: Vec2, to_a: Vec2, from_b: Vec2, to_b: Vec2) -> bool {
        let b = to_a - from_a;
        let mut c = from_b - from_a;
        let mut d = to_b - from_a;
        let ab_len = b.dot(b);
        if ab_len <= 0.0 {
            return false;
        }

        let bn = b / ab_len;
        c = Vec2::new((c.x * bn.x) + (c.y * bn.y), (c.y * bn.x) - (c.x * bn.y));
        d = Vec2::new((d.x * bn.x) + (d.y * bn.y), (d.y * bn.x) - (d.x * bn.y));

        // Fail if C x B and D x B have the same sign (segments don't intersect).
        if (c.y < -SimMath::EPSILON && d.y < -SimMath::EPSILON)
            || (c.y > SimMath::EPSILON && d.y > SimMath::EPSILON)
        {
            return false;
        }

        // Fail if segments are parallel or colinear.
        if SimMath::is_equal_approx(c.y, d.y) {
            return false;
        }

        let ab_pos = d.x + ((c.x - d.x) * d.y / (d.y - c.y));

        // Fail if segment C-D crosses line A-B outside of segment A-B.
        !(ab_pos < 0.0 || ab_pos > 1.0)
    }
}

#[cfg(test)]
mod tests {
    use super::Geometry2D;
    use crate::vec2::Vec2;

    #[test]
    fn the_nearest_point_of_a_segment() {
        let a = Vec2::new(0.0, 0.0);
        let b = Vec2::new(4.0, 0.0);
        assert_eq!(
            Geometry2D::get_closest_point_to_segment(Vec2::new(1.0, 3.0), a, b),
            Vec2::new(1.0, 0.0)
        );
        assert_eq!(
            Geometry2D::get_closest_point_to_segment(Vec2::new(-1.0, 3.0), a, b),
            a
        );
        assert_eq!(
            Geometry2D::get_closest_point_to_segment(Vec2::new(9.0, 3.0), a, b),
            b
        );
        assert_eq!(
            Geometry2D::get_closest_point_to_segment(Vec2::new(9.0, 3.0), a, a),
            a
        );
    }

    #[test]
    fn segments_cross_only_where_they_meet() {
        let cross = Geometry2D::segment_intersects_segment;
        assert!(cross(
            Vec2::new(0.0, 0.0),
            Vec2::new(2.0, 2.0),
            Vec2::new(0.0, 2.0),
            Vec2::new(2.0, 0.0)
        ));
        assert!(!cross(
            Vec2::new(0.0, 0.0),
            Vec2::new(1.0, 1.0),
            Vec2::new(3.0, 0.0),
            Vec2::new(4.0, -1.0)
        ));
        assert!(
            !cross(
                Vec2::new(0.0, 0.0),
                Vec2::new(2.0, 0.0),
                Vec2::new(0.0, 1.0),
                Vec2::new(2.0, 1.0)
            ),
            "parallel"
        );
        assert!(
            !cross(
                Vec2::new(0.0, 0.0),
                Vec2::new(2.0, 0.0),
                Vec2::new(1.0, 0.0),
                Vec2::new(3.0, 0.0)
            ),
            "along one line"
        );
        assert!(
            !cross(
                Vec2::new(0.0, 0.0),
                Vec2::new(0.0, 0.0),
                Vec2::new(0.0, 1.0),
                Vec2::new(0.0, -1.0)
            ),
            "a point"
        );
    }
}
