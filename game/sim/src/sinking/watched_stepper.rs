//! SinkStepper with every step handed to its watch (FloodWatch); it bakes the same, step for step.

use crate::shared::Shared;
use crate::sinking::flood_state::FloodState;
use crate::sinking::flood_watch::FloodWatch;
use crate::sinking::hit_damage::HitDamage;
use crate::sinking::sea_physics::SeaPhysics;
use crate::sinking::ship_structure::ShipStructure;
use crate::sinking::sink_stepper::SinkStepper;
use std::sync::Arc;

/// Not a type of its own: a SinkStepper with a watch tells it what C#'s overrides did.
pub struct WatchedStepper;

impl WatchedStepper {
    #[expect(
        clippy::new_ret_no_self,
        reason = "C#'s subclass constructor: the stepper it makes"
    )]
    pub fn new(
        structure: Arc<ShipStructure>,
        damage: Arc<HitDamage>,
        sea: Arc<SeaPhysics>,
    ) -> SinkStepper {
        let mut stepper = SinkStepper::new(structure, damage, sea);
        stepper.set_watch(Shared::new(FloodWatch::new()));
        stepper
    }

    pub fn advance(stepper: &mut SinkStepper, state: &FloodState) -> FloodState {
        stepper.advance(state)
    }

    pub fn step(stepper: &mut SinkStepper, state: &FloodState, seconds: f64) -> FloodState {
        stepper.step(state, seconds)
    }

    pub fn release(
        stepper: &mut SinkStepper,
        group: &[i32],
        state: &FloodState,
        heads: &mut [f64],
        sea: f64,
        seconds: f64,
    ) {
        stepper.release(group, state, heads, sea, seconds);
    }

    /// Leaves its heads in `heads` (C# returns them).
    pub fn sweep(
        stepper: &mut SinkStepper,
        state: &FloodState,
        next: &mut FloodState,
        heads: &mut [f64],
        sea: f64,
        seconds: f64,
    ) {
        stepper.sweep(state, next, heads, sea, seconds);
    }
}
