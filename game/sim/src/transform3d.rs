//! A turn and a move of space (Godot's Transform3D), a value (`Transform3D.cs`): times a
//! point, the point turned by its basis and moved by its origin.

use std::ops::Mul;

use crate::basis::Basis;
use crate::vec3::Vec3;

/// A turn and a move (C# `Transform3D`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Transform3D {
    pub basis: Basis,
    pub origin: Vec3,
}

impl Transform3D {
    pub const IDENTITY: Transform3D = Transform3D::new(Basis::IDENTITY, Vec3::ZERO);

    pub const fn new(basis: Basis, origin: Vec3) -> Self {
        Transform3D { basis, origin }
    }

    /// Godot's affine_inverse: the way back, whatever its basis is.
    pub fn affine_inverse(&self) -> Transform3D {
        let inverse = self.basis.inverse();
        Transform3D::new(inverse, inverse * -self.origin)
    }

    /// How high a point stands once turned and moved: the y of `self * point`, the same sum
    /// to the bit, its x and z not worked out. For a reader of heights by the ten thousand.
    pub fn height_of(&self, point: Vec3) -> f64 {
        self.basis.row1.dot(point) + self.origin.y
    }
}

impl Mul<Vec3> for Transform3D {
    type Output = Vec3;

    fn mul(self, point: Vec3) -> Vec3 {
        Vec3::new(
            self.basis.row0.dot(point) + self.origin.x,
            self.basis.row1.dot(point) + self.origin.y,
            self.basis.row2.dot(point) + self.origin.z,
        )
    }
}

/// One after another: the second, then the first.
impl Mul<Transform3D> for Transform3D {
    type Output = Transform3D;

    fn mul(self, b: Transform3D) -> Transform3D {
        Transform3D::new(self.basis * b.basis, self * b.origin)
    }
}

#[cfg(test)]
mod tests {
    use super::Transform3D;
    use crate::basis::Basis;
    use crate::vec3::Vec3;

    #[test]
    fn a_transform_turns_then_moves() {
        let half = Basis::new(
            Vec3::new(-1.0, 0.0, 0.0),
            Vec3::new(0.0, 1.0, 0.0),
            Vec3::new(0.0, 0.0, -1.0),
        );
        let moved = Transform3D::new(half, Vec3::new(10.0, 0.0, 1.0));
        assert_eq!(moved * Vec3::new(1.0, 2.0, 3.0), Vec3::new(9.0, 2.0, -2.0));
        assert_eq!(
            moved.affine_inverse() * Vec3::new(9.0, 2.0, -2.0),
            Vec3::new(1.0, 2.0, 3.0)
        );
        assert_eq!(moved * moved.affine_inverse(), Transform3D::IDENTITY);
        assert_eq!(
            Transform3D::IDENTITY * Vec3::new(1.0, 2.0, 3.0),
            Vec3::new(1.0, 2.0, 3.0)
        );
    }
}
