use crate::sim_math::SimMath;
use crate::sinking::attitude::Attitude;
use crate::sinking::flood_state::FloodState;
use crate::sinking::sea_physics::SeaPhysics;
use crate::sinking::ship_fitting::FittingKind;
use crate::sinking::ship_fitting::ShipFitting;
use crate::sinking::ship_structure::ShipStructure;
use crate::sinking::sink_failures::SinkFailures;
use std::sync::Arc;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Default)]
pub enum Power {
    #[default]
    Dark = 0,
    Emergency = 1,
    Main = 2,
}

impl Power {
    pub const COUNT: i32 = 3;

    pub fn from_i32(value: i32) -> Option<Power> {
        match value {
            0 => Some(Power::Dark),
            1 => Some(Power::Emergency),
            2 => Some(Power::Main),
            _ => None,
        }
    }
}

/// Generator while its foot is dry and her list and trim allowed (hysteresis), emergency, dark.
#[derive(Clone, Debug)]
pub struct ShipPower {
    on: bool,
    generator: Option<ShipFitting>,
    cell: i32,
    /// Sines of the limits; the back_ ones less their margin.
    list: f64,
    trim: f64,
    back_list: f64,
    back_trim: f64,
    /// Seconds.
    emergency: f64,
    steamed: bool,
    boilers: Vec<i32>,
    /// Per boiler: its floor's middle, x, y, z.
    floors: Vec<f64>,
    /// Per cell: its lamps' x, y, z, NaN for none.
    lamps: Vec<f64>,
    emergency_cells: Vec<u8>,
    /// Per pump: its cell, then the water it lifts a second.
    pumps: Vec<f64>,
}

impl ShipPower {
    pub const GAP_COUNT: i32 = 5;

    /// On only with the failures stage.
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

    pub fn generator(&self) -> Option<&ShipFitting> {
        self.generator.as_ref()
    }

    pub fn start(&self, state: &mut FloodState) {
        state.power = Power::Main as i32;
        state.drowned = false;
        state.battery = self.emergency;
        state.shorted = vec![0; self.lamps.len() / 3];
        self.light(state);
    }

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

    /// Under 0 past a threshold; they gate her pumps, so the bake lands a step on each.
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

    /// Metres; lamps never move the physics, so no step lands on them, only shorts are placed.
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
