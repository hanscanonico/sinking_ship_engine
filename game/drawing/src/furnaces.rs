//! Her furnaces' fires (the Godot game's ShipLamp of kind FIRE, as LinerBoiler.lights and
//! EngineRoom.lights place them): one to each boiler front MachineryFittings sets down — a
//! double-ended boiler's two, a boiler set in a bulkhead's one —, its grate and its mouth where
//! the front's model has them (tools/models/machinery.py), and the way out of the front into the
//! stokehold. A fire burns until the water in its cell reaches its grate, dimming over the last
//! DIMMING under it, as the pose has that water and nothing else; and it wavers as a fire does
//! (`flame`). Ship space, the sim's axes; drawn only (Unity's `Furnaces`).
//!
//! **Client glue.** `FurnaceFires::new(furnaces::fires(layout))` at load; each tick
//! `show(|fire| furnaces::burning(pose, fire.grate))` with the pose of the piece the grate is on
//! (`fx_pieces::at`); each frame `waver(seconds, eye, furnaces::flame)`.

use crate::furnace_fires;
use crate::machinery_fittings;
use glam::{Mat4, Vec3 as GVec3};
use sim::ship_pose::ShipPose;
use sim::ship_room::ShipRoom;
use sim::sinking::cell_map::CellMap;
use sim::vec3::Vec3;

/// The middle of a front's three furnaces over its foot, and its grate — the top of its ashpits
/// —, in the model's metres (machinery.py's furnace_z, the ashpit's top).
pub const MOUTH: f32 = 1.5;
pub const GRATE: f32 = 0.92;

/// How far proud of the front its light is, in the model's metres: clear of its doors' rings.
pub const PROUD: f32 = 0.25;

/// How far under its grate the water starts to dim a fire, in metres: it is out once the water
/// is at it.
pub const DIMMING: f64 = 0.3;

/// How much a fire wavers at most, a share of its full light, and how many times a second it
/// changes its mind (the Godot game's ShipLamp.FIRE_WAVER and FIRE_RATE).
pub const WAVER: f64 = 0.3;
pub const RATE: f64 = 7.0;

/// A boiler front's fire.
#[derive(Clone, Debug)]
pub struct Fire<'a> {
    /// Where the front is set down: its model's place, ship space.
    pub place: Mat4,
    /// The middle of its grate and of its mouth, ship space, the sim's axes; and the way out of
    /// it, level.
    pub grate: Vec3,
    pub mouth: Vec3,
    pub out: Vec3,
    /// The room it stokes.
    pub room: &'a ShipRoom,
}

impl Fire<'_> {
    /// The fire as C3's FurnaceFires draws it.
    pub fn drawn(&self) -> furnace_fires::Fire {
        furnace_fires::Fire {
            grate: self.grate,
            mouth: self.mouth,
            out: self.out,
        }
    }
}

/// Every boiler front's fire of a layout, in the order MachineryFittings sets the fronts down.
pub fn of(layout: &sim::ship_layout::ShipLayout) -> Vec<Fire<'_>> {
    let mut fires = Vec::new();
    for placed in machinery_fittings::placements(layout, None) {
        if placed.part != machinery_fittings::FRONT {
            continue;
        }

        let place = placed.place;
        // Out of its face: the model's -Y in Blender, its glTF +Z (fittings::stand).
        let mut outward = place.transform_vector3(GVec3::Z);
        outward.y = 0.0;
        let outward = outward.normalize();
        let grate = place.transform_point3(GVec3::new(0.0, GRATE, 0.0));
        let mouth = place.transform_point3(GVec3::new(0.0, MOUTH, 0.0));
        fires.push(Fire {
            place,
            grate: crate::axes::to_sim(grate),
            mouth: crate::axes::to_sim(mouth + (outward * PROUD)),
            out: crate::axes::to_sim(outward),
            room: placed.room,
        });
    }

    fires
}

/// Every boiler front's fire of a layout as C3's FurnaceFires draws it (`FurnaceFires::new`).
pub fn fires(layout: &sim::ship_layout::ShipLayout) -> Vec<furnace_fires::Fire> {
    of(layout).iter().map(Fire::drawn).collect()
}

/// How much of its light a fire whose grate is at a point gives under a pose — of the piece of
/// her it is on —, 0 to 1: all of it while the water of its cell is DIMMING under the grate or
/// further, nothing once the water is at it; the sea's level where the grate is in no cell. A
/// cell's water counts where it has run to the grate (Reached) and stands over its floor
/// (ShipPose.WetAt's rule).
pub fn burning(pose: &ShipPose, grate: Vec3) -> f64 {
    let height = pose.world_height(grate);
    let cell = if pose.levels.is_empty() {
        CellMap::NONE
    } else {
        pose.cell_at(grate)
    };
    let mut level = 0.0;
    if cell != CellMap::NONE {
        level = pose.levels[cell as usize];
        let cells = pose
            .cells
            .as_ref()
            .expect("a pose with levels has her cells");
        let floor = pose.world_height(Vec3::new(grate.x, cells.floor_of(cell), grate.z));
        if level <= floor + CellMap::DRY || !pose.reached(cell, grate) {
            return 1.0;
        }
    }

    ((height - level) / DIMMING).clamp(0.0, 1.0)
}

/// How bright a fire burns at a moment, in seconds, 0.7 to 1 of its full light: the same at the
/// same moment every time (ShipLamp.flame).
pub fn flame(clock: f64) -> f64 {
    let moment = (clock * RATE).floor();
    let mut roll = ((moment * 78.233) + 12.9898).sin() * 43758.5453;
    roll -= roll.floor();
    1.0 - (WAVER * roll)
}
