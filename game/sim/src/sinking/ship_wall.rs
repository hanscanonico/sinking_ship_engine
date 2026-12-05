//! A watertight wall (§5b.2): across the hull, a bulkhead, or along it, as a hold's side. Water
//! cannot pass it below its top; a top short of the deck above lets water spill over (an
//! OverWall opening). From SH31 it is panels — where it parts two cells, one panel — each of
//! which starts to leak at one head of water across it and gives way at another, a wall the hit
//! ended beside at a share of both (§5b.1). Ship-local metres (D6).
//!
//! Ported from the C# `Sinking/ShipWall.cs`; bodies are `todo!()` until its work package
//! (docs/port-plan.md) fills them.

use crate::vec2::Vec2;

/// Across stands at x = At, Along at z = At.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Default)]
pub enum WallAxis {
    #[default]
    Across = 0,
    Along = 1,
}

/// A watertight wall (§5b.2): across the hull, a bulkhead, or along it, as a hold's side. Water cannot pass it below its top; a top short of the deck above lets water spill over (an OverWall opening). From SH31 it is panels — where it parts two cells, one panel — each of which starts to leak at one head of water across it and gives way at another, a wall the hit ended beside at a share of both (§5b.1). Ship-local metres (D6).
#[derive(Clone, Debug)]
pub struct ShipWall {
    pub name: String,
    pub axis: WallAxis,
    pub at: f64,
    /// From and to along the hull's other horizontal axis: z when Across, x when Along.
    pub span: Vec2,
    pub bottom: f64,
    pub top: f64,
    /// The head of water across it, in metres, at which it gives way.
    pub collapse_head: f64,
    /// The head at which a panel of it starts to leak, 0 for never, and the area, in m², a leaking panel passes.
    pub leak_head: f64,
    pub leak_area: f64,
    /// The cells it parts, by name, on either side.
    pub cells: Vec<String>,
}

impl ShipWall {
    /// Godot's duplicate(): another ShipWall of the same numbers, its lists its own.
    pub fn copy(&self) -> ShipWall {
        todo!()
    }

    /// Every reason this wall cannot be read; empty when it can.
    pub fn problems(&self) -> Vec<String> {
        todo!()
    }
}
