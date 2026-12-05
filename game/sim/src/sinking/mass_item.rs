//! A share of the ship's weight (§5b.2): how heavy, where its centre is, and the stretch of
//! hull it bears on. Ship-local metres (D6).
//!
//! Ported from the C# `Sinking/MassItem.cs`.

use crate::vec2::Vec2;
use crate::vec3::Vec3;

/// A share of the ship's weight (§5b.2): how heavy, where its centre is, and the stretch of hull it bears on. Ship-local metres (D6).
#[derive(Clone, Debug)]
pub struct MassItem {
    pub name: String,
    /// In kilograms.
    pub mass: f64,
    pub centre: Vec3,
    /// The x it bears on the hull from and to.
    pub along: Vec2,
}

impl Default for MassItem {
    /// The C# field initializers; C#'s own default where there is none.
    fn default() -> Self {
        MassItem {
            name: String::new(),
            mass: 0.0,
            centre: Default::default(),
            along: Default::default(),
        }
    }
}

impl MassItem {
    /// Godot's duplicate(): another MassItem of the same numbers, its lists its own.
    pub fn copy(&self) -> MassItem {
        self.clone()
    }

    /// Every reason this item cannot be read; empty when it can.
    pub fn problems(&self) -> Vec<String> {
        let mut found = Vec::new();
        if self.mass <= 0.0 {
            found.push(format!(
                "structure: mass item {} must weigh something",
                self.name
            ));
        }

        if self.along.y <= self.along.x
            || self.centre.x < self.along.x
            || self.centre.x > self.along.y
        {
            found.push(format!(
                "structure: mass item {} must bear on the hull about its centre",
                self.name
            ));
        }

        found
    }
}
