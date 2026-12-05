//! The one physics of the sinking (§5b.1, D7, D13): state in, state out — a FloodState and a
//! step of simulated seconds give the next FloodState, from her structure, what the hit did to
//! it and the sea's constants. Only the bake calls it; nothing else moves water. SH26 builds
//! its flooding and heave: water moves between cells, and between a cell and the sea, through
//! every opening that is open, under water on both sides (an orifice), over a bottom edge (a
//! weir) or falling through a hole in a floor; each transfer is capped at what levels its two
//! sides, the openings swept in a fixed order that turns round every step, so nothing sloshes
//! (R22); a cell too stiff for the step — a full one, whose only surface is the thin one over
//! its ceiling, or one whose openings would empty or fill it many times over within it — has
//! its head solved for the step instead, one backward step of its level, so the push of the
//! water behind a chain of full cells passes straight through it whatever the step's length,
//! and where that solve does not close the cells go back to the capped sweep; the sea is an
//! account, so water is never made or lost, and no cell gives more than it holds. With the
//! attitude stage on (SH27) she heaves, pitches and rolls under her water's weight
//! (ShipMotion), each cell's water level with the world (TiltedBox) and every opening's corners
//! turned into world heights each step; without it she settles level to where her lift is her
//! weight, or goes down once no height of the sea holds her. She chooses her own step
//! (Advance). With the air stage on (SH29) a cell whose air is trapped (SinkAir) pushes back on
//! the water coming in by its pocket's pressure, and its head is always solved for the step, as
//! a stiff cell's is. With the failures stage on (SH31) what can give way is shut until it
//! does, and each step ends failing what it brought to a threshold (SinkFailures). Only +, −,
//! ×, ÷ and square roots on 64-bit floats run here (D4, R21). Ship-local metres, seconds;
//! heights along the world's up from her origin, as the sea's (Hydrostatics.Sea). The Godot
//! game's extension (SinkNative), every branch on it, _turn_natively and the boxes' following
//! of the turn (TiltedBox.Turning) are not here: this is the path they stood in for. The class
//! is open, as the Godot game's is, to the test that puts a solve of its own in SolveTogether's
//! place.
//!
//! Ported from the C# `Sinking/SinkStepper.cs`; bodies are `todo!()` until its work package
//! (docs/port-plan.md) fills them.

use crate::shared::Shared;
use crate::sinking::flood_state::FloodState;
use crate::sinking::flood_watch::FloodWatch;
use crate::sinking::hit_damage::HitDamage;
use crate::sinking::level_hull::LevelHull;
use crate::sinking::opening_flow::OpeningFlow;
use crate::sinking::sea_physics::SeaPhysics;
use crate::sinking::ship_fitting::ShipFitting;
use crate::sinking::ship_motion::ShipMotion;
use crate::sinking::ship_opening;
use crate::sinking::ship_structure::ShipStructure;
use crate::sinking::shipped_water::ShippedWater;
use crate::sinking::sink_air::SinkAir;
use crate::sinking::sink_failures::SinkFailures;
use crate::sinking::tilted_box::TiltedBox;
use crate::vec2i::Vec2i;
use std::sync::Arc;

