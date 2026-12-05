//! The ship as bots find their way about her at the attitude of the moment (§5b.3, D10, SH32):
//! a walk graph of the floors of the frame the match stands in — her own layout's on her decks;
//! on any other face, the faces turned up then (Faces) — built the first time a bot stands in
//! that frame, and asked of the frame's own Surfaces. Her faces are square to her axes, so the
//! floors of the moment change only as the frame does: the graph is rebuilt then, and when a
//! watertight door's leaf moves in the pose a bot reads (D10) — not every tick, and not
//! between. "Down" is the pose's, read in that frame (Faces.Framed). Once she has broken (SH33)
//! each piece of her (Pieces) has its own graphs, of its own floors alone, so no way a bot
//! finds crosses between two pieces: what a bot stands on is a footing — a piece and a frame
//! (Footing). Shared by the bots of one match, as the walk graph is: each answers only for the
//! pose it is handed.
//!
//! Ported from the C# `Ai/BotFloors.cs`; bodies are `todo!()` until its work package
//! (docs/port-plan.md) fills them.

use crate::ai::walk_graph::WalkGraph;
use crate::brawl_rules::BrawlRules;
use crate::faces::Faces;
use crate::match_config::MatchConfig;
use crate::pieces::Pieces;
use crate::prop_state::PropState;
use crate::shared::Shared;
use crate::ship_pose::ShipPose;
use crate::snapshot_field::Snapshot;
use crate::surfaces::Surfaces;
use crate::vec3::Vec3;
use indexmap::IndexMap;
use indexmap::IndexSet;
use std::sync::Arc;

/// The railings a snapshot has broken and its crates (FactsOf), and the arrays of the snapshot they were worked out from.
#[derive(Clone, Debug)]
pub struct Facts {
    pub broken: Vec<i32>,
    pub props: Vec<PropState>,
    railing_hp: Vec<f64>,
    props_of: Vec<Arc<Snapshot>>,
}

impl Facts {
    /// A snapshot's, its crates each made from its entry — or, the very entry an earlier snapshot had, the crate the earlier made of it: a laid saloon at rest is made once. Its list of them is made as long as they are at once: a liner has hundreds, and a snapshot's are worked out every tick.
    /// C# defaults: earlier = null.
    pub fn new(seen: Arc<Snapshot>, earlier: Option<Facts>) -> Self {
        todo!()
    }

    /// Whether these are a snapshot's: worked out from its own railing and crate arrays.
    pub fn of(&self, seen: &Snapshot) -> bool {
        todo!()
    }
}

/// What a footing was last honoured with (Honour).
struct Honoured {
    pub surfaces: Shared<Surfaces>,
    pub pose: Arc<ShipPose>,
    pub facts: Facts,
}

/// The ship as bots find their way about her at the attitude of the moment (§5b.3, D10, SH32): a walk graph of the floors of the frame the match stands in — her own layout's on her decks; on any other face, the faces turned up then (Faces) — built the first time a bot stands in that frame, and asked of the frame's own Surfaces. Her faces are square to her axes, so the floors of the moment change only as the frame does: the graph is rebuilt then, and when a watertight door's leaf moves in the pose a bot reads (D10) — not every tick, and not between. "Down" is the pose's, read in that frame (Faces.Framed). Once she has broken (SH33) each piece of her (Pieces) has its own graphs, of its own floors alone, so no way a bot finds crosses between two pieces: what a bot stands on is a footing — a piece and a frame (Footing). Shared by the bots of one match, as the walk graph is: each answers only for the pose it is handed.
pub struct BotFloors {
    deck: Shared<WalkGraph>,
    config: Arc<MatchConfig>,
    rules: Arc<BrawlRules>,
    faces: Shared<Faces>,
    pieces: Option<Shared<Pieces>>,
    graphs: IndexMap<i32, Shared<WalkGraph>>,
    /// The pieces whose faces were asked for: those a ShapeWarmer built ahead taken.
    claimed: IndexSet<i32>,
    /// Per snapshot tick, what FactsOf worked out from it.
    facts: IndexMap<i32, Facts>,
    /// How many snapshots' facts are kept: one for every tick from the newest a bot reading these floors reads to the oldest the slowest of them does (ReadsBack).
    kept: i32,
    /// The facts last worked out, whose crates the next may share (Facts).
    newest: Option<Facts>,
    /// Per footing honoured on its decks, its Surfaces, the pose and the facts it was last honoured with: honoured again with the same, it is left as it stands — the bots of one reaction read one snapshot, and a laid saloon is stood once for them all.
    honoured: IndexMap<i32, Honoured>,
    worked_out: i32,
    /// The snapshot and the pose seats were last carried into a piece's space under (SeenFrom), and per piece what that made: worked out once for every bot reading that snapshot on that piece, as its facts are.
    seen_of: Option<Arc<Snapshot>>,
    seen_under: Option<Arc<ShipPose>>,
    seen_from: IndexMap<i32, Arc<Snapshot>>,
}

