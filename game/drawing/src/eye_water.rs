//! The view from under the water inside her (Unity's `EyeWater`; the Godot game's Underwater,
//! for a flooded cell's own water): while the eye is under its cell's water, as the pose has
//! that water's level and nothing else (`under_cell`), the look under it comes up — a murk
//! closing the view in to a few metres, the colour of the water lit as the cell is lit
//! (`murk`), the light through it filtered green and dulled —, and the sheet of the water
//! overhead is seen from below (her water's paints are two-sided). It goes the moment the eye
//! comes up. Its exposure holds the eye from opening wide on the dark under the water, there
//! and under the sea (#280).
//!
//! **Client glue.** Each frame find the eye's cell (`CellMap::cell_at` of the eye in her ship
//! space) and its world height, call `EyeWater::show` with `under_cell`'s answer, the cell's
//! power (`ShipPower`) and whether the eye is under the sea out of every cell, and apply the
//! returned `Look`: blend the underwater post look by `weight`; while `fog` draw the murk in
//! `murk` (nits) and while `filter` multiply by `FILTER` and desaturate by `SATURATION`; clamp
//! auto-exposure's least EV100 to `exposure_least`.

use sim::sinking::cell_map::CellMap;
use sim::sinking::ship_power::Power;

/// What the murk is lit to, in nits (linear RGB), by what lights the eye's cell: lamplight
/// scattered in water that has come in through her hold, a dim red on her emergency power, and
/// on nothing only what the eye's own fill lends the water before it.
pub(crate) const MAIN_MURK: [f32; 3] = [2.4, 7.0, 6.4];
pub(crate) const EMERGENCY_MURK: [f32; 3] = [3.6, 2.0, 1.6];
pub(crate) const DARK_MURK: [f32; 3] = [0.75, 2.1, 1.95];
/// The light through the water, filtered and dulled toward a grey green.
pub const FILTER: [f32; 3] = [0.74, 0.86, 0.8];
pub const SATURATION: f32 = -45.0;
/// How far the eye opens at most under the water, as the least exposure (EV100): in her cells,
/// and under the sea.
pub const CELL_EXPOSURE: f32 = 4.6;
pub const SEA_EXPOSURE: f32 = 9.4;

/// What the look under the water is set to this frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Look {
    /// 1 while the eye is under her water or the sea, else 0.
    pub weight: f32,
    /// Whether the murk and the filter are on: under a cell's water, not under the sea's (whose
    /// own look is the sea renderer's).
    pub fog: bool,
    pub filter: bool,
    pub murk: [f32; 3],
    /// The least exposure, EV100.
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

    /// Whether the eye is under the water of a cell of hers now.
    pub fn under(&self) -> bool {
        self.under
    }

    /// Whether the eye is under the sea now, out of every cell of hers.
    pub fn under_sea(&self) -> bool {
        self.under_sea
    }

    /// The look under the water, or none, for an eye under its cell's water or not, in a cell
    /// lit so; or under the sea, where only its exposure holds.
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

/// Whether an eye at a world height is under the water of its cell, by the levels a pose has
/// for her cells (`ShipPose::levels`): none in no cell, or a cell the pose has no level for.
pub fn under_cell(cell: i32, height: f64, levels: &[f64]) -> bool {
    cell != CellMap::NONE
        && cell >= 0
        && (cell as usize) < levels.len()
        && height < levels[cell as usize]
}

/// The murk's colour, in nits, of water in a cell lit so.
pub fn murk(lit: Power) -> [f32; 3] {
    match lit {
        Power::Main => MAIN_MURK,
        Power::Emergency => EMERGENCY_MURK,
        _ => DARK_MURK,
    }
}