/// The one physics of the sinking (§5b.1, D7, D13): state in, state out — a FloodState and a step of simulated seconds give the next FloodState, from her structure, what the hit did to it and the sea's constants. Only the bake calls it; nothing else moves water. SH26 builds its flooding and heave: water moves between cells, and between a cell and the sea, through every opening that is open, under water on both sides (an orifice), over a bottom edge (a weir) or falling through a hole in a floor; each transfer is capped at what levels its two sides, the openings swept in a fixed order that turns round every step, so nothing sloshes (R22); a cell too stiff for the step — a full one, whose only surface is the thin one over its ceiling, or one whose openings would empty or fill it many times over within it — has its head solved for the step instead, one backward step of its level, so the push of the water behind a chain of full cells passes straight through it whatever the step's length, and where that solve does not close the cells go back to the capped sweep; the sea is an account, so water is never made or lost, and no cell gives more than it holds. With the attitude stage on (SH27) she heaves, pitches and rolls under her water's weight (ShipMotion), each cell's water level with the world (TiltedBox) and every opening's corners turned into world heights each step; without it she settles level to where her lift is her weight, or goes down once no height of the sea holds her. She chooses her own step (Advance). With the air stage on (SH29) a cell whose air is trapped (SinkAir) pushes back on the water coming in by its pocket's pressure, and its head is always solved for the step, as a stiff cell's is. With the failures stage on (SH31) what can give way is shut until it does, and each step ends failing what it brought to a threshold (SinkFailures). Only +, −, ×, ÷ and square roots on 64-bit floats run here (D4, R21). Ship-local metres, seconds; heights along the world's up from her origin, as the sea's (Hydrostatics.Sea). The Godot game's extension (SinkNative), every branch on it, _turn_natively and the boxes' following of the turn (TiltedBox.Turning) are not here: this is the path they stood in for. The class is open, as the Godot game's is, to the test that puts a solve of its own in SolveTogether's place.
#[derive(Clone, Debug)]
pub struct SinkStepper {
    sea: Arc<SeaPhysics>,
    hull: Arc<LevelHull>,
    /// Her own weight as a volume of sea, the sea's height up her at rest with no water in her, and her waterplane there: what a hull going down drags through the water.
    own_volume: f64,
    rest: f64,
    plan: f64,
    /// Her motion, with the attitude stage on; null without it.
    motion: Option<Shared<ShipMotion>>,
    /// Per cell: its water at any attitude, and at the attitude last turned to its floor and ceiling — its lowest and highest corner — and how much water raises its level a metre, on average up it, while it has a surface.
    cell_names: Vec<String>,
    boxes: Vec<TiltedBox>,
    floor: Vec<f64>,
    ceiling: Vec<f64>,
    area: Vec<f64>,
    capacity: Vec<f64>,
    /// The rotation her cells and openings were last turned to.
    turned: Vec<f64>,
    /// Per opening water can pass, as SinkOpenings compiled them: its name and kind, its sides (a hole in a floor's first side is the one under it), whether it is a hole in a floor, its middle and its half extents along x, y and z, the area water passes through, and the seconds it takes to shut from the hit — 0 for one that stays as it is; and at the attitude last turned to, its bottom and top, and its width (a wall's: its area over its height) or area (a floor's).
    names: Vec<String>,
    kinds: Vec<i32>,
    first: Vec<i32>,
    second: Vec<i32>,
    in_floor: Vec<u8>,
    middle: Vec<f64>,
    half: Vec<f64>,
    flow_area: Vec<f64>,
    bottom: Vec<f64>,
    top: Vec<f64>,
    size: Vec<f64>,
    shut_time: Vec<f64>,
    /// Per cell, the openings that touch it, by index; and, within a step, 1 where it is a stiff cell whose head is held, as the sea's is, at the height solved for the step. And per cell every opening with it for a side, open or shut, by index: what Touch sorts each time an opening gives way.
    touching: Vec<Vec<i32>>,
    held: Vec<u8>,
    sided: Vec<Vec<i32>>,
    /// Her lifeboats, in her fittings' order (§5b.1, step 10 of the physics: fittings).
    lifeboats: Vec<ShipFitting>,
    /// Her cells' air (§5b.1, step 5 of the physics).
    air: Shared<SinkAir>,
    /// What the sea brings over her open wells' edges (ShippedWater).
    shipped: ShippedWater,
    /// Its watch (WatchedStepper, FloodWatch), handed every step it takes; `None` for a
    /// stepper not watched. C#'s WatchedStepper overrides Advance, Step, Release and Sweep to
    /// tell its watch; here the base methods tell it where there is one
    /// (docs/sim-architecture.md, "Virtual methods"). Pieces she breaks into share it.
    watch: Option<Shared<FloodWatch>>,
    /// The stepper's number to its watch, which keeps what it saw of each stepper by it
    /// (C# keys by the stepper object itself).
    watch_id: i32,
    /// The held cells of the step under way, as its sweep found them (WatchedStepper's own).
    held_cells: Vec<i32>,
    /// What gives way, with the failures stage on; and how far each opening's failure has opened it in the step begun (FloodState.Opened).
    failures: Option<Shared<SinkFailures>>,
    opened: Vec<f64>,
    /// Within a solve together (SolveTogether), per opening, twice — the flow at the heads the solve stands at, and at one nudged — what it passed, the two sides' heads it passed that at and the solve it was worked out in, and which of the two was asked last: a flow asked again in that solve at the same two heads, neither side sharing a pocket with another cell, is that flow to the last bit (Transfer); and the solve under way, or 0.
    flows: Vec<f64>,
    flow_from: Vec<f64>,
    flow_to: Vec<f64>,
    flow_solve: Vec<i32>,
    flow_last: Vec<u8>,
    solves: i32,
    solving: i32,
    /// What a solve together works in (Newton), kept from one to the next, each as long as the most cells held together has asked: the slopes, a row of them per held cell; the surpluses it stands at and those it tries; the values and the change the slopes are solved for in place (LinearSystem.Solve) and a place per column that solve works in; each held cell's head where the change is tried from; and per cell of hers its row, -1 for one not held. Nothing a solve finds is kept in them past it.
    slopes: Vec<f64>,
    surplus: Vec<f64>,
    tried: Vec<f64>,
    values: Vec<f64>,
    change: Vec<f64>,
    filled: Vec<i32>,
    started: Vec<f64>,
    rows: Vec<i32>,
    /// Within a solve together (Newton), per opening, what it passes at the heads the solve stands at, at the heads it tries, and with the one held cell whose slopes are measured nudged — each as the surpluses found it (Surplus) — and the pass of surpluses that last worked it out, and the pass under way: a flow both its sides ask in one pass is worked out once, and the slopes read the flows the surpluses found rather than asking again.
    at_standing: Vec<f64>,
    at_tried: Vec<f64>,
    at_nudged: Vec<f64>,
    flow_pass: Vec<i32>,
    pass: i32,
    /// In the step under way: each opening's share open (ShareOut) and the second it was worked out for; 1 for each cell whose water a pocket holds (SinkAir.Holding); and 1 for each cell whose push hangs on its own head alone (SinkAir.Alone).
    shares: Vec<f64>,
    shares_at: f64,
    holding: Vec<u8>,
    alone: Vec<u8>,
    g: f64,
    discharge: f64,
    /// What a step works in, kept from one to the next: the heads a held cell's openings pass at and the order the sweep takes the openings in (Sweep), and two cells' floors and ceilings as their common level is sought (Levelling).
    solved: Vec<f64>,
    order: Vec<i32>,
    breaks: Vec<f64>,
    /// The laws an opening passes water by.
    law: OpeningFlow,
}

