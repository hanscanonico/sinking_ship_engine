//! One piece of her hull as the bake follows it (SinkBake): a whole ship is one piece, a broken
//! one two or three (SH33, HullBreak) — each its own stepper (SinkStepper) over its own
//! sections, cells, mass and openings, and its own state. Each step it is carried to brings its
//! events — a cell's first water, a cell full, water first over a low wall or down a stair, a
//! pocket trapped or let out, a lurch, a side's boats useless, what gives way, the plunge, the
//! bottom, the piece going — and where a ceiling, a sill or a threshold comes within a step,
//! how far it stands from each (GapsOf), so the bake lands a step there. How it ends — gone,
//! afloat, aground — once it does: a piece that has ended is not stepped again.
//!
//! Ported from the C# `Sinking/BakePiece.cs`; bodies are `todo!()` until its work package
//! (docs/port-plan.md) fills them.

use crate::shared::Shared;
use crate::sinking::flood_state::FloodState;
use crate::sinking::funnel_stays::FunnelStays;
use crate::sinking::sea_physics::SeaPhysics;
use crate::sinking::ship_fitting::ShipFitting;
use crate::sinking::ship_power::ShipPower;
use crate::sinking::sink_failures::SinkFailures;
use crate::sinking::sink_stepper::SinkStepper;
use crate::sinking::sink_timeline;
use crate::vec2::Vec2;
use crate::vec2i::Vec2i;
use std::sync::Arc;

/// The lurch rule (§5b.4), followed step by step: a lurch while her list changes faster than lurch_rate_deg a second, the list it swings her by added up over it; warned at its precursor — the last time she lost her stability since the lurch before — and never less than lurch_warning seconds ahead, which is where the bake places the warning when the precursor comes later or never. Stood further on end than she is level along her length — past 45° of trim — she has no list to speak of: a roll then is no lurch.
#[derive(Clone, Debug)]
pub struct Lurches {
    pub events: Vec<sink_timeline::Event>,
    rate: f64,
    warning: f64,
    /// The second she last lost her stability, -1 for not since the last lurch; and the lurch under way: its first second, and the list it has swung her by, in radians, or -1 for none.
    lost_at: f64,
    from: f64,
    swung: f64,
}

impl Lurches {
    pub fn new(sea: Arc<SeaPhysics>) -> Self {
        todo!()
    }

    /// Follows the step from one state to the next, some seconds long.
    pub fn follow(&mut self, before: &FloodState, after: &FloodState, seconds: f64) {
        todo!()
    }

    /// Ends the lurch under way, if any, at a state: its warning first, then the lurch, which carries the second it was warned at.
    pub fn close(&mut self, at: &FloodState) {
        todo!()
    }
}

/// What gives way (SinkFailures), followed step by step: an opening or a wall's panel starting to leak, and giving way; a funnel's fall, warned at its creak — the last time it began to creak while it stood, creak_share of the way to a limit of its stays — and never less than fall_warning seconds ahead, the bake placing the warning where the creak comes later or never; her generator stopping and running again, and her going dark; a cell's water reaching its lamps; and her hull creaking once its bending passes stressed_share of its strength.
#[derive(Clone, Debug)]
pub struct Failures {
    pub events: Vec<sink_timeline::Event>,
    stepper: Shared<SinkStepper>,
    funnels: Shared<FunnelStays>,
    power: Shared<ShipPower>,
    generator: String,
    /// Whether her hull has creaked.
    pub creaked: bool,
    warning: f64,
    stressed: f64,
    /// Per funnel, the second it last began to creak while standing, or -1 for not now.
    creak_at: Vec<f64>,
}

impl Failures {
    pub fn new(stepper: Shared<SinkStepper>, sea: Arc<SeaPhysics>) -> Self {
        todo!()
    }

    /// Follows the step from one state to the next.
    pub fn follow(&mut self, before: &FloodState, after: &FloodState) {
        todo!()
    }
}

/// One piece of her hull as the bake follows it (SinkBake): a whole ship is one piece, a broken one two or three (SH33, HullBreak) — each its own stepper (SinkStepper) over its own sections, cells, mass and openings, and its own state. Each step it is carried to brings its events — a cell's first water, a cell full, water first over a low wall or down a stair, a pocket trapped or let out, a lurch, a side's boats useless, what gives way, the plunge, the bottom, the piece going — and where a ceiling, a sill or a threshold comes within a step, how far it stands from each (GapsOf), so the bake lands a step there. How it ends — gone, afloat, aground — once it does: a piece that has ended is not stepped again.
#[derive(Clone, Debug)]
pub struct BakePiece {
    pub stepper: Shared<SinkStepper>,
    pub state: FloodState,
    /// Its place among the pieces (SinkTimeline.Spans): 0 for the whole ship.
    pub id: i32,
    pub end: sink_timeline::TimelineEnd,
    /// The physics second it was wholly under, or -1 for never.
    pub gone_at: f64,
    /// Its pockets' pressures at its last state kept (SinkStepper.Pressures).
    pub pressures: Vec<f64>,
    /// The worst its bending came to, a share of its strength — positive hogging — and where.
    pub bending: f64,
    pub bending_x: f64,
    /// While a hinge is forming in it (HullBreak): the weak spot's index in her strength, and the second the hinge began; -1 for none.
    pub hinge: i32,
    pub hinged_at: f64,
    sea: Arc<SeaPhysics>,
    events: Vec<sink_timeline::Event>,
    cells: i32,
    wet: Vec<u8>,
    full: Vec<u8>,
    names: Vec<String>,
    /// Each opening's two sides (SinkStepper.OpeningSides), as they stay.
    sides: Vec<Vec2i>,
    spilled: Vec<u8>,
    doors_move_until: f64,
    plunged: bool,
    grounded: bool,
    lurches: Lurches,
    boats: Vec<ShipFitting>,
    useless: Vec<u8>,
    /// What gives way, with the failures stage on; and its events (Failures).
    failures: Option<Shared<SinkFailures>>,
    failing: Option<Failures>,
    /// Per ceiling and sill — every cell's ceiling, then every opening's sill, then with the air stage on every cell's highest opening top, then with the failures stage on every threshold of what can give way (SinkFailures.Gaps) — how far under it the water stood at the last state, and 1 once it was ever under it by more than Reached; and 1 once a step has landed on it, or for a sill no step lands on.
    gaps: Vec<f64>,
    under: Vec<u8>,
    landed: Vec<u8>,
}

