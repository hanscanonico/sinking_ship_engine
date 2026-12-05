//! ShipLayout.RoomAt's answers for a layout that does not change, looked for among the rooms
//! whose areas reach the metre of x the point is in, in the layout's order — for a view asking
//! every step or frame: the Titanic has 2,268 rooms.
//!
//! Ported from the C# `RoomIndex.cs`; bodies are `todo!()` until its work package
//! (docs/port-plan.md) fills them.

use crate::ship_layout::ShipLayout;
use crate::vec3::Vec3;
use std::sync::Arc;

/// ShipLayout.RoomAt's answers for a layout that does not change, looked for among the rooms whose areas reach the metre of x the point is in, in the layout's order — for a view asking every step or frame: the Titanic has 2,268 rooms.
#[derive(Clone, Debug)]
pub struct RoomIndex {
    layout: Arc<ShipLayout>,
    from: f64,
    /// Per stretch of x from _from on, the rooms reaching into it, in order.
    slots: Vec<Vec<i32>>,
}

impl RoomIndex {
    /// How wide each stretch of x is, in metres.
    pub const SLOT: f64 = 1.0;

    pub fn new(layout: Arc<ShipLayout>) -> Self {
        todo!()
    }

    /// The first room of the layout holding a point within a step of its floor (ShipRoom.Holds), or -1 — as ShipLayout.RoomAt.
    pub fn room_at(&self, ship_point: Vec3, step: f64) -> i32 {
        todo!()
    }

    /// The room a point is in off its floor, as a body afloat in it is: of the rooms whose area holds it and whose floor is no more than a step over it, the one with the highest floor — the first such in the layout's order — or -1. Nothing is asked of what lies between the point and that floor: it is the room only of a point known to be inside her (ShipPose.CellAt).
    pub fn room_around(&self, ship_point: Vec3, step: f64) -> i32 {
        todo!()
    }
}
