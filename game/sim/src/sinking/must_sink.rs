//! Every match's hit sinks her (§5b.1, your answer to Q18): the hit a match plays is chosen
//! before it starts, all from the sinking stream in a fixed order. Draw a hit — the gash, then
//! the doors that jam and the openings left open, and after the first hit's, once, the sea's
//! wave height where the scenario has waves; throw it out at once when the quick check finds
//! her afloat with dry deck to spare and stable; bake the one that passes — no further than the
//! scenario's bound (sinks_within) — and draw again while the bake leaves her afloat; at most
//! quick_redraws thrown out and bakes baked. Then a fixed fallback, drawing nothing: the last
//! hit made heavier rung by rung — twice as wide and one cell longer each, fore and aft in turn
//! — until the quick check says she founders, baked once; and last her sure hit, with every
//! door and porthole shut. This chooses where she is struck and never what happens after: every
//! draw comes before the accepted bake (D4), so the sinking stays a pure function of (ship,
//! scenario, seed). An explicit hit bypasses it: baked as given (Given()), in a still sea, it
//! may leave her afloat.
//!
//! Ported from the C# `Sinking/MustSink.cs`; bodies are `todo!()` until its work package
//! (docs/port-plan.md) fills them.

use crate::shared::Shared;
use crate::sim_rng::SimRng;
use crate::sink_scenario::SinkScenario;
use crate::sinking::hit_bands::HitBands;
use crate::sinking::hit_damage::HitDamage;
use crate::sinking::iceberg_hit::IcebergHit;
use crate::sinking::level_hull::LevelHull;
use crate::sinking::sea_physics::SeaPhysics;
use crate::sinking::ship_motion::ShipMotion;
use crate::sinking::ship_structure::ShipStructure;
use crate::sinking::sink_bake::SinkBake;
use crate::sinking::sink_timeline;
use crate::sinking::sink_timeline::SinkTimeline;
use std::sync::Arc;

/// Where a timeline's origin (SinkTimeline.Origin) keeps each count of its Choice, and the hit's moment, start and width and the sea's wave height, each as a 64-bit float's bits — a still sea's origin ends at the width, so it reads as it did before there were waves.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Default)]
pub enum Origin {
    #[default]
    Draws = 0,
    Thrown = 1,
    Bakes = 2,
    Rung = 3,
    Sure = 4,
    Moment = 5,
    Start = 6,
    Width = 7,
    WaveHeight = 8,
}

impl Origin {
    /// How many values it has (C#'s `...Count` beside an enum).
    pub const COUNT: i32 = 9;

    /// The value of a number, as C#'s cast from `int` (a loader's `ReadEnum`, a snapshot's field).
    pub fn from_i32(value: i32) -> Option<Origin> {
        match value {
            0 => Some(Origin::Draws),
            1 => Some(Origin::Thrown),
            2 => Some(Origin::Bakes),
            3 => Some(Origin::Rung),
            4 => Some(Origin::Sure),
            5 => Some(Origin::Moment),
            6 => Some(Origin::Start),
            7 => Some(Origin::Width),
            8 => Some(Origin::WaveHeight),
            _ => None,
        }
    }
}

/// What was chosen, and how it was come by.
#[derive(Clone, Debug)]
pub struct Choice {
    pub hit: Option<Arc<IcebergHit>>,
    pub damage: Option<Arc<HitDamage>>,
    pub timeline: Option<Arc<SinkTimeline>>,
    /// Hits drawn, those the quick check threw out, and bakes made, the accepted one's among them.
    pub draws: i32,
    pub thrown: i32,
    pub bakes: i32,
    /// The fallback's rung that was baked, 0 for none; and whether the sure hit was.
    pub rung: i32,
    pub sure: bool,
    /// Whether it came baked from the host (Replay): drawn again here, never baked.
    pub received: bool,
}

