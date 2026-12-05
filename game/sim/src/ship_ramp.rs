//! A standable rectangle in ship space whose height runs linearly along one axis (D6): the
//! stairs between two platforms. Seen from the side it is a solid wedge.
//!
//! Ported from the C# `ShipRamp.cs`; bodies are `todo!()` until its work package
//! (docs/port-plan.md) fills them.

use crate::rect2::Rect2;
use crate::vec2::Vec2;
use crate::vec3::Vec3;

/// C# `ShipRamp.RampAxis`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Default)]
pub enum RampAxis {
    #[default]
    X = 0,
    Z = 1,
}

impl RampAxis {
    /// How many values it has (C#'s `...Count` beside an enum).
    pub const COUNT: i32 = 2;

    /// The value of a number, as C#'s cast from `int` (a loader's `ReadEnum`, a snapshot's field).
    pub fn from_i32(value: i32) -> Option<RampAxis> {
        match value {
            0 => Some(RampAxis::X),
            1 => Some(RampAxis::Z),
            _ => None,
        }
    }
}

/// A standable rectangle in ship space whose height runs linearly along one axis (D6): the stairs between two platforms. Seen from the side it is a solid wedge.
#[derive(Clone, Debug)]
pub struct ShipRamp {
    /// The rectangle in the ship's x/z plane: position is its (x, z) minimum corner.
    pub area: Rect2,
    /// The axis the height runs along.
    pub axis: RampAxis,
    /// The height at the area's minimum along the axis.
    pub start_height: f64,
    /// The height at the area's maximum along the axis.
    pub end_height: f64,
    /// Fitted inside her lines: her hull (ShipHull) is lofted round her decks and what stood in her before, never round this, which stands where her hull already lets it (#148). No rule reads it.
    pub fitted: bool,
}

impl Default for ShipRamp {
    /// The C# field initializers; C#'s own default where there is none.
    fn default() -> Self {
        ShipRamp {
            area: Default::default(),
            axis: Default::default(),
            start_height: 0.0,
            end_height: 0.0,
            fitted: false,
        }
    }
}

impl ShipRamp {
    pub fn contains(&self, x: f64, z: f64) -> bool {
        todo!()
    }

    /// The height above the ship-plane point (x, z), held at the end heights beyond the ends.
    pub fn height_at(&self, x: f64, z: f64) -> f64 {
        todo!()
    }

    /// The lower of the two end heights: where the wedge stands.
    pub fn base(&self) -> f64 {
        todo!()
    }

    /// The two corners (x, z) of one end's edge: end 0 is the start, 1 the end.
    pub fn end_edge(&self, end: i32) -> Vec<Vec2> {
        todo!()
    }

    /// The middle of one end's edge, at that end's height.
    pub fn end_point(&self, end: i32) -> Vec3 {
        todo!()
    }

    /// A ramp as this one is, its own: what a piece of her cuts (Pieces.Cut).
    pub fn copy(&self) -> ShipRamp {
        todo!()
    }
}
