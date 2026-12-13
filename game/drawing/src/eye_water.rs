//! The view from under a flooded cell's water inside her: murk, green filter, an exposure floor.

use sim::sinking::cell_map::CellMap;
use sim::sinking::ship_power::Power;

/// In nits (linear RGB), by what lights the eye's cell.
pub(crate) const MAIN_MURK: [f32; 3] = [2.4, 7.0, 6.4];
pub(crate) const EMERGENCY_MURK: [f32; 3] = [3.6, 2.0, 1.6];
pub(crate) const DARK_MURK: [f32; 3] = [0.75, 2.1, 1.95];
pub const FILTER: [f32; 3] = [0.74, 0.86, 0.8];
pub const SATURATION: f32 = -45.0;
/// Least exposure (EV100) under water, so the eye never opens wide on the dark.
pub const CELL_EXPOSURE: f32 = 4.6;
pub const SEA_EXPOSURE: f32 = 9.4;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Look {
    pub weight: f32,
    /// Off under the sea, whose own look is the sea renderer's.
    pub fog: bool,
    pub filter: bool,
    pub murk: [f32; 3],
    /// EV100.
    pub exposure_least: f32,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct EyeWater {
    under: bool,
    under_sea: bool,
}

impl EyeWater {
    pub fn new() -> EyeWater {
        EyeWater::default()
    }

    pub fn under(&self) -> bool {
        self.under
    }

    pub fn under_sea(&self) -> bool {
        self.under_sea
    }

    pub fn show(&mut self, under: bool, lit: Power, under_sea: bool) -> Look {
        self.under = under;
        self.under_sea = under_sea && !under;
        Look {
            weight: if under || self.under_sea { 1.0 } else { 0.0 },
            fog: !self.under_sea,
            filter: !self.under_sea,
            murk: murk(lit),
            exposure_least: if self.under_sea {
                SEA_EXPOSURE
            } else {
                CELL_EXPOSURE
            },
        }
    }
}

/// By the levels a pose has for her cells (`ShipPose::levels`).
pub fn under_cell(cell: i32, height: f64, levels: &[f64]) -> bool {
    cell != CellMap::NONE
        && cell >= 0
        && (cell as usize) < levels.len()
        && height < levels[cell as usize]
}

pub fn murk(lit: Power) -> [f32; 3] {
    match lit {
        Power::Main => MAIN_MURK,
        Power::Emergency => EMERGENCY_MURK,
        _ => DARK_MURK,
    }
}