impl SinkStepper {
    /// The other side of an opening to the sea or the sky: the water outside her.
    pub const OUTSIDE: i32 = -1;

    /// A cell is stiff (HoldStiff) when its wet openings, at the head across each but no more than StiffHead, would pass more in the step than StiffHead of its surface holds or than it has room for, and some opening has more than StillHead across it; or when it stands within the step's rise, at least OpeningFlow.LevelHead, of a sill it spills over, dry beyond, which the turning sweep would feed only every other step (#632). Metres.
    pub const STIFF_HEAD: f64 = 1.0;

    pub const STILL_HEAD: f64 = 5e-3;

    /// A held head is solved until the step's water on it is out by no more than SurplusTolerance m³ — a slip that stays in that cell's own water, never lost: cells held together by Newton's method in at most NewtonTries tries, each step halved at most Halvings times, slopes measured over Nudge metres; one alone by false position, to HeadTolerance metres in at most Tries tries, first Reach metres out where its slope cannot say how far.
    pub const SURPLUS_TOLERANCE: f64 = 1e-2;

    pub const NEWTON_TRIES: i32 = 25;

    pub const HALVINGS: i32 = 12;

    pub const NUDGE: f64 = 1e-7;

    pub const HEAD_TOLERANCE: f64 = 1e-9;

    pub const TRIES: i32 = 60;

