//! Whose eyes the view is in (D13, the single picker): the local seat's while it is dry; once
//! it is out, the best-placed dry seat's by MatchStats, until Q / E or the d-pad cycles to
//! another, which it keeps until that one is out too. Who is dry is the snapshot's to say (D5).
//! A watcher's (no local seat, -1) has no eyes of its own: it starts in the best-placed dry
//! seat's and keeps to whichever seat it is in — never jumping to another as the standings
//! change — until that one is out, or Q / E moves it.
//!
//! Ported from the C# `SpectateOrder.cs`; bodies are `todo!()` until its work package
//! (docs/port-plan.md) fills them.

use crate::match_stats::MatchStats;
use crate::shared::Shared;
use crate::snapshot_field::Snapshot;

/// Whose eyes the view is in (D13, the single picker): the local seat's while it is dry; once it is out, the best-placed dry seat's by MatchStats, until Q / E or the d-pad cycles to another, which it keeps until that one is out too. Who is dry is the snapshot's to say (D5). A watcher's (no local seat, -1) has no eyes of its own: it starts in the best-placed dry seat's and keeps to whichever seat it is in — never jumping to another as the standings change — until that one is out, or Q / E moves it.
#[derive(Clone, Debug)]
pub struct SpectateOrder {
    local: i32,
    stats: Shared<MatchStats>,
    /// The seat cycled to, or -1 to follow the best-placed.
    picked: i32,
    /// Whose eyes were last chosen, held once nobody is dry.
    following: i32,
}

impl SpectateOrder {
    pub fn new(local_seat: i32, stats: Shared<MatchStats>) -> Self {
        todo!()
    }

    /// The seat whose eyes to look through in a snapshot.
    pub fn target(&mut self, snapshot: &Snapshot) -> i32 {
        todo!()
    }

    /// Moves to the next dry seat by seat id (step 1) or the previous (-1); nothing while the local seat is still dry.
    pub fn cycle(&mut self, snapshot: &Snapshot, step: i32) {
        todo!()
    }

    /// The seat a step on from a seat round every one of so many seats, out or not: a replay's cycling (R5), where the snapshot keeps every seat where it ended and any pair of eyes may be looked through.
    pub fn every(seat: i32, step: i32, count: i32) -> i32 {
        todo!()
    }
}
