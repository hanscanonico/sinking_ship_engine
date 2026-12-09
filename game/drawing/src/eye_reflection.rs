//! What a smooth face in the eye's room mirrors (Unity's `EyeReflection`, #224; Shoal's
//! `RoomProbe`, ADR 0004): one probe laid over the room the eye stands in and box-projected to
//! it, captured as the eye comes into the room and again every AGAIN seconds while it stays, as
//! her lamps there go. Out of every room it is off. Presentation only (D5).
//!
//! **Client glue.** Each frame, `EyeReflection::show(eye, now)` (the eye in her ship space,
//! `now` in seconds): on `Probe::Capture(at)` call `Renderer::set_room_probe(RoomProbe {
//! capture, box_min, box_max, blend: BLEND })` with the probe's points taken to the world by her
//! node, then `refresh_room_probe` (spread over frames, as Unity's time-sliced render was); on
//! `Probe::Off` take the probe away; on `Probe::Keep` leave it. Unity scaled the probe by
//! `multiplier()` to undo the indoor volume's cut of reflections (SKY); Shoal's probe stores
//! absolute luminance and is not cut, so only SEEN applies, if the client scales it at all.

use crate::axes;
use glam::Vec3 as GVec3;
use sim::room_index::RoomIndex;
use sim::ship_layout::ShipLayout;
use sim::ship_room::ShipRoom;
use sim::sinking::cell_map::CellMap;
use sim::vec3::Vec3;
use std::sync::Arc;

/// How much of the sky a smooth face inside her mirrors (Shoal's `Lighting::inside_sky`).
pub const SKY: f32 = 0.0003;

/// Seconds between captures while the eye stays in one room.
pub const AGAIN: f32 = 4.0;

/// How high over the room's floor the probe sees from: an eye's.
pub const EYE_HEIGHT: f32 = crate::eye::EYE_HEIGHT;

/// How far in from its walls the probe's reflection fades out, in metres.
pub(crate) const BLEND: f32 = 0.25;

/// How far past the room's walls, deckhead and floor the probe's box reaches (Shoal's
/// `RoomProbe::over`).
pub const OVER: f32 = BLEND + 0.05;

/// How tall a room is taken to be where no cell of hers says.
pub const HEADROOM: f32 = 2.6;

/// The share of the room as the probe saw it that a face reflects.
pub const SEEN: f32 = 0.5;

/// How far under a room's floor a point may stand and still be in it.
const STEP: f64 = 0.3;

/// How much brighter than as captured Unity's probe lit a face inside her.
pub fn multiplier() -> f32 {
    SEEN / SKY
}

/// A room's box in her ship space: its area across, its floor to the deckhead of the cell over
/// its middle, and at least HEADROOM over its floor. (min, max).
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

/// Where the probe sees from in a room's box: EYE_HEIGHT over its floor, under its deckhead.
pub(crate) fn capture_of(min: GVec3, max: GVec3) -> GVec3 {
    let middle = (min + max) * 0.5;
    GVec3::new(
        middle.x,
        f32::min(max.y - 0.1, min.y + EYE_HEIGHT),
        middle.z,
    )
}

/// The probe of a room, in her ship space.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Captured {
    pub room: usize,
    pub capture: GVec3,
    pub box_min: GVec3,
    pub box_max: GVec3,
}

/// What the probe asks of the client this frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Probe {
    /// Out of every room: no probe.
    Off,
    /// As it was.
    Keep,
    /// Laid over a room (anew, or the same one again) and captured now.
    Capture(Captured),
}

/// The probe over the eye's room.
pub struct EyeReflection {
    layout: Arc<ShipLayout>,
    rooms: RoomIndex,
    cells: Option<Arc<CellMap>>,
    room: i32,
    found: i32,
    found_box: (GVec3, GVec3),
    rendered: f32,
    /// How many captures it has asked for.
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

    /// The room the probe lies over, or -1.
    pub fn room(&self) -> i32 {
        self.room
    }

    /// Lays the probe over the room the eye stands in (a point of her ship space) — over its
    /// floor and under its deckhead —, captured as it comes in and every AGAIN seconds after.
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
