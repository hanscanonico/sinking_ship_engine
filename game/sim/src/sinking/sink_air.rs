//! The air in her cells (§5b.1): SinkStepper's air stage. A cell's air is free while an opening
//! gives it a way to the sky — one whose top stands at or over the cell's water, out to the sea
//! or the sky, the air bubbling up through any water there, or into a cell not full, whose air
//! it joins, free in turn. Air only rises: through an opening lying flatter than steep with the
//! cell over it, it passes only into air standing there, never down into water. Once none does
//! it is trapped, and trapped cells that touch through a dry opening — its top over the water
//! on both sides — share one pocket and one pressure. Both are read from world heights — the
//! openings' tops, the cells' water — so a hull upside down traps air against its old floors
//! with no special case. A pocket keeps its air as the m³ it would fill at the atmosphere's
//! pressure: in the room its cells leave over their water it is squeezed to a pressure (Boyle's
//! law, at one temperature) that pushes back on the water coming in (Lift), and it leaks out
//! through each of its cells' leak areas — rivets, seams — by the orifice law, at what the
//! pocket stands over the sea outside the cell's highest corner. The research's simple form for
//! a step of seconds: free or trapped, plus one slow leak. Pressures are metres of sea, as
//! heads are. Only +, −, ×, ÷ and square roots on 64-bit floats run here (D4, R21). Ship-local
//! metres along the world's up from her origin, as SinkStepper's. What the Godot game keeps
//! only to hand the extension (SinkNative) — turned_all, faces, pockets and the one list of
//! every pocket's cells — is not here. The class is open, as the Godot game's is, to the test
//! that puts a pocket of its own pushing in its place (Lift).
//!
//! Ported from the C# `Sinking/SinkAir.cs`; bodies are `todo!()` until its work package
//! (docs/port-plan.md) fills them.

use crate::sinking::flood_state::FloodState;
use crate::sinking::sea_physics::SeaPhysics;
use crate::sinking::tilted_box::TiltedBox;
use std::sync::Arc;

/// The air in her cells (§5b.1): SinkStepper's air stage. A cell's air is free while an opening gives it a way to the sky — one whose top stands at or over the cell's water, out to the sea or the sky, the air bubbling up through any water there, or into a cell not full, whose air it joins, free in turn. Air only rises: through an opening lying flatter than steep with the cell over it, it passes only into air standing there, never down into water. Once none does it is trapped, and trapped cells that touch through a dry opening — its top over the water on both sides — share one pocket and one pressure. Both are read from world heights — the openings' tops, the cells' water — so a hull upside down traps air against its old floors with no special case. A pocket keeps its air as the m³ it would fill at the atmosphere's pressure: in the room its cells leave over their water it is squeezed to a pressure (Boyle's law, at one temperature) that pushes back on the water coming in (Lift), and it leaks out through each of its cells' leak areas — rivets, seams — by the orifice law, at what the pocket stands over the sea outside the cell's highest corner. The research's simple form for a step of seconds: free or trapped, plus one slow leak. Pressures are metres of sea, as heads are. Only +, −, ×, ÷ and square roots on 64-bit floats run here (D4, R21). Ship-local metres along the world's up from her origin, as SinkStepper's. What the Godot game keeps only to hand the extension (SinkNative) — turned_all, faces, pockets and the one list of every pocket's cells — is not here. The class is open, as the Godot game's is, to the test that puts a pocket of its own pushing in its place (Lift).
#[derive(Clone, Debug)]
pub struct SinkAir {
    on: bool,
    /// The atmosphere's pressure as metres of sea; the free air a square metre of leak passes a second per root metre of sea it is pushed by, at the atmosphere's pressure; and the least air a pocket holds.
    atmosphere: f64,
    speed: f64,
    least: f64,
    /// Per cell: its water at any attitude (the stepper's, turned with it), the water it holds full, the area its air leaks through, and the openings that touch it. Added cell by cell, and read as arrays once Close has been called.
    added_boxes: Vec<TiltedBox>,
    added_capacity: Vec<f64>,
    added_leaks: Vec<f64>,
    boxes: Vec<TiltedBox>,
    capacity: Vec<f64>,
    leaks: Vec<f64>,
    touching: Vec<Vec<i32>>,
    /// Per opening, in the stepper's order: its sides, the seconds it takes to shut from the hit (0 for one that stays as it is, under 0 for one shut until it fails), the ship axis it is flat across and which way along it its first side lies (1 or -1); and at the attitude last turned to its top, and the way air passes it — 1 up from its first side only, -1 up from its second only, 0 either way. Added opening by opening, and read as arrays once Close has been called.
    added_first: Vec<i32>,
    added_second: Vec<i32>,
    added_shut_time: Vec<f64>,
    added_axis: Vec<i32>,
    added_facing: Vec<f64>,
    first: Vec<i32>,
    second: Vec<i32>,
    shut_time: Vec<f64>,
    axis: Vec<i32>,
    facing: Vec<f64>,
    top: Vec<f64>,
    upward: Vec<i32>,
    /// For the step begun (Begin): each cell's pocket — its first cell — or -1 for free air; and by its first cell, each pocket's air once the step's leak is out, and its cells.
    pocket: Vec<i32>,
    air: Vec<f64>,
    members: Vec<Vec<i32>>,
    /// The push each pocket was last worked out at, by its first cell, and the heads of its cells it was worked out from: a solve asks it again at every opening of a cell.
    pushed: Vec<f64>,
    pushed_at: Vec<f64>,
    /// Per cell, for the step begun: 1 where its water is held by a pocket (Holding), and 1 where no head but its own moves its push (Alone).
    holding: Vec<u8>,
    alone: Vec<u8>,
}

