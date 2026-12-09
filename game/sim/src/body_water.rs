//! The water a body off its feet is in, asked the one way by all that Movement floats, sinks or
//! drops into it. A body in a cell's box with no floor of hers under its feet is outside her
//! walls, in the sea; nor is the water of the cell under a floor it lies on its own (OverFloor).

use crate::brawl_rules::BrawlRules;
use crate::ship_pose::ShipPose;
use crate::sim_math::SimMath;
use crate::sinking::cell_map::CellMap;
use crate::surfaces::Surfaces;
use crate::vec3::Vec3;
use std::sync::Arc;

/// The water a body off its feet is in, for all that Movement floats, sinks or drops into it.
pub struct BodyWater;

impl BodyWater {
    /// How far over a body's feet the floor under them is looked for, in metres (est.): feet lying on a floor are at its height as a Godot vector keeps it, which may round to a hair under the floor — the trawler's lower deck, 2.2 m down — and that floor is theirs still.
    pub const ON_FLOOR: f64 = 0.001;

    /// Whether feet are outside her walls though in one of her cells' boxes under a pose: in a cell, with no floor of the surfaces under them.
    pub fn outside(surfaces: &Surfaces, pose: &Arc<ShipPose>, feet: Vec3) -> bool {
        pose.cell_at(feet) != CellMap::NONE && Self::floor_under(surfaces, feet) == Surfaces::NONE
    }

    /// The floor of the surfaces under feet, or the one they lie on (Surfaces.Landing, from OnFloor over them): Surfaces.None where there is none.
    pub fn floor_under(surfaces: &Surfaces, feet: Vec3) -> i32 {
        surfaces.landing(
            Vec3::new(feet.x, feet.y + Self::ON_FLOOR, feet.z),
            Surfaces::NONE,
        )
    }

    /// The ship-local height the water feet are in stands at over them (ShipPose.WaterHeight): the sea's, outside her walls; the water's they hang in from under its floor (HungIn), where their own cell has none for them.
    pub fn height(
        surfaces: &Surfaces,
        rules: &Arc<BrawlRules>,
        pose: &Arc<ShipPose>,
        feet: Vec3,
    ) -> f64 {
        if Self::outside(surfaces, pose, feet) {
            return pose.height_of(0.0, feet);
        }

        if surfaces.wet(feet, pose) {
            return pose.water_height(feet);
        }

        let over = Self::hung_in(rules, pose, feet);
        if over.is_nan() {
            pose.water_height(feet)
        } else {
            over
        }
    }

    /// Whether feet are under the water they are in (Surfaces.Wet): the sea's, outside her walls; the water's they hang in from under its floor (HungIn).
    pub fn wet(
        surfaces: &Surfaces,
        rules: &Arc<BrawlRules>,
        pose: &Arc<ShipPose>,
        feet: Vec3,
    ) -> bool {
        if Self::outside(surfaces, pose, feet) {
            return pose.wet_at(feet, pose.world_height(feet), CellMap::NONE);
        }

        surfaces.wet(feet, pose) || !Self::hung_in(rules, pose, feet).is_nan()
    }

    /// The ship-local height of the water feet, dry in their own cell, hang in from under its
    /// floor (within step_height under a cell deep enough to swim in); NaN where there is none.
    /// Without it a swimmer at a stair head flickers in and out of the water several times a second.
    pub fn hung_in(rules: &Arc<BrawlRules>, pose: &Arc<ShipPose>, feet: Vec3) -> f64 {
        let over = Vec3::new(feet.x, feet.y + rules.step_height, feet.z);
        let cell = pose.cell_at(over);
        if cell == CellMap::NONE || cell == pose.cell_at(feet) {
            return f64::NAN;
        }

        let water = pose.water_height(over);
        let cells = pose
            .cells
            .as_ref()
            .expect("a pose with a cell has her cells");
        if water - cells.floor_of(cell) >= rules.stand_depth {
            water
        } else {
            f64::NAN
        }
    }

    /// Feet, or the point over them on the surface they went under this tick, come from feetBefore's height: under a flooded room's floor lies another cell, with its own water or none, and a swimmer sunk a hair under that floor is in the room's.
    pub fn over_floor(surfaces: &Surfaces, feet: Vec3, feet_before: f64) -> Vec3 {
        if feet.y >= feet_before {
            return feet;
        }

        let crossed = Self::floor_under(surfaces, Vec3::new(feet.x, feet_before, feet.z));
        if crossed == Surfaces::NONE {
            return feet;
        }

        // Held as a Godot Vector3 holds it: the floor's height as a 32-bit float is the floor of
        // the room's cell as her data has it, and the double, a hair lower, lies in the cell
        // under the room (test_swimming, the ferry's crew quarters).
        Vec3::new(
            feet.x,
            SimMath::max(feet.y, surfaces.height_at(crossed, feet)),
            feet.z,
        )
        .held()
    }

    /// The floor a swimmer with its feet at a point has left the water over, the water over it
    /// shallow enough to stand in (stand_depth); Surfaces.None in water, over water or over the sea.
    pub fn dry_floor(
        surfaces: &Surfaces,
        rules: &Arc<BrawlRules>,
        pose: &Arc<ShipPose>,
        feet: Vec3,
        feet_before: f64,
    ) -> i32 {
        let at = Self::over_floor(surfaces, feet, feet_before);
        let under = Self::floor_under(
            surfaces,
            Vec3::new(at.x, SimMath::max(at.y, feet_before), at.z),
        );
        if under == Surfaces::NONE || Self::wet(surfaces, rules, pose, at) {
            return Surfaces::NONE;
        }

        let depth = pose.water_height(at) - surfaces.height_at(under, at);
        if depth < rules.stand_depth {
            under
        } else {
            Surfaces::NONE
        }
    }
}
