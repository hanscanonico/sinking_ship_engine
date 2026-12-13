use crate::rect2::Rect2;
use crate::vec2::Vec2;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Default)]
pub enum BlockerShape {
    #[default]
    Box = 0,
    Cylinder = 1,
}

impl BlockerShape {
    pub const COUNT: i32 = 2;

    pub fn from_i32(value: i32) -> Option<BlockerShape> {
        match value {
            0 => Some(BlockerShape::Box),
            1 => Some(BlockerShape::Cylinder),
            _ => None,
        }
    }
}

/// A deckhouse, funnel or hatch: bodies are pushed out of it, and a shove does not pass it.
#[derive(Clone, Debug)]
pub struct ShipBlocker {
    pub shape: BlockerShape,
    /// BOX: in the ship's x/z plane; position is its (x, z) minimum corner.
    pub area: Rect2,
    pub centre: Vec2,
    pub radius: f64,
    pub bottom: f64,
    pub top: f64,
    /// Inside her lines: her hull is never lofted round it. No rule reads it.
    pub fitted: bool,
    /// For the art: gear by name (DeckFurniture.GEAR), "hatch" over no opening. No rule reads it.
    pub name: String,
}

impl Default for ShipBlocker {
    fn default() -> Self {
        ShipBlocker {
            shape: Default::default(),
            area: Default::default(),
            centre: Default::default(),
            radius: 0.0,
            bottom: 0.0,
            top: 0.0,
            fitted: false,
            name: String::new(),
        }
    }
}

impl ShipBlocker {
    /// What a piece of her cuts (Pieces.Cut).
    pub fn copy(&self) -> ShipBlocker {
        self.clone()
    }
}
