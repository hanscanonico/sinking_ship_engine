//! A bonus spot of hers (D6, #307): a point on a floor in a room below her main deck — a room
//! whose floor stands under zero — where a bonus can come aboard, one in each such room. Her
//! layout puts it there; the seed says which spot and when (BonusPlan).
//!
//! Ported from the C# `ShipBonusSpot.cs`; bodies are `todo!()` until its work package
//! (docs/port-plan.md) fills them.

use crate::vec3::Vec3;

/// A bonus spot of hers (D6, #307): a point on a floor in a room below her main deck — a room whose floor stands under zero — where a bonus can come aboard, one in each such room. Her layout puts it there; the seed says which spot and when (BonusPlan).
#[derive(Clone, Debug)]
pub struct ShipBonusSpot {
    /// Where a bonus there lies, ship-local: a point on its room's floor.
    pub point: Vec3,
    /// The room it lies in, by its index in ShipLayout.Rooms. Left unset, -1, it lies in none, which ShipLayout.Problems() refuses.
    pub room: i32,
}
