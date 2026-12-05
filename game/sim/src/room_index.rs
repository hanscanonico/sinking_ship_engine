//! ShipLayout.RoomAt's answers for a layout that does not change, looked for among the rooms
//! whose areas reach the metre of x the point is in, in the layout's order — for a view asking
//! every step or frame: the Titanic has 2,268 rooms.
//!
//! Ported from the C# `RoomIndex.cs`.

use crate::ship_layout::ShipLayout;
use crate::sim_math::SimMath;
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
        let mut made = RoomIndex {
            layout,
            from: 0.0,
            slots: Vec::new(),
        };
        if made.layout.rooms.is_empty() {
            return made;
        }

        let mut low = f64::INFINITY;
        let mut high = f64::NEG_INFINITY;
        for room in &made.layout.rooms {
            low = SimMath::min(low, room.area.position.x);
            high = SimMath::max(high, room.area.end().x);
        }

        made.from = low;
        let last = made.slot_of(high);
        let mut slots: Vec<Vec<i32>> = vec![Vec::new(); (last + 1).max(0) as usize];
        for (index, room) in made.layout.rooms.iter().enumerate() {
            let area = room.area;
            let to = made.slot_of(area.end().x);
            for slot in made.slot_of(area.position.x)..=to {
                slots[slot as usize].push(index as i32);
            }
        }

        made.slots = slots;
        made
    }

    /// The first room of the layout holding a point within a step of its floor (ShipRoom.Holds), or -1 — as ShipLayout.RoomAt.
    pub fn room_at(&self, ship_point: Vec3, step: f64) -> i32 {
        let slot = self.slot_of(ship_point.x);
        if slot < 0 || slot as usize >= self.slots.len() {
            return -1;
        }

        for &index in &self.slots[slot as usize] {
            if self.layout.rooms[index as usize].holds(ship_point, step) {
                return index;
            }
        }

        -1
    }

    /// The room a point is in off its floor, as a body afloat in it is: of the rooms whose area holds it and whose floor is no more than a step over it, the one with the highest floor — the first such in the layout's order — or -1. Nothing is asked of what lies between the point and that floor: it is the room only of a point known to be inside her (ShipPose.CellAt).
    pub fn room_around(&self, ship_point: Vec3, step: f64) -> i32 {
        let slot = self.slot_of(ship_point.x);
        if slot < 0 || slot as usize >= self.slots.len() {
            return -1;
        }

        let mut found = -1;
        let mut highest = f64::NEG_INFINITY;
        for &index in &self.slots[slot as usize] {
            let room = &self.layout.rooms[index as usize];
            if room.floor_height <= highest || room.floor_height > ship_point.y + step {
                continue;
            }

            // Over its floor, in its area as ShipRoom.Holds has it.
            let on_floor = Vec3::new(ship_point.x, room.floor_height, ship_point.z);
            if room.holds(on_floor, step) {
                found = index;
                highest = room.floor_height;
            }
        }

        found
    }

    fn slot_of(&self, x: f64) -> i32 {
        SimMath::floor_to_int((x - self.from) / Self::SLOT)
    }
}
