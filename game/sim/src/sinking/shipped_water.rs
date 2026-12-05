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
//! Ported from the C# `Sinking/ShippedWater.cs`; bodies are `todo!()` until its work package
//! (docs/port-plan.md) fills them.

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
    pub fn new(structure: Arc<ShipStructure>, wave_height: f64, sea: Arc<SeaPhysics>) -> Self {
        todo!()
    }

    /// Turns the wells' edges to a rotation, the sea still at sea: the step about to be taken.
    pub fn begin(&mut self, rotation: &[f64], sea: f64) {
        todo!()
    }

    /// Whether a cell, its water at level, is a well its edges may pass water for at the attitude begun: the crest or its own water over an edge's lowest end.
    pub fn ships(&self, cell: i32, level: f64) -> bool {
        todo!()
    }

    /// The highest a cell's water may be held at: the crest for a well, which nothing comes over past it; negative infinity for any other cell.
    pub fn highest(&self, cell: i32) -> f64 {
        todo!()
    }

    /// The m³ a second a cell takes over its edges, its water at level: positive aboard, 0 for a cell that is no well.
    pub fn into(&self, cell: i32, level: f64) -> f64 {
        todo!()
    }

    /// Gives every well of a state its seconds of green water on the sea's account, before the step's openings move theirs: one held (1) at the head the step solved in heads, the flow there — what its openings pass then brings it to that head, so it may hold more than it can for the moment; any other the flow at its level, stopped where the flow turns and at its ceiling — each cell's water at any attitude boxes — its head in heads following. A full well is the sea's own: nothing comes over its edge.
    pub fn ship(
        &self,
        state: &mut FloodState,
        heads: &mut [f64],
        held: &[u8],
        boxes: &[TiltedBox],
        seconds: f64,
    ) {
        todo!()
    }

    /// ∫ max(0, high − max(edge, low))^1.5 along an edge length long whose height runs straight from from to to: the depth^1.5 a weir passes, summed over its wet stretch, water at high coming over it to water at low. With u the depth over the edge itself, straight from u0 to u1 and capped at the most, U = high − low: the integral of min(u, U)^1.5 over u's positive part is ⅖ u^2.5 up to U and ⅖ U^2.5 + U^1.5 (u − U) past it, so the stretch's is its length × the difference of that between u0 and u1 over u1 − u0.
    pub fn over(from: f64, to: f64, length: f64, high: f64, low: f64) -> f64 {
        todo!()
    }
}
