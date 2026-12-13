//! Green water: a seaway's mean over a low well edge, each edge a weir both ways to crest/trough.

use crate::sim_math::SimMath;
use crate::sinking::attitude::Attitude;
use crate::sinking::flood_cell::CellKind;
use crate::sinking::flood_state::FloodState;
use crate::sinking::sea_physics::SeaPhysics;
use crate::sinking::ship_structure::ShipStructure;
use crate::sinking::tilted_box::TiltedBox;

/// SinkStepper holds such a well as a stiff cell.
#[derive(Clone, Debug)]
pub struct ShippedWater {
    /// -1 for no well; per well, ends are six numbers an edge and heights two.
    well_of: Vec<i32>,
    cells: Vec<i32>,
    ends: Vec<Vec<f64>>,
    lengths: Vec<Vec<f64>>,
    heights: Vec<Vec<f64>>,
    lowest: Vec<f64>,
    /// Metres a crest stands over the still sea; `rate` is discharge × √(2g).
    reach: f64,
    rate: f64,
    crest: f64,
    trough: f64,
}

impl ShippedWater {
    /// Metres: an edge whose depth changes by less is taken at its middle's depth.
    pub const LEVEL_STRETCH: f64 = 1e-6;

    pub const TURN_TOLERANCE: f64 = 1e-6;

    pub const TURN_STEPS: i32 = 60;

    pub fn new(structure: &ShipStructure, wave_height: f64, sea: &SeaPhysics) -> Self {
        let mut made = ShippedWater {
            well_of: vec![0; structure.cells.len()],
            cells: Vec::new(),
            ends: Vec::new(),
            lengths: Vec::new(),
            heights: Vec::new(),
            lowest: Vec::new(),
            reach: sea.wave_reach * wave_height,
            rate: sea.shipping_discharge * SimMath::sqrt(2.0 * sea.gravity),
            crest: 0.0,
            trough: 0.0,
        };
        for (cell, well) in structure.cells.iter().enumerate() {
            if well.kind != CellKind::OpenWell || well.shipping_edges.is_empty() {
                made.well_of[cell] = -1;
                continue;
            }

            made.well_of[cell] = made.cells.len() as i32;
            let edges = well.shipping_edges.len() / 2;
            let mut ends = vec![0.0; edges * 6];
            let mut lengths = vec![0.0; edges];
            for edge in 0..edges {
                let a = well.shipping_edges[edge * 2];
                let b = well.shipping_edges[(edge * 2) + 1];
                ends[edge * 6] = a.x;
                ends[(edge * 6) + 1] = a.y;
                ends[(edge * 6) + 2] = a.z;
                ends[(edge * 6) + 3] = b.x;
                ends[(edge * 6) + 4] = b.y;
                ends[(edge * 6) + 5] = b.z;
                let dx = b.x - a.x;
                let dy = b.y - a.y;
                let dz = b.z - a.z;
                lengths[edge] = SimMath::sqrt((dx * dx) + (dy * dy) + (dz * dz));
            }

            made.cells.push(cell as i32);
            made.ends.push(ends);
            made.heights.push(vec![0.0; lengths.len() * 2]);
            made.lengths.push(lengths);
            made.lowest.push(0.0);
        }

        made
    }

    pub fn begin(&mut self, rotation: &[f64], sea: f64) {
        self.crest = sea + self.reach;
        self.trough = sea - self.reach;
        let up = Attitude::up(rotation);
        for well in 0..self.cells.len() {
            let ends = &self.ends[well];
            let heights = &mut self.heights[well];
            let mut lowest = f64::INFINITY;
            for (end, height) in heights.iter_mut().enumerate() {
                let at = end * 3;
                *height = (up[0] * ends[at]) + (up[1] * ends[at + 1]) + (up[2] * ends[at + 2]);
                lowest = SimMath::min(lowest, *height);
            }

            self.lowest[well] = lowest;
        }
    }

