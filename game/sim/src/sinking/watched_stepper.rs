//! SinkStepper with every step it takes handed to its watch (FloodWatch, #619): the step as it
//! begins its sweep — turned to where it starts, its air begun, its wells' water given — the
//! water as each stage leaves it, and the state it comes to. It reads, never writes: a bake of
//! it is the bake of a SinkStepper, step for step. The pieces she breaks into are watched by
//! the same watch (HullBreak.Split).
//!
//! Ported from the C# `Sinking/WatchedStepper.cs`.

use crate::shared::Shared;
use crate::sinking::flood_state::FloodState;
use crate::sinking::flood_watch::FloodWatch;
use crate::sinking::hit_damage::HitDamage;
use crate::sinking::sea_physics::SeaPhysics;
use crate::sinking::ship_structure::ShipStructure;
use crate::sinking::sink_stepper::SinkStepper;
use std::sync::Arc;

/// SinkStepper with every step it takes handed to its watch (FloodWatch, #619). Not a type
/// of its own here: a SinkStepper made by `WatchedStepper::new` has a watch, which its
/// Advance, Step, Release and Sweep tell as C#'s overrides do.
pub struct WatchedStepper;

impl WatchedStepper {
    /// A stepper over a structure's damage at sea, watched by a watch of its own.
    #[allow(clippy::new_ret_no_self)] // C#'s subclass constructor: the stepper it makes
    pub fn new(
        structure: Arc<ShipStructure>,
        damage: Arc<HitDamage>,
        sea: Arc<SeaPhysics>,
    ) -> SinkStepper {
        let mut stepper = SinkStepper::new(structure, damage, sea);
        stepper.set_watch(Shared::new(FloodWatch::new()));
        stepper
    }

    /// The override of SinkStepper::advance: Advancing set over the step. The base does it
    /// where the stepper has a watch.
    pub fn advance(stepper: &mut SinkStepper, state: &FloodState) -> FloodState {
        stepper.advance(state)
    }

    /// The override of SinkStepper::step: Released begun, and the step handed to the watch (FloodWatch.Stepped). The base does it where the stepper has a watch.
    pub fn step(stepper: &mut SinkStepper, state: &FloodState, seconds: f64) -> FloodState {
        stepper.step(state, seconds)
    }

    /// The override of SinkStepper::release: the group let go, told to the watch. The base does it where the stepper has a watch.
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

    /// The override of SinkStepper::sweep: the held cells noted, the watch begun (FloodWatch.Begun) and the water marked before and after. The base does it where the stepper has a watch; it leaves its heads in `heads` (C# returns them).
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
