//! Whether a seat went out aboard her or into the sea (Godot's SeatRoom).

use sim::match_sim::MatchSim;
use sim::room_index::RoomIndex;
use sim::sinking::cell_map::CellMap;
use sim::snapshot_field::{field, Snapshot};
use sim::surfaces::Surfaces;

/// Metres: feet this near a surface went out standing on it.
const STOOD: f64 = 0.02;

/// Out in one of her rooms or on a deck the water reached: the cold, not the sea.
pub fn out_aboard(rooms: &RoomIndex, sim: &MatchSim, snapshot: &Snapshot, seat: i32) -> bool {
    let seats = snapshot.get("seats").map(|seats| seats.as_records());
    let mine = usize::try_from(seat)
        .ok()
        .and_then(|seat| seats?.get(seat))
        .filter(|mine| field(mine, "out").as_bool());
    let Some(mine) = mine else {
        return false;
    };
    let feet = field(mine, "pos").as_vec3();
    let step = sim.config.rules.step_height;
    if sim.surfaces.borrow().under(feet, STOOD, -1) != Surfaces::NONE
        || rooms.room_at(feet, step) != -1
    {
        return true;
    }
    let pose = sim
        .schedule
        .pose_at(field(snapshot, "tick").as_i32())
        .of_piece(field(mine, "piece").as_i32());
    pose.cell_at(feet) != CellMap::NONE && rooms.room_around(feet, step) != -1
}