    pub const REACH: f64 = 1e-3;

    /// How many times cells held together whose solve stalls are solved alone in turn.
    pub const IN_TURN: i32 = 20;

    /// The physics of a structure after a hit that did damage — its gash, the doors it jammed and the openings it found left open — under the sea's constants.
    pub fn new(
        structure: Arc<ShipStructure>,
        damage: Arc<HitDamage>,
        sea: Arc<SeaPhysics>,
    ) -> Self {
        todo!()
    }

    /// Her state at the hit: no water in her, level, the sea where she rests.
    pub fn start(&mut self) -> FloodState {
        todo!()
    }

    /// The state after a state once the physics has taken the step it chooses (§5b.1): the one the state says to try, no longer than she can take with her stability lost (ShipMotion.SteadyStep), halved and taken again while it turns or sinks her more than a step may (SeaPhysics: StepListDeg, StepTrimDeg, StepSink) — never under StepMin — and the next one to try longer by as much as the turn left room for, at most twice, never over StepMax.
    /// C# `virtual`: see docs/sim-architecture.md (virtual methods).
    pub fn advance(&mut self, state: &FloodState) -> FloodState {
        todo!()
    }

    /// How far the highest point of a state's hull stands over the sea, along the world's up: under it when negative.
    pub fn above(&self, state: &FloodState) -> f64 {
        todo!()
    }

    /// The state seconds of physics after a state.
    /// C# `virtual`: see docs/sim-architecture.md (virtual methods).
    pub fn step(&mut self, state: &FloodState, seconds: f64) -> FloodState {
        todo!()
    }

    /// Sweeps the openings of the next state, stepped seconds from a state, the sea at sea, in a fixed order turning round every step: each passes what it would at the heads standing, capped, its sides' heads following. Gives the heads it leaves.
    /// C# `virtual`: see docs/sim-architecture.md (virtual methods).
    pub fn sweep(
        &mut self,
        state: &FloodState,
        next: &mut FloodState,
        heads: &[f64],
        sea: f64,
        seconds: f64,
    ) -> Vec<f64> {
        todo!()
    }

    /// Gives a side — a cell, or the sea's account — an amount in m³ of a state's water, keeping its head in heads unless the step holds it.
    /// C# `virtual`: see docs/sim-architecture.md (virtual methods).
    pub fn give_to(&self, side: i32, amount: f64, state: &mut FloodState, heads: &mut [f64]) {
        todo!()
    }

    /// Lets go of a group, whose solve together did not close: each cell's head where its water stands, for the capped sweep to move — but a cell holding squeezed air, which the sweep would set chattering (R22), is solved alone in turn instead, the heads let go and solved before it standing. Only those: cells solved alone in turn level with one another each step, what one should have passed on left in its own water, past what its box holds.
    /// C# `virtual`: see docs/sim-architecture.md (virtual methods).
    pub fn release(
        &mut self,
        group: &[i32],
        state: &FloodState,
        heads: &mut [f64],
        sea: f64,
        seconds: f64,
    ) {
        todo!()
    }

    /// Solves the heads of the held cells together in heads — each, as in Balanced, where what the step of seconds passes into it is what lifts its water to that head — by Newton's method on all of them at once, the slopes measured by nudging each head, every step halved until it brings the largest surplus down: one held cell's head pins its neighbour's, so a pair joined wide under water moves as one, which solving them in turn would only creep towards. Where it stalls — a stiff group of full cells beside a squeezed pocket, its slopes lying — they creep: solved alone in turn up to InTurn times, then by Newton's method again from there (#632). Whether every surplus came within SurplusTolerance. A flow asked again at the same heads is not worked out again (Transfer).
    /// C# `virtual`: see docs/sim-architecture.md (virtual methods).
    pub fn solve_together(
        &mut self,
        held: &[i32],
        state: &FloodState,
        heads: &mut [f64],
        sea: f64,
        seconds: f64,
    ) -> bool {
        todo!()
    }

