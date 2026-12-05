//! Something solid standing on the ship (D6) — a deckhouse, a funnel, a hatch — as an upright
//! box or cylinder between two heights, in ship space. Bodies are pushed out of it in the deck
//! plane, and a shove does not pass through it.
//!
//! Ported from the C# `ShipBlocker.cs`; bodies are `todo!()` until its work package
//! (docs/port-plan.md) fills them.

use crate::rect2::Rect2;
use crate::vec2::Vec2;

/// C# `ShipBlocker.BlockerShape`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Default)]
pub enum BlockerShape {
    #[default]
    Box = 0,
    Cylinder = 1,
}

impl BlockerShape {
    /// How many values it has (C#'s `...Count` beside an enum).
    pub const COUNT: i32 = 2;

    /// The value of a number, as C#'s cast from `int` (a loader's `ReadEnum`, a snapshot's field).
    pub fn from_i32(value: i32) -> Option<BlockerShape> {
        match value {
            0 => Some(BlockerShape::Box),
            1 => Some(BlockerShape::Cylinder),
            _ => None,
        }
    }
}

/// Something solid standing on the ship (D6) — a deckhouse, a funnel, a hatch — as an upright box or cylinder between two heights, in ship space. Bodies are pushed out of it in the deck plane, and a shove does not pass through it.
#[derive(Clone, Debug)]
pub struct ShipBlocker {
    pub shape: BlockerShape,
    /// BOX: the footprint in the ship's x/z plane; position is its (x, z) minimum corner.
    pub area: Rect2,
    /// CYLINDER: the axis, in the ship's x/z plane.
    pub centre: Vec2,
    /// CYLINDER: the radius.
    pub radius: f64,
    /// The heights its underside and its top stand at.
    pub bottom: f64,
    pub top: f64,
    /// Fitted inside her lines: her hull (ShipHull) is lofted round her decks and what stood in her before, never round this, which stands where her hull already lets it (#148). No rule reads it.
    pub fitted: bool,
    /// What it is, for the art to draw it as: the gear on her open decks by its name — a capstan, an electric winch, a crane (DeckFurniture.GEAR) —, laid at a size its kind is made at, and each other part of a piece made of more than one by its kind's name and its own, a crane's "electric crane house" (DeckGear.PARTS); a hatch's coaming over no opening of her structure's, "hatch" (DeckFurniture.HATCH); empty for a wall, a house, any other hatch and all the rest, which the art reads from its shape and where it stands. No rule reads it.
    pub name: String,
}

impl Default for ShipBlocker {
    /// The C# field initializers; C#'s own default where there is none.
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
    /// A blocker as this one is, its own: what a piece of her cuts (Pieces.Cut).
    pub fn copy(&self) -> ShipBlocker {
        todo!()
    }
}
