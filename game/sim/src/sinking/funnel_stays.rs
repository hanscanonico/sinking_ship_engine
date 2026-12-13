//! Her funnels' stays: each holds to its list and trim limits, then falls toward her low side.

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

/// Only +, −, ×, ÷ and √ on f64 run here: the same bits on every platform.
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

    /// In her fittings' order.
    pub fn fittings(&self) -> &[ShipFitting] {
        &self.funnels
    }

    pub fn start(&self, state: &mut FloodState) {
        state.fallen = vec![0; self.funnels.len()];
    }

    pub fn follow(&self, next: &mut FloodState) {
        for funnel in 0..self.funnels.len() {
            if next.fallen[funnel] == 0 && self.gap(next, funnel) <= SinkFailures::REACHED {
                next.fallen[funnel] = 1;
            }
        }
    }

    /// Nearest of list and trim (sines) and sea under its foot (metres); under 0 past it.
    pub fn gaps(&self, state: &FloodState) -> Vec<f64> {
        let mut found = vec![0.0; self.funnels.len()];
        for (funnel, gap) in found.iter_mut().enumerate() {
            *gap = self.gap(state, funnel);
        }

        found
    }

    /// She lists or trims creak_share of the way to its limit.
    pub fn strained(&self, state: &FloodState, funnel: i32) -> bool {
        let funnel = funnel as usize;
        let rotation = &state.rotation;
        let listed = SimMath::abs(rotation[7]) >= self.creak_list[funnel];
        listed || SimMath::abs(rotation[3]) >= self.creak_trim[funnel] || rotation[4] <= 0.0
    }

    /// World down in her deck's plane, x then z, a unit; toward her bow when level.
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

        // Past her beam ends or on end, past them all.
        let tilted = SimMath::min(
            self.list[funnel] - SimMath::abs(rotation[7]),
            self.trim[funnel] - SimMath::abs(rotation[3]),
        );
        SimMath::min(SimMath::min(tilted, rotation[4]), foot - state.sea)
    }
}
