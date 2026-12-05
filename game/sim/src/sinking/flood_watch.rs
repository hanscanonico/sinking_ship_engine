//! The flooding's invariants (§5b.1, #619), checked at every step a WatchedStepper takes: it
//! reads each step, never moves water, so a bake watched is the bake unwatched, step for step.
//! Each breach is counted per invariant, with the worst and where it stood, for a test to
//! assert and a probe to print — a step's once a step begins from where it came to, its own
//! otherwise counted as tried and not kept (Tried): CONSERVED — each cell's change is what
//! passed its openings (FloodState.Moved, signed from an opening's first side to its second),
//! what came over its edges (ShippedWater) and what its pumps lifted out, and her water adds up
//! to the sea's account, to Tolerance of the cell's capacity (of all of them, for her total);
//! DOWNHILL — every opening that moved water moved it from the side whose push stood higher at
//! the step's start: its head, a held pocket's pressure counted (SinkAir.Lift), the sea's for
//! the sea, water over a hole in a floor standing no lower than the hole — or at its end, its
//! head then: a step passes water on down a chain, the sweep's heads following and a held
//! cell's solved for the step's end, so a side the step fills from higher up passes on what
//! rises over the other within it (PassedOn counts those); and the openings are swept in turn,
//! so a side that gave more away through others in the step may stand lower than its neighbour
//! for the ones after (Swept counts those). The breaches of a step a bake took outside
//! SinkStepper.Advance, cut to land on a level or to keep pace with another piece, are counted
//! apart (DOWNHILL_CUT); and every breach of either through an opening of a cell held stiff
//! whose solve together did not close, let go to the sweep (SinkStepper.Release), is counted
//! again (RELEASED, #632); CAPACITY — no cell holds more than its box and the thin surface over
//! its ceiling up to the highest push about at the step's start (full_surface), nor less than
//! nothing; FED — a cell's water rises only where something higher feeds it — an opening from a
//! side standing over it, at the step's start or its end, as DOWNHILL reads them — or a wave
//! over its edges; BOYLE — a pocket's air, as the pressure its cells' heads give it (SinkAir)
//! times the room their water leaves it, at the atmosphere's pressure, falls only by its leak:
//! it neither gains nor, while all its cells stay trapped, loses more — but a pocket its cells
//! leave no more room than pocket_least, which SinkAir works out at that room at least and lets
//! go once under it, the model's floor (Squeezed counts those); one whose air leaks under
//! pocket_least, which SinkAir counts gone (LetGo); and one whose room grows past pocket_least
//! from under it, its air read again past what the floor's push left unread (Floored). Only the
//! steps a stepper takes are checked: a bake's carrying water into the pieces she breaks into
//! is not a step.
//!
//! Ported from the C# `Sinking/FloodWatch.cs`; bodies are `todo!()` until its work package
//! (docs/port-plan.md) fills them.

use crate::shared::Shared;
use crate::sinking::flood_state::FloodState;
use crate::sinking::shipped_water::ShippedWater;
use crate::sinking::sink_air::SinkAir;
use crate::sinking::sink_stepper::SinkStepper;
use crate::sinking::tilted_box::TiltedBox;
use indexmap::IndexMap;

/// C# `FloodWatch.Law`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Default)]
pub enum Law {
    #[default]
    Conserved = 0,
    Downhill = 1,
    DownhillCut = 2,
    Capacity = 3,
    Fed = 4,
    Boyle = 5,
    Released = 6,
}

impl Law {
    /// How many values it has (C#'s `...Count` beside an enum).
    pub const COUNT: i32 = 7;

    /// The value of a number, as C#'s cast from `int` (a loader's `ReadEnum`, a snapshot's field).
    pub fn from_i32(value: i32) -> Option<Law> {
        match value {
            0 => Some(Law::Conserved),
            1 => Some(Law::Downhill),
            2 => Some(Law::DownhillCut),
            3 => Some(Law::Capacity),
            4 => Some(Law::Fed),
            5 => Some(Law::Boyle),
            6 => Some(Law::Released),
            _ => None,
        }
    }
}

/// One breach a step found: its law, its size and its words.
#[derive(Clone, Debug)]
struct Breach {
    pub law: Law,
    pub size: f64,
    pub words: String,
}

impl Breach {
    pub fn new(law: Law, size: f64, words: &str) -> Self {
        todo!()
    }
}

