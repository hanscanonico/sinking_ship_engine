use crate::vec2::Vec2;

/// A railing span along one platform's edge, in ship space; a gap is where no span runs.
#[derive(Clone, Debug)]
pub struct ShipRailing {
    /// Index in ShipLayout.Platforms.
    pub platform: i32,
    pub from: Vec2,
    pub to: Vec2,
}

impl Default for ShipRailing {
    fn default() -> Self {
        ShipRailing {
            platform: 0,
            from: Default::default(),
            to: Default::default(),
        }
    }
}

impl ShipRailing {
    /// What a piece of her cuts (Pieces.Cut).
    pub fn copy(&self) -> ShipRailing {
        self.clone()
    }
}
