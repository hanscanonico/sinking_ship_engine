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
use std::sync::Arc;

/// SinkStepper with every step it takes handed to its watch (FloodWatch, #619): the step as it begins its sweep — turned to where it starts, its air begun, its wells' water given — the water as each stage leaves it, and the state it comes to. It reads, never writes: a bake of it is the bake of a SinkStepper, step for step. The pieces she breaks into are watched by the same watch (HullBreak.Split).
#[derive(Clone, Debug)]
pub struct WatchedStepper {
    pub watch: Shared<FloodWatch>,
    /// The held cells of the step under way, as its sweep found them.
    held_cells: Vec<i32>,
}

impl WatchedStepper {
    pub fn new(
        structure: Arc<ShipStructure>,
        damage: Arc<HitDamage>,
        sea: Arc<SeaPhysics>,
    ) -> Self {
        todo!()
    }

    pub fn advance(&self, state: &FloodState) -> FloodState {
        todo!()
    }

    pub fn step(&self, state: &FloodState, seconds: f64) -> FloodState {
        todo!()
    }

    /// The group let go, told to the watch (FloodWatch.Released).
    pub fn release(
        &self,
        group: &[i32],
        state: &FloodState,
        heads: &[f64],
        sea: f64,
        seconds: f64,
    ) {
        todo!()
    }

    /// The sweep watched: begun where the step starts — its water before its wells took the sea's and after — and the water it leaves, before her pumps lift theirs out.
    pub fn sweep(
        &mut self,
        state: &FloodState,
        next: &FloodState,
        heads: &[f64],
        sea: f64,
        seconds: f64,
    ) -> Vec<f64> {
        todo!()
    }
}