impl BotFloors {
    /// The floors of a config's ship, her decks' walk graph deck.
    pub fn new(deck: Shared<WalkGraph>, config: Arc<MatchConfig>) -> Self {
        todo!()
    }

    /// A bot reads these floors so many ticks back (BotProfile.ReactionTicks): enough snapshots' facts are kept that each is worked out once however its readings by bots of every delay interleave.
    pub fn reads_back(&mut self, ticks: i32) {
        todo!()
    }

    /// How many times a snapshot's broken railings and crates were worked out (FactsOf).
    pub fn facts_worked_out(&self) -> i32 {
        todo!()
    }

    /// The footing of a body on a piece of her (Pieces) standing in the frame up (Faces.Up): the one number Graph, Honour and Framed read. On the whole ship it is the frame.
    pub fn footing(piece: i32, up: i32) -> i32 {
        todo!()
    }

    /// The walk graph of a footing (Footing), over its frame's Surfaces with the watertight doors' leaves where a pose has them (Faces.Surfaces) — the pose a bot reads, not the sinking's own; without one, as last built.
    /// C# defaults: pose = null.
    pub fn graph(&mut self, at: i32, pose: Option<&Arc<ShipPose>>) -> Shared<WalkGraph> {
        todo!()
    }

    /// Stands a footing's Surfaces as a player sees them in a snapshot, under a pose read in its frame: on its piece's decks with the railings the snapshot has broken and its crates; the faces it turns up have neither (Faces), whatever a snapshot jumped onto one still holds (MatchJump).
    pub fn honour(&mut self, at: i32, pose: &Arc<ShipPose>, seen: &Snapshot) {
        todo!()
    }

    /// The railings a snapshot has broken and its crates, worked out once for every bot reading that snapshot: its tick names it, and its own railing and crate arrays, which every perceived copy of it shares (BotView), tell it from another snapshot of the same tick. The oldest tick kept gives way to a new one: bots read ticks forward, so it is the one none reads again. Read only, both ways: every bot is handed the same facts, and a snapshot's railing_hp and props must not be edited in place once read.
    pub fn facts_of(&mut self, seen: &Snapshot) -> Facts {
        todo!()
    }

    /// A snapshot with every seat's points in a piece's space under a pose (Pieces.SeenFrom), worked out once for every bot that reads that snapshot under that pose on that piece: the same snapshot, the same pose and the same piece carry every seat the same way. Read only, as the snapshot is.
    pub fn seen_from(
        &mut self,
        snapshot: &Snapshot,
        piece: i32,
        pose: &Arc<ShipPose>,
    ) -> Arc<Snapshot> {
        todo!()
    }

    /// A pose — the whole ship's — as a footing reads it: its piece's, in its frame (Faces.Framed).
    pub fn framed(&mut self, pose: &Arc<ShipPose>, at: i32) -> Arc<ShipPose> {
        todo!()
    }

    /// Her decks' Surfaces, ship space's — or a piece's, its space's: what a bot's eyes ask whom they see.
    /// C# defaults: piece = 0.
    pub fn surfaces(&mut self, piece: i32) -> Shared<Surfaces> {
        todo!()
    }

    /// The share of a standing body's height a body with its feet at a point on a piece stands at, her decks its floors (BrawlRules.HeightAt): under 1 for a crawler, whose eyes are as much lower.
    /// C# defaults: piece = 0.
    pub fn height_share(&mut self, feet: Vec3, piece: i32) -> f64 {
        todo!()
    }
}
