//! Green water (§5b.1): the mean effect of a seaway on an open well — a working deck between
//! bulwarks — whose edge stands low over the sea. Each edge the sea can come over
//! (FloodCell.ShippingEdges) is a weir between the well and a sea that stands wave_reach × the
//! wave height over its still level at a crest and as far under it in a trough: water comes
//! aboard where the crest stands over the edge and over the well's own water, and goes back
//! over where the well's water stands over the edge and over the trough — per metre of edge,
//! discharge × √(2g) × the depth over it^1.5 (SeaPhysics: shipping_discharge, wave_reach,
//! est.). So a well whose freeing ports drain it slower than the sea comes over its edge stands
//! above the sea, its loose water to the low side (TiltedBox), and a deck hole in it lets that
//! water below — the Gaul's loss; an edge deep under even the troughs only keeps the well at
//! the sea's level; in a still sea the edge is a plain weir both ways, so nothing comes over
//! until the edge is under. A well its edges pass water for fills and drains within seconds —
//! far inside a step — so SinkStepper holds it as a stiff cell: its head solved for the step
//! with this flow counted (Into), and the step's water given at that head (Ship). One the
//! stepper lets go is given the flow at its level, stopped where the flow turns, so it never
//! overshoots. Only +, −, ×, ÷ and square roots on 64-bit floats run here (D4, R21). Ship-local
//! metres; heights along the world's up from her origin, as the sea's. The Godot game's
//! layout() and surface(), which only hand her wells to the extension, are not here, nor the up
//! surface() kept for it.
//!
//! Ported from the C# `Sinking/ShippedWater.cs`.

use crate::sim_math::SimMath;
use crate::sinking::attitude::Attitude;
use crate::sinking::flood_cell::CellKind;
use crate::sinking::flood_state::FloodState;
use crate::sinking::sea_physics::SeaPhysics;
use crate::sinking::ship_structure::ShipStructure;
use crate::sinking::tilted_box::TiltedBox;
use std::sync::Arc;

/// Green water (§5b.1): the mean effect of a seaway on an open well — a working deck between bulwarks — whose edge stands low over the sea. Each edge the sea can come over (FloodCell.ShippingEdges) is a weir between the well and a sea that stands wave_reach × the wave height over its still level at a crest and as far under it in a trough: water comes aboard where the crest stands over the edge and over the well's own water, and goes back over where the well's water stands over the edge and over the trough — per metre of edge, discharge × √(2g) × the depth over it^1.5 (SeaPhysics: shipping_discharge, wave_reach, est.). So a well whose freeing ports drain it slower than the sea comes over its edge stands above the sea, its loose water to the low side (TiltedBox), and a deck hole in it lets that water below — the Gaul's loss; an edge deep under even the troughs only keeps the well at the sea's level; in a still sea the edge is a plain weir both ways, so nothing comes over until the edge is under. A well its edges pass water for fills and drains within seconds — far inside a step — so SinkStepper holds it as a stiff cell: its head solved for the step with this flow counted (Into), and the step's water given at that head (Ship). One the stepper lets go is given the flow at its level, stopped where the flow turns, so it never overshoots. Only +, −, ×, ÷ and square roots on 64-bit floats run here (D4, R21). Ship-local metres; heights along the world's up from her origin, as the sea's. The Godot game's layout() and surface(), which only hand her wells to the extension, are not here, nor the up surface() kept for it.
#[derive(Clone, Debug)]
pub struct ShippedWater {
    /// Per cell, its place among the wells, or -1 for a cell the sea comes into only through its openings; per well, its cell, its edges' ends in ship space — six numbers an edge — and lengths, and at the attitude last begun, its edges' ends' heights — two an edge — and the lowest of them.
    well_of: Vec<i32>,
    cells: Vec<i32>,
    ends: Vec<Vec<f64>>,
    lengths: Vec<Vec<f64>>,
    heights: Vec<Vec<f64>>,
    lowest: Vec<f64>,
    /// How far a crest stands over the still sea, and a trough under it, in metres; discharge × √(2g); and at the step last begun, the crest's and the trough's heights.
    reach: f64,
    rate: f64,
    crest: f64,
    trough: f64,
}

impl ShippedWater {
    /// A stretch of edge whose depth changes by less than this along it, in metres, is taken at its middle's depth; the level where the flow turns is found to TurnTolerance metres in at most TurnSteps halvings.
    pub const LEVEL_STRETCH: f64 = 1e-6;

    pub const TURN_TOLERANCE: f64 = 1e-6;

    pub const TURN_STEPS: i32 = 60;

    /// The green water a structure's open wells ship in a sea of waves waveHeight metres high, under the sea's constants.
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

    /// Turns the wells' edges to a rotation, the sea still at sea: the step about to be taken.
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

    /// Whether a cell, its water at level, is a well its edges may pass water for at the attitude begun: the crest or its own water over an edge's lowest end.
    pub fn ships(&self, cell: i32, level: f64) -> bool {
        let well = self.well_of[cell as usize];
        well != -1 && SimMath::max(self.crest, level) > self.lowest[well as usize]
    }

    /// The highest a cell's water may be held at: the crest for a well, which nothing comes over past it; negative infinity for any other cell.
    pub fn highest(&self, cell: i32) -> f64 {
        if self.well_of[cell as usize] != -1 {
            self.crest
        } else {
            f64::NEG_INFINITY
        }
    }

    /// The m³ a second a cell takes over its edges, its water at level: positive aboard, 0 for a cell that is no well.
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

    /// Gives every well of a state its seconds of green water on the sea's account, before the step's openings move theirs: one held (1) at the head the step solved in heads, the flow there — what its openings pass then brings it to that head, so it may hold more than it can for the moment; any other the flow at its level, stopped where the flow turns and at its ceiling — each cell's water at any attitude boxes — its head in heads following. A full well is the sea's own: nothing comes over its edge.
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

    /// ∫ max(0, high − max(edge, low))^1.5 along an edge length long whose height runs straight from from to to: the depth^1.5 a weir passes, summed over its wet stretch, water at high coming over it to water at low. With u the depth over the edge itself, straight from u0 to u1 and capped at the most, U = high − low: the integral of min(u, U)^1.5 over u's positive part is ⅖ u^2.5 up to U and ⅖ U^2.5 + U^1.5 (u − U) past it, so the stretch's is its length × the difference of that between u0 and u1 over u1 − u0.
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
