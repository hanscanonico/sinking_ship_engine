//! Her furnaces' fires: one to each boiler front, its grate and mouth where the front's model
//! has them; it burns until the water in its cell reaches its grate, and wavers (`flame`). Ship
//! space, the sim's axes; drawn only.

use crate::furnace_fires;
use crate::machinery_fittings;
use glam::{Mat4, Vec3 as GVec3};
use sim::ship_pose::ShipPose;
use sim::ship_room::ShipRoom;
use sim::sinking::cell_map::CellMap;
use sim::vec3::Vec3;

/// The middle of a front's three furnaces over its foot, and its grate — the top of its ashpits
/// —, in the model's metres (machinery.py's furnace_z, the ashpit's top).
pub(crate) const MOUTH: f32 = 1.5;
pub(crate) const GRATE: f32 = 0.92;

/// How far proud of the front its light is, in the model's metres: clear of its doors' rings.
pub(crate) const PROUD: f32 = 0.25;

/// How far under its grate the water starts to dim a fire, in metres: it is out once the water
/// is at it.
pub(crate) const DIMMING: f64 = 0.3;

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
    /// The fire as FurnaceFires draws it.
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

/// Every boiler front's fire of a layout as FurnaceFires draws it (`FurnaceFires::new`).
pub fn fires(layout: &sim::ship_layout::ShipLayout) -> Vec<furnace_fires::Fire> {
    of(layout).iter().map(Fire::drawn).collect()
}

/// How much of its light a fire whose grate is at a point gives under a pose (of the piece it is
/// on), 0 to 1: all while its cell's water is DIMMING or more under the grate, none once at it;
/// the sea's level where the grate is in no cell.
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
    1.0 - (WAVER * crate::maths::unit(3, moment as i64))
}