/// Where the rule's next bake comes from: a given hit, draws, the fallback's rungs, the sure hit; or none is left.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Default)]
enum Source {
    #[default]
    Given = 0,
    Drawing = 1,
    Rungs = 2,
    Sure = 3,
    Out = 4,
}

impl Source {
    /// How many values it has (C#'s `...Count` beside an enum).
    pub const COUNT: i32 = 5;

    /// The value of a number, as C#'s cast from `int` (a loader's `ReadEnum`, a snapshot's field).
    pub fn from_i32(value: i32) -> Option<Source> {
        match value {
            0 => Some(Source::Given),
            1 => Some(Source::Drawing),
            2 => Some(Source::Rungs),
            3 => Some(Source::Sure),
            4 => Some(Source::Out),
            _ => None,
        }
    }
}

/// The must-sink rule's bakes, one after another or side by side (R20). The rule bakes hits in a fixed order: draw a hit; throw it out when the quick check finds her afloat; bake the one that passes, and draw again while the bake leaves her afloat, within quick_redraws and bakes; then the fallback's rungs, the first the quick check founders on baked; then the sure hit, with every door and porthole shut. An explicit hit is baked once, as given. It takes the first of its bakes that is played. How a bake ends never changes what the rule draws, only whether it draws again: so each of its bakes is made before the one before it has ended (Next), as the rule makes it were every bake before it to leave her afloat, run to its end wherever its caller runs it — on a worker, beside the others — and weighed in the rule's order once it is handed back (Baked). Work() runs them one after another, as many of their steps as it is given, so a scene can spread the rule across frames, and Choose() runs it straight through. Every way, the same draws, the same bakes and the same choice, to the bit: a bake is a pure function of its hit, and its bakes share only what none of them changes. The rule itself is asked of one thread at a time.
#[derive(Clone, Debug)]
pub struct Choosing {
    structure: Arc<ShipStructure>,
    scenario: Arc<SinkScenario>,
    stream: Option<SimRng>,
    sea: Arc<SeaPhysics>,
    bands: Arc<HitBands>,
    hull: Arc<LevelHull>,
    motion: Option<Shared<ShipMotion>>,
    source: Source,
    /// The rule as it stands were every bake made so far to leave her afloat: the hits drawn, those the quick check threw out and those baked; the last drawn and its damage, which the fallback makes heavier and the sure hit takes its moment from; the fallback's rung and the hit it has made of it; whether a rung was baked.
    draws: i32,
    thrown: i32,
    baked: i32,
    last_hit: Option<Arc<IcebergHit>>,
    last_damage: Option<Arc<HitDamage>>,
    rung: i32,
    weighted: Option<Arc<IcebergHit>>,
    rung_baked: bool,
    /// The sea's wave height, drawn after the first hit's draws: every hit's damage is struck in it.
    wave_height: f64,
    /// Its bakes made so far, in its order, and how many of them it has weighed; whether one handed back is one it takes, so that none after it is made; the one Work() runs; what it chose, once it has.
    bakes: Vec<Bake>,
    weighed: i32,
    taking: bool,
    working: Option<Bake>,
    chosen: Option<Arc<Choice>>,
    /// The steps its bakes have taken so far: Work's, and those of the bakes handed back.
    steps: i64,
}

impl Choosing {
    /// The rule for a structure under a scenario, drawing from the sinking stream — none for an explicit hit — with the sea's physics.
    pub fn new(
        structure: Arc<ShipStructure>,
        scenario: Arc<SinkScenario>,
        sink_stream: Option<SimRng>,
        sea: Arc<SeaPhysics>,
    ) -> Self {
        todo!()
    }

    /// Goes on for up to so many of its bakes' steps, one bake after another — first any made before and not handed back, from where it was left; whether it is done.
    pub fn work(&mut self, steps: i64) -> bool {
        todo!()
    }

    pub fn is_done(&self) -> bool {
        todo!()
    }

    /// The steps its bakes have taken so far.
    pub fn steps(&self) -> i64 {
        todo!()
    }

