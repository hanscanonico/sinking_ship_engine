//! A boarding ladder down the side of the ship (D6, SH5): a stretch of one platform's edge that
//! a swimmer can climb up onto it from the sea, however high the platform stands. Nothing else
//! uses it — a body on deck never climbs down one.
//!
//! Ported from the C# `ShipLadder.cs`; bodies are `todo!()` until its work package
//! (docs/port-plan.md) fills them.

use crate::vec2::Vec2;

/// A boarding ladder down the side of the ship (D6, SH5): a stretch of one platform's edge that a swimmer can climb up onto it from the sea, however high the platform stands. Nothing else uses it — a body on deck never climbs down one.
#[derive(Clone, Debug)]
pub struct ShipLadder {
    /// The platform, by its index in ShipLayout.Platforms, it climbs up to.
    pub platform: i32,
    /// The stretch's ends in the ship's x/z plane, both on that platform's edge.
    pub from: Vec2,
    pub to: Vec2,
}

impl Default for ShipLadder {
    /// The C# field initializers; C#'s own default where there is none.
    fn default() -> Self {
        ShipLadder {
            platform: 0,
            from: Default::default(),
            to: Default::default(),
        }
    }
}

impl ShipLadder {
    /// A ladder as this one is, its own: what a piece of her cuts (Pieces.Cut).
    pub fn copy(&self) -> ShipLadder {
        todo!()
    }
}
