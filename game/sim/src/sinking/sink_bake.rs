//! The bake (§5b.1, §5b.4, D7): SinkStepper run once from the hit, over every piece of her hull
//! (BakePiece) — one, or from SH33 the two or three she breaks into (HullBreak) — each step as
//! long as the physics chooses (SinkStepper.Advance; the shortest any piece chooses, every
//! piece stepped by it) but cut short to land where a cell's water reaches its ceiling, the
//! sill of an opening it spills over or — with the air stage on — the top of the last opening
//! its air had, so those events stand at their own seconds and a pocket traps the air it had
//! then — and, with the failures stage on, where anything reaches the threshold it gives way at
//! (SinkFailures), and where her hull reaches a threshold of its breaking, so each happens at
//! its own second too; to the end — every piece gone, wholly under and going down or on the
//! bottom, or the water stopped coming in and it lies still, upright or aground — or the bake's
//! cap, which finds a piece aground where it rests on the bottom. Every state and every event,
//! a lurch and a funnel's fall with their warnings, how she broke and the worst her bending
//! came to go into the timeline it makes (SinkTimeline). It runs a slice at a time — Run()
//! takes the steps it is allowed — so a scene can spread it across frames (R20): a bake run in
//! slices is the bake run straight through, step for step, and the stepper stays state in,
//! state out.
//!
//! Ported from the C# `Sinking/SinkBake.cs`; bodies are `todo!()` until its work package
//! (docs/port-plan.md) fills them.

use crate::shared::Shared;
use crate::sinking::bake_piece::BakePiece;
use crate::sinking::hit_damage::HitDamage;
use crate::sinking::hull_break::HullBreak;
use crate::sinking::sea_physics::SeaPhysics;
use crate::sinking::ship_fitting::ShipFitting;
use crate::sinking::ship_structure::ShipStructure;
use crate::sinking::sink_stepper::SinkStepper;
use crate::sinking::sink_timeline;
use crate::sinking::sink_timeline::SinkTimeline;
use std::sync::Arc;

/// The kept numbers per leaf: seas, rotations, heads, waters and pockets, and her lights.
#[derive(Clone, Debug)]
struct Leafed {
    pub numbers: Vec<Vec<f64>>,
    pub lits: Vec<u8>,
}

/// The bake (§5b.1, §5b.4, D7): SinkStepper run once from the hit, over every piece of her hull (BakePiece) — one, or from SH33 the two or three she breaks into (HullBreak) — each step as long as the physics chooses (SinkStepper.Advance; the shortest any piece chooses, every piece stepped by it) but cut short to land where a cell's water reaches its ceiling, the sill of an opening it spills over or — with the air stage on — the top of the last opening its air had, so those events stand at their own seconds and a pocket traps the air it had then — and, with the failures stage on, where anything reaches the threshold it gives way at (SinkFailures), and where her hull reaches a threshold of its breaking, so each happens at its own second too; to the end — every piece gone, wholly under and going down or on the bottom, or the water stopped coming in and it lies still, upright or aground — or the bake's cap, which finds a piece aground where it rests on the bottom. Every state and every event, a lurch and a funnel's fall with their warnings, how she broke and the worst her bending came to go into the timeline it makes (SinkTimeline). It runs a slice at a time — Run() takes the steps it is allowed — so a scene can spread it across frames (R20): a bake run in slices is the bake run straight through, step for step, and the stepper stays state in, state out.
#[derive(Clone, Debug)]
pub struct SinkBake {
    sea: Arc<SeaPhysics>,
    cap: f64,
    breaking: Option<HullBreak>,
    done: bool,
    end: sink_timeline::TimelineEnd,
    gone_at: f64,
    seconds: f64,
    /// Every piece of her the bake has followed, the whole ship first, each one a break made after the piece it broke from (SinkTimeline.Spans): where along her it runs, from then to, the piece it broke from — -1 for the whole ship — and the second it did.
    pieces: Vec<BakePiece>,
    spans: Vec<f64>,
    parents: Vec<i32>,
    born: Vec<f64>,
    /// The pieces she is in now, aft to fore.
    alive: Vec<i32>,
    /// Every state, the hit's first: its physics second and the pieces she was in then, and per piece of those, in their order, the sea up it, its rotation (nine numbers), and every cell's head, water, pocket's pressure (SinkStepper.Pressures) and what lights it (FloodState.Lit).
    times: Vec<f64>,
    alive_of: Vec<Vec<i32>>,
    seas: Vec<f64>,
    rotations: Vec<f64>,
    heads: Vec<f64>,
    waters: Vec<f64>,
    pockets: Vec<f64>,
    lits: Vec<u8>,
    /// Every state's water in her, in m³: every cell of every piece she was in then, each counted once (SinkTimeline.Sunk). Read, never written, outside the bake.
    pub water_held: Vec<f64>,
    /// The openings the whole ship's stepper moves water through, in its order, by name; and per state, per one of them, the m³ that passed it in the step that led there, either way — every piece's own opening of that name together, once she broke (FloodState.Moved; SinkTimeline.Flows). A field, as WaterHeld is.
    pub passages: Vec<String>,
    pub passed: Vec<f64>,
    /// The same per piece of her that never broke (Leaves), once the bake is over and she broke: made from the above, each state's numbers for a piece being those of the piece it was part of then.
    leafed: Option<Leafed>,
    /// Per piece, worked out once, where each of its openings is in Passages — -1 for one the whole ship has not, a wall torn at a break.
    passage_of: Vec<Vec<i32>>,
    timeline: Option<Arc<SinkTimeline>>,
}