/// The flooding's invariants (§5b.1, #619), checked at every step a WatchedStepper takes: it reads each step, never moves water, so a bake watched is the bake unwatched, step for step. Each breach is counted per invariant, with the worst and where it stood, for a test to assert and a probe to print — a step's once a step begins from where it came to, its own otherwise counted as tried and not kept (Tried): CONSERVED — each cell's change is what passed its openings (FloodState.Moved, signed from an opening's first side to its second), what came over its edges (ShippedWater) and what its pumps lifted out, and her water adds up to the sea's account, to Tolerance of the cell's capacity (of all of them, for her total); DOWNHILL — every opening that moved water moved it from the side whose push stood higher at the step's start: its head, a held pocket's pressure counted (SinkAir.Lift), the sea's for the sea, water over a hole in a floor standing no lower than the hole — or at its end, its head then: a step passes water on down a chain, the sweep's heads following and a held cell's solved for the step's end, so a side the step fills from higher up passes on what rises over the other within it (PassedOn counts those); and the openings are swept in turn, so a side that gave more away through others in the step may stand lower than its neighbour for the ones after (Swept counts those). The breaches of a step a bake took outside SinkStepper.Advance, cut to land on a level or to keep pace with another piece, are counted apart (DOWNHILL_CUT); and every breach of either through an opening of a cell held stiff whose solve together did not close, let go to the sweep (SinkStepper.Release), is counted again (RELEASED, #632); CAPACITY — no cell holds more than its box and the thin surface over its ceiling up to the highest push about at the step's start (full_surface), nor less than nothing; FED — a cell's water rises only where something higher feeds it — an opening from a side standing over it, at the step's start or its end, as DOWNHILL reads them — or a wave over its edges; BOYLE — a pocket's air, as the pressure its cells' heads give it (SinkAir) times the room their water leaves it, at the atmosphere's pressure, falls only by its leak: it neither gains nor, while all its cells stay trapped, loses more — but a pocket its cells leave no more room than pocket_least, which SinkAir works out at that room at least and lets go once under it, the model's floor (Squeezed counts those); one whose air leaks under pocket_least, which SinkAir counts gone (LetGo); and one whose room grows past pocket_least from under it, its air read again past what the floor's push left unread (Floored). Only the steps a stepper takes are checked: a bake's carrying water into the pieces she breaks into is not a step.
#[derive(Clone, Debug)]
pub struct FloodWatch {
    /// Whether the step under way is one SinkStepper.Advance chose, and the cells it let go (SinkStepper.Release): WatchedStepper sets both.
    pub advancing: bool,
    pub released: Vec<i32>,
    /// Steps watched, and of them the ones taken outside advance; and the flows that ran against the step's start but with its end (DOWNHILL).
    pub steps: i32,
    pub cut_steps: i32,
    pub passed_on: i32,
    /// The flows against both that ran into a side the sweep had drawn down first (DOWNHILL).
    pub swept: i32,
    /// Pockets squeezed into less room than pocket_least, their air let go; pockets leaked under pocket_least, let go; and pockets whose room grew past pocket_least from under it, the air its floor left unread read again (BOYLE).
    pub squeezed: i32,
    pub let_go: i32,
    pub floored: i32,
    /// Per law: breaches, the worst one's size and the words of the first KeptCount and the worst.
    pub counts: Vec<i32>,
    pub worst: Vec<f64>,
    pub worst_said: Vec<String>,
    pub said: Vec<Vec<String>>,
    /// Per law, breaches by what breached it — an opening, a cell, a pocket's first cell — in the order each was first found.
    pub tallies: Vec<Vec<(String, i32)>>,
    /// Per law, breaches in steps tried and not kept: a step SinkStepper.Advance halved, or a landing's guess the bake guessed again (they never become her state).
    pub tried: Vec<i32>,
    /// Per stepper watched, by its number (SinkStepper's watch id, Enlist: C# keys by the stepper itself), by the state each of its steps since it last began one came to, the breaches that step found; and the last state it came to. In the order each stepper, and each state, was first seen.
    pending_order: Vec<i32>,
    pending: IndexMap<i32, Vec<(FloodState, Vec<Breach>)>>,
    last_of: IndexMap<i32, FloodState>,
    /// How many steppers it has given a number (Enlist).
    enlisted: i32,
    /// Of the step begun (Begun): per opening, each side's push at its start — its head, or the sea's, and its pocket's lift; per cell, its ceiling then; the highest push about; per pocket by its first cell, its air before the leak and as its pressure times its room reads it; and what Mark() noted of the cells' water since.
    push: Vec<f64>,
    lift: Vec<f64>,
    ceilings: Vec<f64>,
    highest: f64,
    crests: Vec<f64>,
    pockets: Vec<i32>,
    air_after_leak: Vec<f64>,
    boyle: Vec<f64>,
    /// Per pocket begun, by its first cell, the free air its push leaves unread where its cells' heads leave it less room than pocket_least (FloorHides).
    hidden: Vec<f64>,
    marks: Vec<Vec<f64>>,
    least: f64,
    atmosphere: f64,
    /// The stepper's own: per opening, 1 for a hole in a floor; per cell, its water at any attitude.
    in_floor: Vec<u8>,
    boxes: Vec<TiltedBox>,
    /// The last step watched: its stepper's number, the state it came to and its openings' shares. What the C# asks of that stepper later (Report) is asked of the stepper the caller hands in.
    last_stepper: Option<i32>,
    last: Option<FloodState>,
    last_shares: Vec<f64>,
    /// The breaches the step under way has found; per cell, 1 where it is held or beside a held cell, and the water the step's solves may slip (Tolerance).
    step_breaches: Vec<Breach>,
    near: Vec<u8>,
    step_slip: f64,
}

