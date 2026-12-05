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
//! Ported from the C# `Sinking/HullGirder.cs`.

#![allow(clippy::needless_range_loop)]

use crate::shared::Shared;
use crate::sim_math::SimMath;
use crate::sinking::flood_state::FloodState;
use crate::sinking::sea_physics::SeaPhysics;
use crate::sinking::ship_motion::ShipMotion;
use crate::sinking::ship_structure::ShipStructure;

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
    pub fn new(structure: &ShipStructure, sea: &SeaPhysics, motion: Shared<ShipMotion>) -> Self {
        let weight = sea.sea_density * sea.gravity;
        let strength = structure
            .strength
            .as_ref()
            .expect("HullGirder: a structure with no strength");
        let hog = strength.hog / weight;
        let sag = strength.sag / weight;
        let count = structure.sections.len();
        let mut bounds = vec![0.0; count + 1];
        bounds[0] = structure.sections[0].x - (structure.sections[0].length * 0.5);
        for section in 0..count {
            bounds[section + 1] =
                structure.sections[section].x + (structure.sections[section].length * 0.5);
        }

        let mut own = vec![0.0; count];
        let lift = vec![0.0; count];
        let loads = vec![0.0; count];
        let shear = vec![0.0; count + 1];
        let moments = vec![0.0; count + 1];
        for item in &structure.mass {
            let shares = spread(&bounds, item.along.x, item.along.y);
            for station in 0..shares.len() {
                own[station] += item.mass / sea.sea_density * shares[station];
            }
        }

        let cells = structure.cells.len();
        let mut first = vec![0; cells];
        let mut counts = vec![0; cells];
        let mut starts = vec![0; cells];
        let mut all_shares: Vec<f64> = Vec::new();
        for cell in 0..cells {
            let shares = spread(
                &bounds,
                structure.cells[cell].low.x,
                structure.cells[cell].high.x,
            );
            let mut from = 0;
            while from < count - 1 && shares[from] == 0.0 {
                from += 1;
            }

            let mut last = count - 1;
            while last > from && shares[last] == 0.0 {
                last -= 1;
            }

            first[cell] = from as i32;
            counts[cell] = (last - from + 1) as i32;
            starts[cell] = all_shares.len() as i32;
            for station in from..last + 1 {
                all_shares.push(shares[station]);
            }
        }

        HullGirder {
            motion,
            bounds,
            own,
            first,
            counts,
            starts,
            shares: all_shares,
            hog,
            sag,
            lift,
            moments,
            loads,
            shear,
        }
    }

    /// Measures a state's bending into it: the share of her strength at her worst station, and where along her it is (FloodState.Bending, BendingX).
    pub fn measure(&mut self, state: &mut FloodState) {
        self.motion
            .borrow_mut()
            .lift_kept(&state.rotation, state.sea, Some(&mut self.lift));
        let loads = &mut self.loads;
        loads.copy_from_slice(&self.own);
        for cell in 0..state.water.len() {
            let water = state.water[cell];
            if water <= 0.0 {
                continue;
            }

            let from = self.starts[cell] as usize;
            let first = self.first[cell] as usize;
            for at in 0..self.counts[cell] as usize {
                loads[first + at] += water * self.shares[from + at];
            }
        }

        // Weight and lift bear on her across her keel as far as her up stands up the world's.
        let across = state.rotation[4];
        for station in 0..loads.len() {
            loads[station] = (loads[station] - self.lift[station]) * across;
        }

        moments_into(&self.bounds, loads, &mut self.shear, &mut self.moments);
        let bending = &self.moments;
        let mut worst = 0.0;
        let mut where_ = 0.0;
        for at in 0..bending.len() {
            let share = if bending[at] >= 0.0 {
                bending[at] / self.hog
            } else {
                bending[at] / self.sag
            };
            if SimMath::abs(share) > SimMath::abs(worst) {
                worst = share;
                where_ = self.bounds[at];
            }
        }

        state.bending = worst;
        state.bending_x = where_;
    }

    /// The bending at x along her at the state last measured, as a share of kept of her strength there — positive hogging (SH33, HullBreak): the moment read straight between the ends of the station it falls in.
    pub fn share_at(&self, x: f64, kept: f64) -> f64 {
        let mut station = 0;
        let last = self.bounds.len() - 2;
        while station < last && self.bounds[station + 1] < x {
            station += 1;
        }

        let low = self.bounds[station];
        let span = self.bounds[station + 1] - low;
        let weight = SimMath::clamp((x - low) / span, 0.0, 1.0);
        let moment =
            self.moments[station] + ((self.moments[station + 1] - self.moments[station]) * weight);
        if moment >= 0.0 {
            moment / (self.hog * kept)
        } else {
            moment / (self.sag * kept)
        }
    }

    /// The bending moment at each of bounds — the ends of stations aft to fore — under loads, per station what bears down on it past its lift, spread evenly along it: the shear from her stern added up along her, and the moment from the shear, positive hogging. A girder that is not at rest — a load not met by its lift, or met off its middle — leaves shear and moment at her far end; those are taken off along her, the shear as an even load, the moment growing evenly from her stern, so her ends carry none.
    pub fn moments(bounds: &[f64], loads: &[f64]) -> Vec<f64> {
        let mut shear = vec![0.0; loads.len() + 1];
        let mut moment = vec![0.0; loads.len() + 1];
        moments_into(bounds, loads, &mut shear, &mut moment);
        moment
    }
}

/// Moments() worked in shear and into moment, one more place each than there are loads, whatever they held before.
fn moments_into(bounds: &[f64], loads: &[f64], shear: &mut [f64], moment: &mut [f64]) {
    let count = loads.len();
    shear[0] = 0.0;
    moment[0] = 0.0;
    for station in 0..count {
        let length = bounds[station + 1] - bounds[station];
        let before = shear[station];
        shear[station + 1] = before + loads[station];
        moment[station + 1] = moment[station] + (before * length) + (loads[station] * length * 0.5);
    }

    let start = bounds[0];
    let span = bounds[count] - start;
    let left_shear = shear[count];
    let left_moment = moment[count] - (left_shear * span * 0.5);
    for at in 0..count + 1 {
        let along = bounds[at] - start;
        moment[at] -= (left_shear * along * along / (2.0 * span)) + (left_moment * along / span);
    }
}

/// The share of a load spread evenly from from to to along her (her stations' ends bounds) that each station carries; all of it on the station nearest, where it spreads along none.
fn spread(bounds: &[f64], from: f64, to: f64) -> Vec<f64> {
    let count = bounds.len() - 1;
    let mut shares = vec![0.0; count];
    let low = SimMath::clamp(from, bounds[0], bounds[count]);
    let high = SimMath::clamp(to, bounds[0], bounds[count]);
    if high - low <= 0.0 {
        let mut station = 0;
        while station < count - 1 && bounds[station + 1] <= low {
            station += 1;
        }

        shares[station] = 1.0;
        return shares;
    }

    for station in 0..count {
        let overlap = SimMath::min(high, bounds[station + 1]) - SimMath::max(low, bounds[station]);
        if overlap > 0.0 {
            shares[station] = overlap / (high - low);
        }
    }

    shares
}
