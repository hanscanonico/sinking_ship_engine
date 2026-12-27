use crate::rect2::Rect2;
use crate::vec2::Vec2;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Default)]
pub enum BlockerShape {
    #[default]
    Box = 0,
    Cylinder = 1,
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
    /// Free-standing furniture: a match has it as one of her props (`ShipLayout::loosen`).
    pub loose: bool,
    /// The prop standing for it in a match, itself no longer solid; -1 none. Not in her data.
    pub prop: i32,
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
            loose: false,
            prop: -1,
        }
    }
}

impl ShipBlocker {
    /// In plan.
    pub fn middle(&self) -> Vec2 {
        match self.shape {
            BlockerShape::Box => self.area.get_center(),
            BlockerShape::Cylinder => self.centre,
        }
    }

    /// A staircase's own (ADR 0404): its balustrades, and what shuts the space under its lowest.
    pub const STAIR_RAIL: &'static str = "stair rail";
    pub const STAIR_SPANDREL: &'static str = "stair spandrel";
    /// The glass over one, standing on her roof.
    pub const STAIR_DOME: &'static str = "stair dome";

    pub fn in_a_stair(&self) -> bool {
        self.name == Self::STAIR_RAIL || self.name == Self::STAIR_SPANDREL
    }

    /// What a piece of her cuts (Pieces.Cut).
    pub fn copy(&self) -> ShipBlocker {
        self.clone()
    }

    /// False once a prop stands for it: no body, shove or eye meets it, no floor is cut by it.
    pub fn is_solid(&self) -> bool {
        self.prop < 0
    }
}
