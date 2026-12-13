//! A boarding ladder: a swimmer climbs it from the sea however high it stands; never climbed down.

use crate::vec2::Vec2;

#[derive(Clone, Debug)]
pub struct ShipLadder {
    /// Index in ShipLayout.Platforms.
    pub platform: i32,
    /// Both ends on that platform's edge.
    pub from: Vec2,
    pub to: Vec2,
}

impl Default for ShipLadder {
    fn default() -> Self {
        ShipLadder {
            platform: 0,
            from: Default::default(),
            to: Default::default(),
        }
    }
}

impl ShipLadder {
    /// What a piece of her cuts (Pieces.Cut).
    pub fn copy(&self) -> ShipLadder {
        self.clone()
    }
}
