//! A box along the axes (Godot's AABB): its least corner and its size, a value (`Aabb.cs`).

use std::fmt;

use crate::vec3::Vec3;

/// A box along the axes (C# `Aabb`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Aabb {
    pub position: Vec3,
    pub size: Vec3,
}

impl Aabb {
    pub const fn new(position: Vec3, size: Vec3) -> Self {
        Aabb { position, size }
    }

    /// Its greatest corner: its position plus its size.
    pub fn end(&self) -> Vec3 {
        self.position + self.size
    }

    /// Its middle: its position plus half its size.
    pub fn get_center(&self) -> Vec3 {
        self.position + (self.size * 0.5)
    }

    /// The least box round this one and another.
    pub fn merge(&self, other: Aabb) -> Aabb {
        let beg1 = self.position;
        let beg2 = other.position;
        let end1 = self.size + beg1;
        let end2 = other.size + beg2;
        let min = Vec3::new(
            if beg1.x < beg2.x { beg1.x } else { beg2.x },
            if beg1.y < beg2.y { beg1.y } else { beg2.y },
            if beg1.z < beg2.z { beg1.z } else { beg2.z },
        );
        let max = Vec3::new(
            if end1.x > end2.x { end1.x } else { end2.x },
            if end1.y > end2.y { end1.y } else { end2.y },
            if end1.z > end2.z { end1.z } else { end2.z },
        );
        Aabb::new(min, max - min)
    }
}

/// As C#'s `ToString`: "[P: (x, y, z), S: (x, y, z)]".
impl fmt::Display for Aabb {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "[P: {}, S: {}]", self.position, self.size)
    }
}

#[cfg(test)]
mod tests {
    use super::Aabb;
    use crate::vec3::Vec3;

    /// Godot 4.7.1's own answers (MathsTests.BoxesMergeAsGodotDoes).
    #[test]
    fn boxes_merge_as_godot_does() {
        let merged = Aabb::new(Vec3::new(1.0, 2.0, 3.0), Vec3::new(2.0, 2.0, 2.0)).merge(
            Aabb::new(Vec3::new(-1.0, 3.0, 4.0), Vec3::new(1.0, 5.0, 0.5)),
        );
        assert_eq!(merged.position, Vec3::new(-1.0, 2.0, 3.0));
        assert_eq!(merged.size, Vec3::new(4.0, 6.0, 2.0));
        assert_eq!(merged.end(), Vec3::new(3.0, 8.0, 5.0));
        assert_eq!(merged.get_center(), Vec3::new(1.0, 5.0, 4.0));
    }
}