    /// How high the water of a cell holding water m³ stands: from its floor up while it has a surface; once it is full, over its ceiling as though it had a thin surface there of full_surface of its own (§5b.1), so the push of the water behind it passes on.
    pub fn head(&self, cell: i32, water: f64) -> f64 {
        todo!()
    }

    /// The water a cell holds with its head at a height, in m³.
    pub fn volume_at(&self, cell: i32, height: f64) -> f64 {
        todo!()
    }

    /// The sea's height up her at rest with no water in her, and the top of everything enclosed: wholly under once the sea stands over it.
    pub fn rest(&self) -> f64 {
        todo!()
    }

    pub fn top(&self) -> f64 {
        todo!()
    }

    pub fn cell_name(&self, cell: i32) -> String {
        todo!()
    }

    pub fn floor_of(&self, cell: i32) -> f64 {
        todo!()
    }

    pub fn ceiling_of(&self, cell: i32) -> f64 {
        todo!()
    }

    /// Every cell's floor, ceiling (FloorOf, CeilingOf) and capacity, and every opening's sill (SillOf), by index, at the attitude it stands turned to: what a loop over them all reads (SinkFailures, BakePiece.gaps_of).
    pub fn floors(&self) -> &[f64] {
        todo!()
    }

    pub fn ceilings(&self) -> &[f64] {
        todo!()
    }

    pub fn capacities(&self) -> &[f64] {
        todo!()
    }

    pub fn sills(&self) -> &[f64] {
        todo!()
    }

    /// The water a cell holds full, at any attitude, in m³.
    pub fn capacity_of(&self, cell: i32) -> f64 {
        todo!()
    }

    /// Every cell's pocket's pressure at a state, in metres of sea over nothing, or 0 for a cell holding none (SinkAir.Pressures).
    pub fn pressures(&mut self, state: &FloodState) -> Vec<f64> {
        todo!()
    }

    /// The highest top of a cell's openings at the attitude last turned to: once its water passes it, its air is trapped (SinkAir.HighestTop).
    pub fn highest_top(&self, cell: i32) -> f64 {
        todo!()
    }

    /// What gives way in her, or null without the failures stage.
    pub fn failures(&self) -> Option<Shared<SinkFailures>> {
        todo!()
    }

    /// Whether a state's hull rests on the bottom (Seabed); never without the attitude stage.
    pub fn grounded(&self, state: &FloodState) -> bool {
        todo!()
    }

    /// The physics second the last door the ship shuts is shut.
    pub fn last_door(&self) -> f64 {
        todo!()
    }

    /// Her lifeboats, in her fittings' order.
    pub fn lifeboats(&self) -> &[ShipFitting] {
        todo!()
    }

    /// The openings water can pass, in the order the stepper sweeps them, by name.
    pub fn opening_names(&self) -> &[String] {
        todo!()
    }

    pub fn opening_kind(&self, index: i32) -> ship_opening::OpeningKind {
        todo!()
    }

    /// An opening's two sides, each a cell or Outside, and its sill: its bottom's height at the attitude last turned to.
    pub fn opening_sides(&self, index: i32) -> Vec2i {
        todo!()
    }

    pub fn sill_of(&self, index: i32) -> f64 {
        todo!()
    }

    /// The water that passes an opening in seconds from since seconds after the hit, with the cells' heads heads and the sea at sea: positive from its first side to its second. A side whose air is trapped pushes as though its water stood higher by its pocket's pressure (SinkAir.Lift) — its water covers the opening, or its air would not be trapped. Solved over the step where the flow has a closed form with the two sides' surfaces held — under water on both sides, over a sill, falling through a floor — else the flow now times the step; and never more than levels the two sides, nor — from a held side into a cell not held — fills that cell past its box higher than they level as following, the sweep's heads, stands them. Within a solve together, a flow asked again at the same two heads is the one worked out the first time (_flows).
    /// C# defaults: following = null.
    /// C# `virtual`: see docs/sim-architecture.md (virtual methods).
    pub fn transfer(
        &mut self,
        index: i32,
        heads: &[f64],
        sea: f64,
        since: f64,
        seconds: f64,
        following: Option<&[f64]>,
    ) -> f64 {
        todo!()
    }
}
