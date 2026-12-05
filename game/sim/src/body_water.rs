//! The water a body off its feet is in (D6, D7), asked the one way by all that Movement floats,
//! sinks or drops into it. Her cells are boxes cut to her shell, and her walls stand inside
//! them: alongside her, under the turn of her side or past the wall of a hold narrower than she
//! is, a body's feet are in a cell's box with no floor of hers under them. That body is outside
//! her walls, in the sea, and the cell's water — or its want of any — is not its own. Nor is
//! the water of the cell under a floor it lies on (OverFloor).
//!
//! Ported from the C# `BodyWater.cs`.

use crate::brawl_rules::BrawlRules;
use crate::ship_pose::ShipPose;
use crate::sim_math::SimMath;
use crate::sinking::cell_map::CellMap;
use crate::surfaces::Surfaces;
use crate::vec3::Vec3;
use std::sync::Arc;

/// The water a body off its feet is in (D6, D7), asked the one way by all that Movement floats, sinks or drops into it. Her cells are boxes cut to her shell, and her walls stand inside them: alongside her, under the turn of her side or past the wall of a hold narrower than she is, a body's feet are in a cell's box with no floor of hers under them. That body is outside her walls, in the sea, and the cell's water — or its want of any — is not its own. Nor is the water of the cell under a floor it lies on (OverFloor).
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

    /// The ship-local height of the water feet, dry in their own cell, hang in from under its floor; NaN where there is none. Her cells are stacked boxes, each with its own water: over an open stairwell or a hatch, a deck's water stands on that deck's height with the dry air of the cell under it right below. A body off its feet in that water whose feet sink through the opening — onto the head of the stair, a hair under the deck — has not left it: within a step (step_height) under the floor of a cell whose water is deep enough there to swim in (stand_depth, as any swimmer), it is in that water still — and from there it swims back onto the deck, up the stair or beside the opening, as onto any edge a step up (Movement.SwimStep). Whatever of hers stands in that step over its feet is its bottom, not a lid on the water: a stair it swims up rises over its feet each tick before the water lifts them onto the tread (Movement.ComeToRest), and read as out of the water under that tread it was in the air there, thrown back down the stair and in the water again, several times a second. Read as out of the water on the stair's head, it stood up on the top tread, dry, a step from water it swam in again — and whatever pushed it back that step, a railing or a crate, had it in and out several times a second (#777). A body on its feet is asked none of this (Movement.InTheSea): it swims from the deck down, and stands a step under it.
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

    /// The floor a swimmer with its feet at a point, come from feetBefore's height, has left the water over: the one under it, when its feet are out of the water and what stands over that floor is shallow enough to find its feet in (stand_depth, short of the wade_depth that swims it again, #777) — a compartment the water has not reached, a room it has run out of. Surfaces.None while it is in water, or over water it falls back into, or over the sea.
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
