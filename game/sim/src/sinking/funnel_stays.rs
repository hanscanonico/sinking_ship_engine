//! Her funnels' stays (§5b.1, "Things that give way"; step 10 of the physics): a funnel stands
//! while she lists and trims within what its stays hold and the sea is under its foot, and
//! falls once she passes either limit or the sea reaches its foot as she goes down, for good,
//! toward her low side: along the world's down, as it stands in her deck's plane then (Toward).
//! It creaks once she stands creak_share of the way to a limit (Strained), est. Her list and
//! trim are read off her rotation as sines, a limit in degrees through the series sine (R21).
//! Only +, −, ×, ÷ and square roots on 64-bit floats run here (D4).
//!
//! Ported from the C# `Sinking/FunnelStays.cs`; bodies are `todo!()` until its work package
//! (docs/port-plan.md) fills them.

use crate::sinking::flood_state::FloodState;
use crate::sinking::sea_physics::SeaPhysics;
use crate::sinking::ship_fitting::ShipFitting;
use crate::sinking::ship_structure::ShipStructure;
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
        todo!()
    }

    /// Her funnels, in her fittings' order.
    pub fn fittings(&self) -> &[ShipFitting] {
        todo!()
    }

    /// Every funnel of a state standing, at the hit.
    pub fn start(&self, state: &mut FloodState) {
        todo!()
    }

    /// Lets go, in the next state, every funnel it has brought to a limit.
    pub fn follow(&self, next: &mut FloodState) {
        todo!()
    }

    /// Per funnel, how far a state stands from letting it go — the nearest of its list, its trim, as sines, and the sea under its foot, in metres — under 0 past it.
    pub fn gaps(&self, state: &FloodState) -> Vec<f64> {
        todo!()
    }

    /// Whether a funnel, standing, creaks at a state: she lists or trims creak_share of the way to its limit.
    pub fn strained(&self, state: &FloodState, funnel: i32) -> bool {
        todo!()
    }

    /// The way a funnel falls at a state: the world's down as it stands in her deck's plane, x then z, a unit — toward her bow when she is down by the head; toward her bow too where she stands so level it has none.
    pub fn toward(state: &FloodState) -> Vec2 {
        todo!()
    }
}
