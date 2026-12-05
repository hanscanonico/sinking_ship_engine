//! Her hull as a girder (§5b.1, "Bending and breaking"; step 9 of the physics): along her,
//! weight and lift do not match station by station — a flooded bow is heavy at one end while
//! lift holds up the stern. Her stations are her sections; on each bear her own weight, as her
//! mass items spread it along the stretch each bears on, the water in every cell, spread along
//! the cell, and the lift of the section's part under the sea (ShipMotion.LiftUnder), each
//! turned to bear across her keel as her attitude has it. Adding up the mismatch from her stern
//! gives the shear; adding up the shear gives the bending moment, positive hogging — her middle
//! up, her ends down — and what she does not bring to rest by her ends, moving as she is, is
//! taken off along her evenly (Moments). Each station's moment over her strength
//! (GirderStrength) is all that decides a break: the worst share is reported, and from SH33 one
//! at a weak spot of hers at 1 of what the spot keeps starts a hinge there (HullBreak,
//! ShareAt). Only +, −, ×, ÷ on 64-bit floats run here (D4, R21). Loads as volumes of sea,
//! moments as volumes of sea times metres; ship-local metres. The Godot game's NativeGirder and
//! native_off are not here: this is the path they stood in for.
//!
//! Ported from the C# `Sinking/HullGirder.cs`; bodies are `todo!()` until its work package
//! (docs/port-plan.md) fills them.

use crate::shared::Shared;
use crate::sinking::flood_state::FloodState;
use crate::sinking::sea_physics::SeaPhysics;
use crate::sinking::ship_motion::ShipMotion;
use crate::sinking::ship_structure::ShipStructure;
use std::sync::Arc;

/// Her hull as a girder (§5b.1, "Bending and breaking"; step 9 of the physics): along her, weight and lift do not match station by station — a flooded bow is heavy at one end while lift holds up the stern. Her stations are her sections; on each bear her own weight, as her mass items spread it along the stretch each bears on, the water in every cell, spread along the cell, and the lift of the section's part under the sea (ShipMotion.LiftUnder), each turned to bear across her keel as her attitude has it. Adding up the mismatch from her stern gives the shear; adding up the shear gives the bending moment, positive hogging — her middle up, her ends down — and what she does not bring to rest by her ends, moving as she is, is taken off along her evenly (Moments). Each station's moment over her strength (GirderStrength) is all that decides a break: the worst share is reported, and from SH33 one at a weak spot of hers at 1 of what the spot keeps starts a hinge there (HullBreak, ShareAt). Only +, −, ×, ÷ on 64-bit floats run here (D4, R21). Loads as volumes of sea, moments as volumes of sea times metres; ship-local metres. The Godot game's NativeGirder and native_off are not here: this is the path they stood in for.
#[derive(Clone, Debug)]
pub struct HullGirder {
    motion: Shared<ShipMotion>,
    /// Her stations' ends, aft to fore — one more than there are stations — and per station her own weight on it, as a volume of sea.
    bounds: Vec<f64>,
    own: Vec<f64>,
    /// Per cell, the share of its water on each station, its stations from the first it reaches: _first[cell], then _counts[cell] shares from _starts[cell] in _shares.
    first: Vec<i32>,
    counts: Vec<i32>,
    starts: Vec<i32>,
    shares: Vec<f64>,
    /// Her strength hogging and sagging, as volumes of sea times metres.
    hog: f64,
    sag: f64,
    /// Each section's lift, filled by ShipMotion each time she is measured; and the moment at each station's ends then. What a measure works in — each station's load, the shear at each end — is kept from one to the next, as these are: the bake measures every state.
    lift: Vec<f64>,
    moments: Vec<f64>,
    loads: Vec<f64>,
    shear: Vec<f64>,
}

impl HullGirder {
    /// A structure's hull under the sea's constants, moving as motion moves her.
    pub fn new(
        structure: Arc<ShipStructure>,
        sea: Arc<SeaPhysics>,
        motion: Shared<ShipMotion>,
    ) -> Self {
        todo!()
    }

    /// Measures a state's bending into it: the share of her strength at her worst station, and where along her it is (FloodState.Bending, BendingX).
    pub fn measure(&self, state: &mut FloodState) {
        todo!()
    }

    /// The bending at x along her at the state last measured, as a share of kept of her strength there — positive hogging (SH33, HullBreak): the moment read straight between the ends of the station it falls in.
    pub fn share_at(&self, x: f64, kept: f64) -> f64 {
        todo!()
    }

    /// The bending moment at each of bounds — the ends of stations aft to fore — under loads, per station what bears down on it past its lift, spread evenly along it: the shear from her stern added up along her, and the moment from the shear, positive hogging. A girder that is not at rest — a load not met by its lift, or met off its middle — leaves shear and moment at her far end; those are taken off along her, the shear as an even load, the moment growing evenly from her stern, so her ends carry none.
    pub fn moments(bounds: &[f64], loads: &[f64]) -> Vec<f64> {
        todo!()
    }
}