impl SinkBake {
    /// A level this close to a ceiling or a sill, in metres, has reached it: the timeline's millimetre. A landing its first guess misses is guessed again, by false position, at most LandTries times in all, once per ceiling or sill.
    pub const REACHED: f64 = 1e-3;

    pub const LAND_TRIES: i32 = 4;

    /// Every step there is: what Run takes to run straight through.
    pub const EVERY_STEP: i64 = 1 << 62;

    /// The bake of a stepper under the sea, to the cap's physics seconds, her hull breaking as a breaking says — never, without it.
    /// C# defaults: breaking = null.
    pub fn new(
        stepper: Shared<SinkStepper>,
        sea: Arc<SeaPhysics>,
        cap: f64,
        breaking: Option<HullBreak>,
    ) -> Self {
        todo!()
    }

    /// The bake of the hit that did some damage to a structure under the sea, to the cap's physics seconds: her stepper, and her breaking where she can break.
    pub fn of(
        structure: &Arc<ShipStructure>,
        damage: &Arc<HitDamage>,
        sea: &Arc<SeaPhysics>,
        cap: f64,
    ) -> SinkBake {
        todo!()
    }

    /// Takes up to so many more steps; whether the bake is over.
    pub fn run(&mut self, steps: i64) -> bool {
        todo!()
    }

    pub fn is_done(&self) -> bool {
        todo!()
    }

    /// The steps taken so far, and the physics second reached.
    pub fn steps(&self) -> i32 {
        todo!()
    }

    pub fn seconds(&self) -> f64 {
        todo!()
    }

    /// The timeline once the bake is over, compacted (SinkTimeline): run straight through when it is not yet.
    pub fn timeline(&mut self) -> Arc<SinkTimeline> {
        todo!()
    }

    /// The same bake with every state kept: what the compaction is held to.
    pub fn uncompacted(&mut self) -> Arc<SinkTimeline> {
        todo!()
    }

    /// What the bake kept, for SinkTimeline to make itself from, per piece that never broke (Leaves): every state's second; and per state, per leaf, the sea up it and its rotation, then per cell of every leaf in turn its head, water, pocket and light; and how many cells the leaves have, all together.
    pub fn times(&self) -> &[f64] {
        todo!()
    }

    pub fn seas(&mut self) -> Vec<f64> {
        todo!()
    }

    pub fn rotations(&mut self) -> Vec<f64> {
        todo!()
    }

    pub fn heads(&mut self) -> Vec<f64> {
        todo!()
    }

    pub fn waters(&mut self) -> Vec<f64> {
        todo!()
    }

    pub fn pockets(&mut self) -> Vec<f64> {
        todo!()
    }

    pub fn lits(&mut self) -> Vec<u8> {
        todo!()
    }

    pub fn cells(&self) -> i32 {
        todo!()
    }

    /// Where each piece runs along her, from then to (SinkTimeline.Spans); the piece each broke from; the second each did; and the pieces that never broke, in that order.
    pub fn spans(&self) -> &[f64] {
        todo!()
    }

    pub fn parents(&self) -> &[i32] {
        todo!()
    }

    pub fn born(&self) -> &[f64] {
        todo!()
    }

    pub fn leaves(&self) -> Vec<i32> {
        todo!()
    }

    /// How many cells a leaf has.
    pub fn cells_of(&self, leaf: i32) -> i32 {
        todo!()
    }

    /// Its events, every piece's, in the order they happen — where two fall on the same second, the earlier piece's first; how it ends and when she was wholly under, -1 for never; where the sea stands up her at rest with no water in her.
    pub fn events(&self) -> Vec<sink_timeline::Event> {
        todo!()
    }

    pub fn end(&self) -> sink_timeline::TimelineEnd {
        todo!()
    }

    pub fn gone_at(&self) -> f64 {
        todo!()
    }

    pub fn rest(&self) -> f64 {
        todo!()
    }

    /// The worst her bending came to in any piece, a share of its strength — positive hogging — and where along her (FloodState.Bending): 0 where nobody measured it.
    pub fn bending(&self) -> f64 {
        todo!()
    }

    pub fn bending_x(&self) -> f64 {
        todo!()
    }

    /// How high some water short of full leaves the whole ship's cell, over its average surface at the attitude last turned to; under 0 past full.
    pub fn room(&self, cell: i32, water: f64) -> f64 {
        todo!()
    }

    /// Whether a boat's side stands high past its list limit under a rotation: its list's sine, read off her rotation — her up's reach athwartships — past the limit's, the boat's side up; or she is past her beam ends either way.
    pub fn boats_useless(rotation: &[f64], boat: &ShipFitting) -> bool {
        todo!()
    }

    /// Two lists of events, each in the order they happen, as one: where two fall on the same second, the first's first.
    pub fn merged(
        first: &[sink_timeline::Event],
        second: &[sink_timeline::Event],
    ) -> Vec<sink_timeline::Event> {
        todo!()
    }
}