    /// The crest or its own water over an edge's lowest end.
    pub fn ships(&self, cell: i32, level: f64) -> bool {
        let well = self.well_of[cell as usize];
        well != -1 && SimMath::max(self.crest, level) > self.lowest[well as usize]
    }

    /// The crest for a well, as nothing comes over past it; else negative infinity.
    pub fn highest(&self, cell: i32) -> f64 {
        if self.well_of[cell as usize] != -1 {
            self.crest
        } else {
            f64::NEG_INFINITY
        }
    }

    /// m³/s over its edges, positive aboard.
    pub fn into(&self, cell: i32, level: f64) -> f64 {
        let well = self.well_of[cell as usize];
        if well == -1 {
            return 0.0;
        }

        let heights = &self.heights[well as usize];
        let lengths = &self.lengths[well as usize];
        let mut depth = 0.0;
        for (edge, &length) in lengths.iter().enumerate() {
            let from = heights[edge * 2];
            let to = heights[(edge * 2) + 1];
            depth += Self::over(from, to, length, self.crest, level);
            depth -= Self::over(from, to, length, level, self.trough);
        }

        self.rate * depth
    }

    /// Before openings move theirs; a held well at its solved head, others stop where flow turns.
    pub fn ship(
        &self,
        state: &mut FloodState,
        heads: &mut [f64],
        held: &[u8],
        boxes: &mut [TiltedBox],
        seconds: f64,
    ) {
        for &cell in &self.cells {
            let cell = cell as usize;
            let held_box = &mut boxes[cell];
            let water = state.water[cell];
            if water >= held_box.capacity() {
                continue;
            }

            let solved = held[cell] == 1;
            let level = if solved {
                heads[cell]
            } else {
                held_box.height(water)
            };
            let now = self.into(cell as i32, level);
            if now == 0.0 {
                continue;
            }

            let mut amount = now * seconds;
            if !solved {
                let after = held_box.height(water + amount);
                if self.into(cell as i32, after) * now <= 0.0 {
                    amount =
                        held_box.volume(self.still_level(cell as i32, level, after, now > 0.0))
                            - water;
                }

                amount = SimMath::min(amount, held_box.capacity() - water);
            }

            amount = SimMath::max(amount, -water);
            state.water[cell] = water + amount;
            state.sea_given += amount;
            if !solved {
                heads[cell] = held_box.height(state.water[cell]);
            }
        }
    }

    /// ∫ max(0, high − max(edge, low))^1.5 along a straight edge, in closed form.
    pub fn over(from: f64, to: f64, length: f64, high: f64, low: f64) -> f64 {
        let most = high - low;
        if most <= 0.0 {
            return 0.0;
        }

        let u0 = high - from;
        let u1 = high - to;
        if SimMath::abs(u1 - u0) < Self::LEVEL_STRETCH {
            let depth = SimMath::clamp((u0 + u1) * 0.5, 0.0, most);
            return length * depth * SimMath::sqrt(depth);
        }

        length * (summed(u1, most) - summed(u0, most)) / (u1 - u0)
    }

    fn still_level(&self, cell: i32, mut low: f64, mut high: f64, rising: bool) -> f64 {
        for _ in 0..Self::TURN_STEPS {
            if SimMath::abs(high - low) <= Self::TURN_TOLERANCE {
                break;
            }

            let middle = (low + high) * 0.5;
            if (self.into(cell, middle) > 0.0) == rising {
                low = middle;
            } else {
                high = middle;
            }
        }

        (low + high) * 0.5
    }
}

fn summed(u: f64, most: f64) -> f64 {
    if u <= 0.0 {
        return 0.0;
    }

    if u <= most {
        return 0.4 * u * u * SimMath::sqrt(u);
    }

    (0.4 * most * most * SimMath::sqrt(most)) + (most * SimMath::sqrt(most) * (u - most))
}
