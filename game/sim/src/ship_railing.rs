//! A railing span along one platform's edge, in ship space (D6). A gap in a railing is simply
//! where no span runs.
//!
//! Ported from the C# `ShipRailing.cs`; bodies are `todo!()` until its work package
//! (docs/port-plan.md) fills them.

use crate::vec2::Vec2;

/// A railing span along one platform's edge, in ship space (D6). A gap in a railing is simply where no span runs.
#[derive(Clone, Debug)]
pub struct ShipRailing {
    /// The platform, by its index in ShipLayout.Platforms, whose edge this span runs along.
    pub platform: i32,
    /// The span's ends in the ship's x/z plane, both on that platform's edge.
    pub from: Vec2,
    pub to: Vec2,
}

impl Default for ShipRailing {
    /// The C# field initializers; C#'s own default where there is none.
    fn default() -> Self {
        ShipRailing {
            platform: 0,
            from: Default::default(),
            to: Default::default(),
        }
    }
}

impl ShipRailing {
    /// A railing as this one is, its own: what a piece of her cuts (Pieces.Cut).
    pub fn copy(&self) -> ShipRailing {
        todo!()
    }
}
