//! SinkStepper with every step it takes handed to its watch (FloodWatch, #619): the step as it
//! begins its sweep — turned to where it starts, its air begun, its wells' water given — the
//! water as each stage leaves it, and the state it comes to. It reads, never writes: a bake of
//! it is the bake of a SinkStepper, step for step. The pieces she breaks into are watched by
//! the same watch (HullBreak.Split).
//!
//! Ported from the C# `Sinking/WatchedStepper.cs`; bodies are `todo!()` until its work package
//! (docs/port-plan.md) fills them.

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
        todo!()
    }

    /// What the override adds to SinkStepper::advance, done there where the stepper has a watch: Advancing set over the step.
    pub fn advance(stepper: &mut SinkStepper, state: &FloodState) -> FloodState {
        todo!()
    }

    /// What the override adds to SinkStepper::step: Released begun, and the step handed to the watch (FloodWatch.Stepped).
    pub fn step(stepper: &mut SinkStepper, state: &FloodState, seconds: f64) -> FloodState {
        todo!()
    }

    /// What the override adds to SinkStepper::release: the group let go, told to the watch.
    pub fn release(
        stepper: &mut SinkStepper,
        group: &[i32],
        state: &mut FloodState,
        heads: &mut [f64],
        sea: f64,
        seconds: f64,
    ) {
        todo!()
    }

    /// What the override adds to SinkStepper::sweep: the held cells noted, the watch begun (FloodWatch.Begun) and the water marked before and after.
    pub fn sweep(
        stepper: &mut SinkStepper,
        state: &FloodState,
        next: &mut FloodState,
        heads: &mut [f64],
        sea: f64,
        seconds: f64,
    ) -> Vec<f64> {
        todo!()
    }
}