impl SinkAir {
    /// FloodState.Air of a cell whose air is free.
    pub const FREE: f64 = -1.0;

    /// The other side of an opening to the sea or the sky (SinkStepper.Outside).
    pub const OUTSIDE: i32 = -1;

    /// The sine of 45°: an opening whose face turns further than this toward the world's up lies flat, and air passes it only upward.
    pub const SQRT_HALF: f64 = 0.7071067811865476;

    pub fn new(sea: Arc<SeaPhysics>) -> Self {
        todo!()
    }

    /// Adds a cell: its water's box, the water it holds full, and the area its air leaks through.
    pub fn add_cell(&mut self, box_: &TiltedBox, capacity: f64, leak_area: f64) {
        todo!()
    }

    /// Adds an opening between a first and a second side — a cell each, or Outside — that the ship shuts over shutTime seconds from the hit, 0 for never: flat across a ship axis, the first lying along it the way of facing's sign.
    pub fn add_opening(&mut self, first: i32, second: i32, shut_time: f64, axis: i32, facing: f64) {
        todo!()
    }

    /// Done adding: each cell's openings, by index, as touching has them — the stepper's own rows, which it fills anew as openings give way.
    pub fn close(&mut self, touching: &[Vec<i32>]) {
        todo!()
    }

    /// An opening turned to the attitude where the world's up is up in the ship's axes: its highest corner at top.
    pub fn turned(&mut self, index: i32, top: f64, up: &[f64]) {
        todo!()
    }

    /// The air of every cell of a state, whose water is where it starts: free, or all its room's air at the atmosphere's pressure, trapped.
    pub fn start(&self, state: &mut FloodState) {
        todo!()
    }

    /// Begins a step of seconds from a state, the boxes turned to its attitude: its trapped cells cut into pockets, each with its air less what it leaks over the step at the pressure it starts it under — out first, so the water the step moves comes in behind it rather than a step late.
    pub fn begin(&mut self, state: &FloodState, seconds: f64) {
        todo!()
    }

    /// Per cell, 1 where its water is held by a pocket in the step begun (Holds) — only then does its pocket lift its push (Lift) — else 0: read, never written.
    pub fn holding(&self) -> &[u8] {
        todo!()
    }

    /// Per cell, 1 where in the step begun no head but its own moves the push lifting its water (Lift) — its air free, or a pocket of its own — 0 where another cell of its pocket's does: read, never written.
    pub fn alone(&self) -> &[u8] {
        todo!()
    }

    /// The step begun's pockets as FloodWatch reads them: each cell's pocket, by its first cell, -1 for none; and each pocket's air by its first cell. The first two of what the Godot game's pockets() hands its extension.
    pub fn pocket_of(&self) -> &[i32] {
        todo!()
    }

    pub fn pocket_air(&self) -> &[f64] {
        todo!()
    }

    /// The atmosphere's pressure as metres of sea, and the least air a pocket holds.
    pub fn atmosphere(&self) -> f64 {
        todo!()
    }

    pub fn least(&self) -> f64 {
        todo!()
    }

    /// Whether a cell's water is held by a pocket in the step begun.
    pub fn holds(&self, cell: i32) -> bool {
        todo!()
    }

    /// Whether a and b are cells of one pocket in the step begun.
    pub fn shared(&self, a: i32, b: i32) -> bool {
        todo!()
    }

    /// The cells of a cell's pocket, itself among them; none for free air.
    pub fn members(&self, cell: i32) -> Vec<i32> {
        todo!()
    }

    /// Per cell, 1 where the water's flow can move with the pressure of a cell's pocket in the step begun: a cell of the pocket, or one an opening joins to one of them. Every other cell's flows stand as they were.
    pub fn reached(&self, cell: i32) -> Vec<u8> {
        todo!()
    }

    /// How far over a cell's water its pocket's pressure stands, in metres of sea, across an opening to another — none to a cell of the same pocket — with the cells' heads at heads: what lifts its water's push.
    /// C# `virtual`: see docs/sim-architecture.md (virtual methods).
    pub fn lift(&mut self, cell: i32, other: i32, heads: &[f64]) -> f64 {
        todo!()
    }

    /// Every cell's pocket's pressure with a state's heads, the boxes turned to its attitude and a step of none begun from it: in metres of sea over nothing — the atmosphere's and the push of its squeezed air — or 0 for a cell holding none.
    pub fn pressures(&mut self, state: &FloodState) -> Vec<f64> {
        todo!()
    }

    /// Settles the next state's air once the step begun has moved the water and turned her: each pocket's air shared out over the room its cells have left; then which cells are free, and those newly trapped holding their room's air at the atmosphere's pressure.
    pub fn settle(&self, next: &mut FloodState) {
        todo!()
    }

    /// The highest top of a cell's openings at the attitude last turned to: once its water passes it, nothing lets its air out; minus infinity for a cell with none.
    pub fn highest_top(&self, cell: i32) -> f64 {
        todo!()
    }
}
