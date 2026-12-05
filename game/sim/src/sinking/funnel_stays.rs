//! Her funnels' stays (§5b.1, "Things that give way"; step 10 of the physics): a funnel stands
//! while she lists and trims within what its stays hold and the sea is under its foot, and
//! falls once she passes either limit or the sea reaches its foot as she goes down, for good,
//! toward her low side: along the world's down, as it stands in her deck's plane then (Toward).
//! It creaks once she stands creak_share of the way to a limit (Strained), est. Her list and
//! trim are read off her rotation as sines, a limit in degrees through the series sine (R21).
//! Only +, −, ×, ÷ and square roots on 64-bit floats run here (D4).
//!
//! Ported from the C# `Sinking/FunnelStays.cs`.

use crate::sim_math::SimMath;
use crate::sinking::attitude::Attitude;
use crate::sinking::flood_state::FloodState;
use crate::sinking::sea_physics::SeaPhysics;
use crate::sinking::ship_fitting::FittingKind;
use crate::sinking::ship_fitting::ShipFitting;
use crate::sinking::ship_structure::ShipStructure;
use crate::sinking::sink_failures::SinkFailures;
use crate::vec2::Vec2;
use std::sync::Arc;

/// Her funnels' stays (§5b.1, "Things that give way"; step 10 of the physics): a funnel stands while she lists and trims within what its stays hold and the sea is under its foot, and falls once she passes either limit or the sea reaches its foot as she goes down, for good, toward her low side: along the world's down, as it stands in her deck's plane then (Toward). It creaks once she stands creak_share of the way to a limit (Strained), est. Her list and trim are read off her rotation as sines, a limit in degrees through the series sine (R21). Only +, −, ×, ÷ and square roots on 64-bit floats run here (D4).
#[derive(Clone, Debug)]
pub struct FunnelStays {
    funnels: Vec<ShipFitting>,
    /// Per funnel: the sines of its list and trim limits, and of creak_share of each.
    list: Vec<f64>,
    trim: Vec<f64>,
    creak_list: Vec<f64>,
    creak_trim: Vec<f64>,
}

impl FunnelStays {
    /// The funnels of a structure, creaking as the sea's constants say.
    pub fn new(structure: Arc<ShipStructure>, sea: Arc<SeaPhysics>) -> Self {
        let mut made = FunnelStays {
            funnels: Vec::new(),
            list: Vec::new(),
            trim: Vec::new(),
            creak_list: Vec::new(),
            creak_trim: Vec::new(),
        };
        for fitting in &structure.fittings {
            if fitting.kind != FittingKind::Funnel || !sea.failures {
                continue;
            }

            made.funnels.push(fitting.clone());
            made.list
                .push(Attitude::sine_of_degrees(fitting.list_limit_deg));
            made.trim
                .push(Attitude::sine_of_degrees(fitting.trim_limit_deg));
            made.creak_list.push(Attitude::sine_of_degrees(
                fitting.list_limit_deg * sea.creak_share,
            ));
            made.creak_trim.push(Attitude::sine_of_degrees(
                fitting.trim_limit_deg * sea.creak_share,
            ));
        }

        made
    }

    /// Her funnels, in her fittings' order.
    pub fn fittings(&self) -> &[ShipFitting] {
        &self.funnels
    }

    /// Every funnel of a state standing, at the hit.
    pub fn start(&self, state: &mut FloodState) {
        state.fallen = vec![0; self.funnels.len()];
    }

    /// Lets go, in the next state, every funnel it has brought to a limit.
    pub fn follow(&self, next: &mut FloodState) {
        for funnel in 0..self.funnels.len() {
            if next.fallen[funnel] == 0 && self.gap(next, funnel) <= SinkFailures::REACHED {
                next.fallen[funnel] = 1;
            }
        }
    }

    /// Per funnel, how far a state stands from letting it go — the nearest of its list, its trim, as sines, and the sea under its foot, in metres — under 0 past it.
    pub fn gaps(&self, state: &FloodState) -> Vec<f64> {
        let mut found = vec![0.0; self.funnels.len()];
        for (funnel, gap) in found.iter_mut().enumerate() {
            *gap = self.gap(state, funnel);
        }

        found
    }

    /// Whether a funnel, standing, creaks at a state: she lists or trims creak_share of the way to its limit.
    pub fn strained(&self, state: &FloodState, funnel: i32) -> bool {
        let funnel = funnel as usize;
        let rotation = &state.rotation;
        let listed = SimMath::abs(rotation[7]) >= self.creak_list[funnel];
        listed || SimMath::abs(rotation[3]) >= self.creak_trim[funnel] || rotation[4] <= 0.0
    }

    /// The way a funnel falls at a state: the world's down as it stands in her deck's plane, x then z, a unit — toward her bow when she is down by the head; toward her bow too where she stands so level it has none.
    pub fn toward(state: &FloodState) -> Vec2 {
        let x = -state.rotation[3];
        let z = -state.rotation[5];
        let length = SimMath::sqrt((x * x) + (z * z));
        if length <= 0.0 {
            return Vec2::new(1.0, 0.0);
        }

        Vec2::new(x / length, z / length)
    }

    fn gap(&self, state: &FloodState, funnel: usize) -> f64 {
        let rotation = &state.rotation;
        let foundation = self.funnels[funnel].base;
        let foot = (rotation[3] * foundation.x)
            + (rotation[4] * foundation.y)
            + (rotation[5] * foundation.z);

        // Her list and trim as sines: past her beam ends or on end, past them all.
        let tilted = SimMath::min(
            self.list[funnel] - SimMath::abs(rotation[7]),
            self.trim[funnel] - SimMath::abs(rotation[3]),
        );
        SimMath::min(SimMath::min(tilted, rotation[4]), foot - state.sea)
    }
}
