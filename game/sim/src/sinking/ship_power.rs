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
//! Ported from the C# `Sinking/ShipPower.cs`.

use crate::sim_math::SimMath;
use crate::sinking::attitude::Attitude;
use crate::sinking::flood_state::FloodState;
use crate::sinking::sea_physics::SeaPhysics;
use crate::sinking::ship_fitting::FittingKind;
use crate::sinking::ship_fitting::ShipFitting;
use crate::sinking::ship_structure::ShipStructure;
use crate::sinking::sink_failures::SinkFailures;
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
        let on = sea.failures;
        let mut made = ShipPower {
            on,
            generator: None,
            cell: -1,
            list: 0.0,
            trim: 0.0,
            back_list: 0.0,
            back_trim: 0.0,
            emergency: 0.0,
            steamed: false,
            boilers: Vec::new(),
            floors: Vec::new(),
            lamps: vec![0.0; structure.cells.len() * 3],
            emergency_cells: vec![0; structure.cells.len()],
            pumps: Vec::new(),
        };
        for (index, cell) in structure.cells.iter().enumerate() {
            let middle = (cell.low + cell.high) * 0.5;
            let lit = !cell.rooms.is_empty();
            made.lamps[index * 3] = if lit { middle.x } else { CS_NAN };
            made.lamps[(index * 3) + 1] = if lit {
                cell.high.y - sea.lamp_drop
            } else {
                CS_NAN
            };
            made.lamps[(index * 3) + 2] = if lit { middle.z } else { CS_NAN };
        }

        if on {
            for fitting in &structure.fittings {
                if fitting.kind == FittingKind::Pump {
                    made.pumps
                        .push(f64::from(structure.cell_named(&fitting.cell)));
                    made.pumps.push(fitting.rate);
                }

                if fitting.kind != FittingKind::Generator || made.generator.is_some() {
                    continue;
                }

                made.generator = Some(fitting.clone());
                made.cell = structure.cell_named(&fitting.cell);
                made.list = Attitude::sine_of_degrees(fitting.list_limit_deg);
                made.trim = Attitude::sine_of_degrees(fitting.trim_limit_deg);
                made.back_list =
                    Attitude::sine_of_degrees(fitting.list_limit_deg - fitting.recovers_deg);
                made.back_trim =
                    Attitude::sine_of_degrees(fitting.trim_limit_deg - fitting.recovers_deg);
                made.emergency = fitting.emergency_minutes * 60.0;
                for named in &fitting.emergency_cells {
                    made.emergency_cells[structure.cell_named(named) as usize] = 1;
                }

                made.steamed = !fitting.boiler_cells.is_empty();
                for named in &fitting.boiler_cells {
                    let boiler = structure.cell_named(named);
                    if boiler < 0 {
                        continue;
                    }

                    let cell = &structure.cells[boiler as usize];
                    made.boilers.push(boiler);
                    made.floors.push((cell.low.x + cell.high.x) * 0.5);
                    made.floors.push(cell.low.y);
                    made.floors.push((cell.low.z + cell.high.z) * 0.5);
                }
            }
        }

        made
    }

    /// Her generator, or null.
    pub fn generator(&self) -> Option<&ShipFitting> {
        self.generator.as_ref()
    }

    /// A state at the hit: her generator running, her emergency power full, every cell's lamps dry and lit.
    pub fn start(&self, state: &mut FloodState) {
        state.power = Power::Main as i32;
        state.drowned = false;
        state.battery = self.emergency;
        state.shorted = vec![0; self.lamps.len() / 3];
        self.light(state);
    }

    /// Follows a state stepped seconds to the next: the generator drowned once the water over its foot reaches its depth; stopped past a limit and running again back within its margins; the emergency power's minutes spent while the generator does not run — under none once they are; each cell's lamps out once its water reaches them.
    pub fn follow(&self, state: &FloodState, next: &mut FloodState, seconds: f64) {
        if self.generator.is_none() {
            self.light(next);
            return;
        }

        if state.power != Power::Main as i32 {
            next.battery = state.battery - seconds;
        }

        let gaps = self.gaps_of(next);
        next.drowned = next.drowned || gaps[0] <= SinkFailures::REACHED;
        let mut running = state.power == Power::Main as i32;
        if running {
            running = SimMath::min(gaps[1], gaps[2]) > SinkFailures::REACHED;
        } else {
            running = gaps[3] <= SinkFailures::REACHED;
        }

        if next.drowned || !running {
            next.power = if next.battery > SinkFailures::REACHED {
                Power::Emergency as i32
            } else {
                Power::Dark as i32
            };
        } else {
            next.power = Power::Main as i32;
        }

        self.light(next);
    }

    /// How far a state stands from each threshold of her power — the water drowning her generator, in metres; her list and her trim stopping it and her coming back within its margins, as sines; her emergency power running out, in seconds — under 0 past it, infinity for none to come. These gate her pumps, so the bake lands a step on each; her lamps do not (LampGaps).
    pub fn gaps(&self, state: &FloodState) -> Vec<f64> {
        let mut found = vec![f64::INFINITY; Self::GAP_COUNT as usize];
        if self.generator.is_some() {
            let gaps_now = self.gaps_of(state);
            found[..4].copy_from_slice(&gaps_now[..4]);
            found[4] = if state.power != Power::Main as i32 {
                state.battery
            } else {
                f64::INFINITY
            };
        }

        found
    }

    /// Per cell of a state, how far its water stands under its lamps, in metres: under 0 past them, infinity for a cell without any. Lamps only light her and never move the physics, so no step lands on them (#112): the bake reads these only to place a cell's short inside the step that reached it.
    pub fn lamp_gaps(&self, state: &FloodState) -> Vec<f64> {
        let mut found = vec![0.0; state.shorted.len()];
        let up = Attitude::up(&state.rotation);
        for (cell, gap) in found.iter_mut().enumerate() {
            let lamp = cell * 3;
            if self.lamps[lamp].is_nan() {
                *gap = f64::INFINITY;
                continue;
            }

            let height = (up[0] * self.lamps[lamp])
                + (up[1] * self.lamps[lamp + 1])
                + (up[2] * self.lamps[lamp + 2]);
            *gap = height - state.heads[cell];
        }

        found
    }

    /// Her pumps' cells and rates, cell then rate, while her generator runs at a state; none while it does not.
    pub fn pumping(&self, state: &FloodState) -> Vec<f64> {
        if state.power == Power::Main as i32 {
            self.pumps.clone()
        } else {
            Vec::new()
        }
    }

    fn gaps_of(&self, state: &FloodState) -> [f64; 4] {
        let rotation = &state.rotation;
        let generator = self.generator.as_ref().expect("a generator");
        let foundation = generator.base;
        let foot = (rotation[3] * foundation.x)
            + (rotation[4] * foundation.y)
            + (rotation[5] * foundation.z);
        let list = SimMath::abs(rotation[7]);
        let trim = SimMath::abs(rotation[3]);
        let upright = rotation[4];
        let mut drowning = foot + generator.drowns_at - state.heads[self.cell as usize];
        if self.steamed {
            // Her driest boiler room's furnaces: a metre under them when none is aboard.
            let mut steam = -1.0;
            for at in 0..self.boilers.len() {
                let floor_at = (rotation[3] * self.floors[at * 3])
                    + (rotation[4] * self.floors[(at * 3) + 1])
                    + (rotation[5] * self.floors[(at * 3) + 2]);
                steam = SimMath::max(
                    steam,
                    floor_at + generator.drowns_at - state.heads[self.boilers[at] as usize],
                );
            }

            drowning = SimMath::min(drowning, steam);
        }

        [
            drowning,
            SimMath::min(self.list - list, upright),
            SimMath::min(self.trim - trim, upright),
            SimMath::max(
                SimMath::max(list - self.back_list, trim - self.back_trim),
                -upright,
            ),
        ]
    }

    fn light(&self, state: &mut FloodState) {
        let cells = state.shorted.len();
        if state.lit.len() != cells {
            let mut lit = vec![0u8; cells];
            let kept = state.lit.len().min(cells);
            lit[..kept].copy_from_slice(&state.lit[..kept]);
            state.lit = lit;
        }

        let up = Attitude::up(&state.rotation);
        for cell in 0..cells {
            let lamp = cell * 3;
            if self.lamps[lamp].is_nan() {
                state.lit[cell] = Power::Dark as u8;
                continue;
            }

            let height = (up[0] * self.lamps[lamp])
                + (up[1] * self.lamps[lamp + 1])
                + (up[2] * self.lamps[lamp + 2]);
            if self.on && state.heads[cell] >= height - SinkFailures::REACHED {
                state.shorted[cell] = 1;
            }

            let mut power = state.power;
            if power == Power::Emergency as i32 && self.emergency_cells[cell] == 0 {
                power = Power::Dark as i32;
            }

            state.lit[cell] = if state.shorted[cell] == 1 {
                Power::Dark as u8
            } else {
                power as u8
            };
        }
    }
}

/// C#'s double.NaN: its sign bit set.
const CS_NAN: f64 = f64::from_bits(0xFFF8_0000_0000_0000);
