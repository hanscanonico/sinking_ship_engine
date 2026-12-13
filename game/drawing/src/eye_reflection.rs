//! One box-projected probe over the eye's room (ADR 0004), recaptured every AGAIN seconds.

use crate::axes;
use glam::Vec3 as GVec3;
use sim::room_index::RoomIndex;
use sim::ship_layout::ShipLayout;
use sim::ship_room::ShipRoom;
use sim::sinking::cell_map::CellMap;
use sim::vec3::Vec3;
use std::sync::Arc;

/// Shoal's `Lighting::inside_sky`.
pub const SKY: f32 = 0.0003;

pub const AGAIN: f32 = 4.0;

pub const EYE_HEIGHT: f32 = crate::eye::EYE_HEIGHT;

/// Metres in from the walls over which the reflection fades out.
pub(crate) const BLEND: f32 = 0.25;

/// Shoal's `RoomProbe::over`.
pub const OVER: f32 = BLEND + 0.05;

/// Where no cell of hers says how tall a room is.
pub const HEADROOM: f32 = 2.6;

/// Shoal's probe stores absolute luminance and is not cut indoors: of `multiplier()`, only SEEN.
pub const SEEN: f32 = 0.5;

/// How far under a room's floor a point may stand and still be in it.
const STEP: f64 = 0.3;

/// How much brighter than as captured Unity's probe lit a face inside her.
pub fn multiplier() -> f32 {
    SEEN / SKY
}

/// Floor to the deckhead of the cell over its middle, at least HEADROOM; (min, max).
pub fn box_of(room: &ShipRoom, cells: Option<&CellMap>) -> (GVec3, GVec3) {
    let middle = room.area.get_center();
    let floor = room.floor_height;
    let mut top = floor + HEADROOM as f64;
    let inside = Vec3::new(middle.x, floor + 1.0, middle.y);
    if let Some(cells) = cells {
        let cell = cells.cell_at(inside);
        if cell != CellMap::NONE {
            top = f64::max(top, cells.structure().cells[cell as usize].high.y);
        }
    }

    let low = axes::point_of(room.area.position.x, floor, room.area.position.y);
    let high = axes::point_of(
        room.area.position.x + room.area.size.x,
        top,
        room.area.position.y + room.area.size.y,
    );
    (low.min(high), low.max(high))
}

pub(crate) fn capture_of(min: GVec3, max: GVec3) -> GVec3 {
    let middle = (min + max) * 0.5;
    GVec3::new(
        middle.x,
        f32::min(max.y - 0.1, min.y + EYE_HEIGHT),
        middle.z,
    )
}

/// Ship space.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Captured {
    pub room: usize,
    pub capture: GVec3,
    pub box_min: GVec3,
    pub box_max: GVec3,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Probe {
    Off,
    Keep,
    Capture(Captured),
}

pub struct EyeReflection {
    layout: Arc<ShipLayout>,
    rooms: RoomIndex,
    cells: Option<Arc<CellMap>>,
    room: i32,
    found: i32,
    found_box: (GVec3, GVec3),
    rendered: f32,
    pub renders: usize,
}

impl EyeReflection {
    pub fn new(layout: Arc<ShipLayout>, cells: Option<Arc<CellMap>>) -> EyeReflection {
        EyeReflection {
            rooms: RoomIndex::new(layout.clone()),
            layout,
            cells,
            room: -1,
            found: -1,
            found_box: (GVec3::ZERO, GVec3::ZERO),
            rendered: f32::NEG_INFINITY,
            renders: 0,
        }
    }

    /// -1 for none.
    pub fn room(&self) -> i32 {
        self.room
    }

    /// `eye` in her ship space; over the room's deckhead counts as out of it.
    pub fn show(&mut self, eye: Vec3, now: f32) -> Probe {
        let room = self.rooms.room_around(eye, STEP);
        if room >= 0 && room != self.found {
            self.found = room;
            self.found_box = box_of(&self.layout.rooms[room as usize], self.cells.as_deref());
        }

        if room < 0 || axes::point(eye).y > self.found_box.1.y {
            let was = self.room;
            self.room = -1;
            return if was >= 0 { Probe::Off } else { Probe::Keep };
        }

        if room == self.room && now - self.rendered < AGAIN {
            return Probe::Keep;
        }

        self.room = room;
        self.rendered = now;
        self.renders += 1;
        let (box_min, box_max) = self.found_box;
        Probe::Capture(Captured {
            room: room as usize,
            capture: capture_of(box_min, box_max),
            box_min,
            box_max,
        })
    }
}