    /// What it chose, once done; null before.
    pub fn choice(&self) -> Option<Arc<Choice>> {
        todo!()
    }

    /// The rule's next bake, to be run to its end and handed back (Baked): the next hit it bakes were every bake before it to leave her afloat. Null once it has chosen, once a bake handed back is one it takes — it never takes one after that —, or once its last bake is made.
    pub fn next(&mut self) -> Option<Bake> {
        todo!()
    }

    /// A bake Next() made, run to its end, handed back in any order: weighed once every bake before it has been — the first played, or the last, chosen. One not over is left for Work() to run on from where it stands.
    pub fn baked(&mut self, bake: &Bake) {
        todo!()
    }
}

/// One of the must-sink rule's bakes (Choosing.Next): a hit's sinking, made at its first step and run to its end wherever its caller runs it — a slice of steps at a time, on one thread at a time —, and what the rule chooses if it takes it.
#[derive(Clone, Debug)]
pub struct Bake {
    structure: Arc<ShipStructure>,
    sea: Arc<SeaPhysics>,
    cap: f64,
    bake: Option<SinkBake>,
    /// What the rule chooses if it takes this bake: its hit, its damage, how it came by them.
    pub(crate) choice: Arc<Choice>,
    /// Whether the rule takes it whatever it leaves: the sure hit, or a given one.
    pub(crate) last: bool,
    /// Whether it is back with the rule, run to its end — handed back (Choosing.Baked) or ended under Work() —, and whether the rule takes it if every bake before it leaves her afloat: played, or the last.
    pub(crate) back: bool,
    pub(crate) taken: bool,
}

impl Bake {
    pub fn new(
        structure: Arc<ShipStructure>,
        sea: Arc<SeaPhysics>,
        cap: f64,
        choice: Arc<Choice>,
        last: bool,
    ) -> Self {
        todo!()
    }

    /// Runs it on by up to so many steps, made at the first; whether it is over.
    pub fn run(&mut self, steps: i64) -> bool {
        todo!()
    }

    pub fn is_done(&self) -> bool {
        todo!()
    }

    /// The steps it has taken so far.
    pub fn steps(&self) -> i32 {
        todo!()
    }

    /// How it ended: to be asked once it has.
    pub fn end(&self) -> sink_timeline::TimelineEnd {
        todo!()
    }

    /// Its timeline, compacted: to be asked once it has ended.
    pub fn timeline(&self) -> Arc<SinkTimeline> {
        todo!()
    }

    /// Lets its states go: the rule needs nothing more of a bake that left her afloat.
    pub fn drop(&mut self) {
        todo!()
    }
}

/// One way water can pass (Ways): its two sides, its least and greatest corners, the depth of water over its foot it passes under, and whether it is a leak.
#[derive(Clone, Debug)]
struct Way {
    pub first: i32,
    pub second: i32,
    pub corners: Vec<f64>,
    pub under: f64,
    pub leak: bool,
}

impl Way {
    pub fn new(first: i32, second: i32, corners: &[f64], under: f64, leak: bool) -> Self {
        todo!()
    }
}

/// Every match's hit sinks her (§5b.1, your answer to Q18): the hit a match plays is chosen before it starts, all from the sinking stream in a fixed order. Draw a hit — the gash, then the doors that jam and the openings left open, and after the first hit's, once, the sea's wave height where the scenario has waves; throw it out at once when the quick check finds her afloat with dry deck to spare and stable; bake the one that passes — no further than the scenario's bound (sinks_within) — and draw again while the bake leaves her afloat; at most quick_redraws thrown out and bakes baked. Then a fixed fallback, drawing nothing: the last hit made heavier rung by rung — twice as wide and one cell longer each, fore and aft in turn — until the quick check says she founders, baked once; and last her sure hit, with every door and porthole shut. This chooses where she is struck and never what happens after: every draw comes before the accepted bake (D4), so the sinking stays a pure function of (ship, scenario, seed). An explicit hit bypasses it: baked as given (Given()), in a still sea, it may leave her afloat.
pub struct MustSink;