impl BakePiece {
    /// A level this close to a ceiling or a sill, in metres, has reached it: the timeline's millimetre.
    pub const REACHED: f64 = 1e-3;

    /// Less than this many m³ a second of its water changing anywhere, and no door still moving: the water has stopped coming in — or its pumps lift out what still does (SH31) — (est.: a litre a second, under 20 t in the bake's whole cap, where sinking her within it takes hundreds).
    pub const STILL: f64 = 1e-3;

    /// Slower than this it lies still: m/s of heave, radians a second of pitch and roll (est.: a millimetre and a twentieth of a degree in a quarter of an hour).
    pub const STILL_RISE: f64 = 1e-6;

    pub const STILL_TURN: f64 = 1e-6;

    /// The cosine of 45°.
    pub const SQRT_HALF: f64 = 0.7071067811865476;

    /// The piece of an id the bake follows with a stepper under the sea, from a state — its state at the hit, or as a break left it — its gaps from there with more of the break's after its own (HullBreak.Gaps).
    /// C# defaults: more = null.
    pub fn new(
        piece_stepper: Shared<SinkStepper>,
        sea: Arc<SeaPhysics>,
        from: &FloodState,
        piece_id: i32,
        more: Option<&[f64]>,
    ) -> Self {
        todo!()
    }

    /// Takes what a parent — the piece it broke from — had announced, by name, as announced here too: a cell's first water and its being full, water first over a sill, the plunge, the bottom, a side's boats, the hull's creak. A break is no news of those.
    pub fn carry_news(&mut self, parent: &BakePiece) {
        todo!()
    }

    /// Whether it has ended: it is not stepped again.
    pub fn has_ended(&self) -> bool {
        todo!()
    }

    /// Its events, in the order they happen — its lurches' and failures' merged in once it has ended or the bake is over (Close).
    pub fn events(&self) -> &[sink_timeline::Event] {
        todo!()
    }

    /// How far under each ceiling and sill of its own a step lands on the water of a state stands, the stepper turned to its attitude: the water a cell still has room for, over its average surface — not a full cell's push, which stands over its ceiling —; the higher of an opening's two sides — the sea's, outside — under its sill; then more, the break's (HullBreak.Gaps).
    /// C# defaults: more = null.
    pub fn gaps_of(&self, at: &FloodState, more: Option<&[f64]>) -> Vec<f64> {
        todo!()
    }

    /// How high some water short of full leaves a cell, over its average surface at the attitude last turned to; under 0 past full.
    pub fn room(&self, cell: i32, water: f64) -> f64 {
        todo!()
    }

    /// The first ceiling or sill some gaps — its gaps after a step — carry the water past, not yet reached or landed on, as the share of the step that reaches it, then its index; infinity and -1 for none.
    pub fn first_crossing(&self, after: &[f64]) -> Vec2 {
        todo!()
    }

    /// The gap a crossing stood at, before the step.
    pub fn gap(&self, crossing: i32) -> f64 {
        todo!()
    }

    /// A step is landing on a crossing: none lands there again.
    pub fn land(&mut self, crossing: i32) {
        todo!()
    }

    /// Takes some gaps as where the water now stands from each ceiling and sill, and marks each it now stands clearly under: one it then reaches, it reached from below.
    pub fn note(&mut self, gaps: &[f64]) {
        todo!()
    }

    pub fn note_under(&mut self) {
        todo!()
    }

    /// Carries it to the next state, some seconds after its state, and keeps the events the step brought; whether it ended there.
    pub fn follow(&mut self, next: &FloodState, seconds: f64) -> bool {
        todo!()
    }

    /// It is over, by its end or the bake's: still capped and on the bottom, it is aground; its lurch under way ends, and its lurches' and failures' events join its own.
    pub fn close(&mut self) {
        todo!()
    }

    /// Adds an event, from the break, after every one at or before its second.
    pub fn add(&mut self, happened: &mut sink_timeline::Event) {
        todo!()
    }
}