impl FloodWatch {
    /// A number for a stepper it is to watch, its own among those this watch has seen.
    pub fn enlist(&mut self) -> i32 {
        self.enlisted += 1;
        self.enlisted - 1
    }

    /// A breach this small, as a share of the cell's capacity (of a pocket's air), is the floats' rounding. A held cell's head is solved only until the step's water on it is out by SinkStepper.SurplusTolerance, a slip the sweep passes on: in a step holding cells, water no more than that tolerance times their number, moved through an opening of a held cell or of one beside it, risen in such a cell or held past its box — on a full cell, whose thin surface is a hundredth of its plan, centimetres of head, more with a pocket's push — is that slip, not judged.
    pub const TOLERANCE: f64 = 1e-6;

    /// The water an opening may pass, in m³, under which its way is not judged.
    pub const SLIGHT: f64 = 1e-9;

    /// How many breaches of each law are kept word for word.
    pub const KEPT_COUNT: i32 = 8;

    pub const NAMES: &'static [&str] = &[
        "conserved",
        "downhill",
        "downhill_cut",
        "capacity",
        "fed",
        "boyle",
        "released",
    ];

    pub fn new() -> Self {
        todo!()
    }

    /// The step from a state begun by a stepper, turned to it, its air begun and its wells shipped; its openings in a floor and its cells' boxes.
    pub fn begun(
        &mut self,
        stepper: &SinkStepper,
        air: &mut SinkAir,
        shipped: &ShippedWater,
        in_floor: &[u8],
        boxes: &[TiltedBox],
        state: &FloodState,
    ) {
        todo!()
    }

    /// Notes the cells' water as the step stands: before its wells take the sea's, after, and before her pumps lift theirs out.
    pub fn mark(&mut self, water: &[f64]) {
        todo!()
    }

    /// Checks the step of some seconds a stepper took from a state to the next, turned to it, holding some cells, each opening open by its share.
    pub fn stepped(
        &mut self,
        stepper: &SinkStepper,
        state: &FloodState,
        next: &FloodState,
        seconds: f64,
        held: &[i32],
        shares: &[f64],
    ) {
        todo!()
    }

    /// Words for every law: one line each, its breaches, its worst and where.
    pub fn report(&mut self, prefix: &str) -> Vec<String> {
        todo!()
    }

    /// At rest, the last step watched: every cell joined to the sea through openings open and wet — the sea, or a cell standing at it, over the sill — its air free, standing within some metres of the sea. One line: those that do not, the worst first.
    pub fn at_rest(&self, keep: f64) -> Vec<String> {
        todo!()
    }

    /// Every breach of a law in words: the first KeptCount and the worst.
    pub fn breaches(&mut self, law: Law) -> Vec<String> {
        todo!()
    }

    /// Settles every stepper's last step as kept: the state it ended at.
    pub fn close(&mut self) {
        todo!()
    }
}