impl MustSink {
    /// The hit a structure's match under a scenario plays, drawn from the sinking stream, with the sea's physics: Choosing run straight through.
    pub fn choose(
        structure: &Arc<ShipStructure>,
        scenario: &Arc<SinkScenario>,
        sink_stream: &SimRng,
        sea: &Arc<SeaPhysics>,
    ) -> Arc<Choice> {
        todo!()
    }

    /// Whether a match plays a bake that ends some way: she is gone within the cap, or — a coast scenario's wreck — rests on the bottom with part of her dry, where the match goes on until one seat is left (Q21). Afloat — upright, or upside down on air still leaking at the cap — it draws again.
    pub fn played(end: sink_timeline::TimelineEnd) -> bool {
        todo!()
    }

    /// A scenario's explicit hit on a structure, baked as given under the sea: past the rule, so it may leave her afloat.
    pub fn given(
        structure: &Arc<ShipStructure>,
        scenario: &Arc<SinkScenario>,
        sea: &Arc<SeaPhysics>,
    ) -> Arc<Choice> {
        todo!()
    }

    /// The Choice a timeline — baked by the host, with its origin — was baked from, drawn again here from the sinking stream as the host drew it, but never baked or quick-checked: the hits it drew, then the fallback's rungs or the sure hit as the origin says, the doors and openings with them — an explicit hit as given, its bake counted as the origin counts it. Null when the hit drawn is not the one the origin names: a client that cannot draw the host's hit does not play its timeline (D4, D11).
    pub fn replay(
        structure: &Arc<ShipStructure>,
        scenario: &Arc<SinkScenario>,
        sink_stream: &SimRng,
        timeline: &Arc<SinkTimeline>,
    ) -> Option<Arc<Choice>> {
        todo!()
    }

    /// A choice's counts, its hit's moment, start and width and its sea's wave height, as a timeline's origin keeps them.
    pub fn origin_of(choice: &Arc<Choice>) -> Vec<i64> {
        todo!()
    }

    /// The quick check (§5b.1), without the bake: whether, with every cell the gash opens flooded to the sea and then each cell that would overflow from those in turn — over the bottom of any opening left open, from a flooded cell or the sea — she founders: no level of the sea holds her, or she floats with less than some spare of dry main deck, or unstable (GM, less what her loose water costs, not above 0). With the attitude stage on she floats trimmed and listed by where that water sits — the trim and list her lift's stiffness (ShipMotion) gives the turn the water puts on her, to first order — and each opening and her deck's corners are judged at that attitude. With the failures stage on (SH31) a shut door, hatch, porthole or window that can fail, and every panel of her watertight walls, passes water once it stands under a share of the least head it leaks or gives way at (SinkFailures), as the physics would let it through. A leak — a limber hole, a hold's side wall — floods its cell over hours where the rest floods in minutes: the water spreads first by every other way, then by the leaks too, and she is judged at every state it passes through — listed toward her gash while the far side waits on its leak, as much as at the end. Only a hit she floats on, stable, with deck to spare at every one of them is ever thrown out: the bake would leave her afloat too.
    /// C# defaults: motion = null.
    pub fn founders(
        structure: &Arc<ShipStructure>,
        damage: &Arc<HitDamage>,
        hull: &Arc<LevelHull>,
        sea: &Arc<SeaPhysics>,
        spare: f64,
        failing: f64,
        motion: Option<&ShipMotion>,
    ) -> bool {
        todo!()
    }

    /// A hit one rung heavier (§5b.1): twice its equivalent width, and run on over the next cell along her past one end — forward on an odd rung, aft on an even one, and the other way once that end is at her hit zone's — so that the rungs spread the gash out from where it struck.
    pub fn heavier(
        hit: &Arc<IcebergHit>,
        structure: &Arc<ShipStructure>,
        rung: i32,
    ) -> Arc<IcebergHit> {
        todo!()
    }
}
