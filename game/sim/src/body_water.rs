//! In a cell's box with no floor of hers under its feet, a body is outside her walls, in the sea.

use crate::brawl_rules::BrawlRules;
use crate::ship_pose::ShipPose;
use crate::sim_math::SimMath;
use crate::sinking::cell_map::CellMap;
use crate::surfaces::Surfaces;
use crate::vec3::Vec3;
use std::sync::Arc;

pub struct BodyWater;

impl BodyWater {
    /// Metres (est.): feet on a floor, kept as a Godot vector, may round a hair under it.
    pub const ON_FLOOR: f64 = 0.001;

    pub fn outside(surfaces: &Surfaces, pose: &Arc<ShipPose>, feet: Vec3) -> bool {
        pose.cell_at(feet) != CellMap::NONE && Self::floor_under(surfaces, feet) == Surfaces::NONE
    }

    /// Or the one they lie on (Surfaces.Landing from ON_FLOOR over them).
    pub fn floor_under(surfaces: &Surfaces, feet: Vec3) -> i32 {
        surfaces.landing(
            Vec3::new(feet.x, feet.y + Self::ON_FLOOR, feet.z),
            Surfaces::NONE,
        )
    }

    /// Ship-local: the sea's outside her walls; `hung_in` where their own cell has none for them.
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

    /// Without it a swimmer at a stair head flickers in and out of the water. NaN for none.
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

    /// A swimmer sunk a hair under a flooded room's floor is in the room's water, not the cell's.
    pub fn over_floor(surfaces: &Surfaces, feet: Vec3, feet_before: f64) -> Vec3 {
        if feet.y >= feet_before {
            return feet;
        }

        let crossed = Self::floor_under(surfaces, Vec3::new(feet.x, feet_before, feet.z));
        if crossed == Surfaces::NONE {
            return feet;
        }

        // As a Godot Vector3: the double, a hair lower, lies in the cell under (test_swimming).
        Vec3::new(
            feet.x,
            SimMath::max(feet.y, surfaces.height_at(crossed, feet)),
            feet.z,
        )
        .held()
    }

    /// The floor a swimmer has left the water over, shallow enough to stand in (stand_depth).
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
