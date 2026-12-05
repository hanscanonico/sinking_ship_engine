//! Her lights and pumps (§5b.1, "Things that give way"; step 10 of the physics): her generator
//! runs while the water over its foot is under the depth that drowns it — for good once it is
//! not — and she lists and trims within what machinery tolerates; past either limit it stops,
//! and runs again only once she is back recovers_deg within both (the hysteresis). While it
//! does not run her emergency power lights the cells it names for its minutes, then nothing
//! does. A cell's lights burn while what powers them runs and its water has not reached its
//! lamps, lamp_drop under its ceiling's middle — once it has, they are out for good. Her pumps
//! lift water out of their cells to the sea while the generator runs. Without a generator she
//! is lit throughout. Heights along the world's up from her origin, as the stepper's heads;
//! list and trim as sines read off her rotation (R21). Only +, −, ×, ÷ and square roots on
//! 64-bit floats run here (D4).
//!
//! Ported from the C# `Sinking/ShipPower.cs`; bodies are `todo!()` until its work package
//! (docs/port-plan.md) fills them.

use crate::sinking::flood_state::FloodState;
use crate::sinking::sea_physics::SeaPhysics;
use crate::sinking::ship_fitting::ShipFitting;
use crate::sinking::ship_structure::ShipStructure;
use std::sync::Arc;

/// What lights her: nothing, her emergency power, or her generator.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Default)]
pub enum Power {
    #[default]
    Dark = 0,
    Emergency = 1,
    Main = 2,
}

impl Power {
    /// How many values it has (C#'s `...Count` beside an enum).
    pub const COUNT: i32 = 3;

    /// The value of a number, as C#'s cast from `int` (a loader's `ReadEnum`, a snapshot's field).
    pub fn from_i32(value: i32) -> Option<Power> {
        match value {
            0 => Some(Power::Dark),
            1 => Some(Power::Emergency),
            2 => Some(Power::Main),
            _ => None,
        }
    }
}

/// Her lights and pumps (§5b.1, "Things that give way"; step 10 of the physics): her generator runs while the water over its foot is under the depth that drowns it — for good once it is not — and she lists and trims within what machinery tolerates; past either limit it stops, and runs again only once she is back recovers_deg within both (the hysteresis). While it does not run her emergency power lights the cells it names for its minutes, then nothing does. A cell's lights burn while what powers them runs and its water has not reached its lamps, lamp_drop under its ceiling's middle — once it has, they are out for good. Her pumps lift water out of their cells to the sea while the generator runs. Without a generator she is lit throughout. Heights along the world's up from her origin, as the stepper's heads; list and trim as sines read off her rotation (R21). Only +, −, ×, ÷ and square roots on 64-bit floats run here (D4).
#[derive(Clone, Debug)]
pub struct ShipPower {
    on: bool,
    generator: Option<ShipFitting>,
    /// The generator's cell; the sines of its list and trim limits, and of each less its margin; the seconds its emergency power lasts.
    cell: i32,
    list: f64,
    trim: f64,
    back_list: f64,
    back_trim: f64,
    emergency: f64,
    /// Whether boilers raise her generator's steam; and per one aboard, its cell and its floor's middle, x, y, z.
    steamed: bool,
    boilers: Vec<i32>,
    floors: Vec<f64>,
    /// Per cell: its lamps' place, x, y, z — NaN for a cell without any — and 1 where her emergency power lights it.
    lamps: Vec<f64>,
    emergency_cells: Vec<u8>,
    /// Per pump: its cell and the water it lifts a second.
    pumps: Vec<f64>,
}

impl ShipPower {
    /// How many gaps Gaps gives.
    pub const GAP_COUNT: i32 = 5;

    /// The power of a structure under the sea's constants: on only with the failures stage.
    pub fn new(structure: Arc<ShipStructure>, sea: Arc<SeaPhysics>) -> Self {
        todo!()
    }

    /// Her generator, or null.
    pub fn generator(&self) -> Option<&ShipFitting> {
        todo!()
    }

    /// A state at the hit: her generator running, her emergency power full, every cell's lamps dry and lit.
    pub fn start(&self, state: &mut FloodState) {
        todo!()
    }

    /// Follows a state stepped seconds to the next: the generator drowned once the water over its foot reaches its depth; stopped past a limit and running again back within its margins; the emergency power's minutes spent while the generator does not run — under none once they are; each cell's lamps out once its water reaches them.
    pub fn follow(&self, state: &FloodState, next: &mut FloodState, seconds: f64) {
        todo!()
    }

    /// How far a state stands from each threshold of her power — the water drowning her generator, in metres; her list and her trim stopping it and her coming back within its margins, as sines; her emergency power running out, in seconds — under 0 past it, infinity for none to come. These gate her pumps, so the bake lands a step on each; her lamps do not (LampGaps).
    pub fn gaps(&self, state: &FloodState) -> Vec<f64> {
        todo!()
    }

    /// Per cell of a state, how far its water stands under its lamps, in metres: under 0 past them, infinity for a cell without any. Lamps only light her and never move the physics, so no step lands on them (#112): the bake reads these only to place a cell's short inside the step that reached it.
    pub fn lamp_gaps(&self, state: &FloodState) -> Vec<f64> {
        todo!()
    }

    /// Her pumps' cells and rates, cell then rate, while her generator runs at a state; none while it does not.
    pub fn pumping(&self, state: &FloodState) -> Vec<f64> {
        todo!()
    }
}
