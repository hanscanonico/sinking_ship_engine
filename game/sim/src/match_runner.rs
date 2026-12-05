//! The one loop (D13). The scene, the headless tool, the tests and later the server all step a
//! match through here: one frame per seat in seat order, the sim steps, the frames go to the
//! log, the snapshot goes to the digest and to every source.
//!
//! Ported from the C# `MatchRunner.cs`; bodies are `todo!()` until its work package
//! (docs/port-plan.md) fills them.

use crate::input_log::InputLog;
use crate::input_source::InputSource;
use crate::match_sim::MatchSim;
use crate::sim_event::SimEvent;
use crate::snapshot_digest::SnapshotDigest;
use crate::snapshot_field::Snapshot;
use std::sync::Arc;

/// The one loop (D13). The scene, the headless tool, the tests and later the server all step a match through here: one frame per seat in seat order, the sim steps, the frames go to the log, the snapshot goes to the digest and to every source.
pub struct MatchRunner {
    pub sim: MatchSim,
    pub input_log: InputLog,
    pub digest: SnapshotDigest,
    /// The latest snapshot — what presentation and bots read.
    pub snapshot: Arc<Snapshot>,
    sources: Vec<Box<dyn InputSource>>,
}

impl MatchRunner {
    /// sources holds one source per seat, indexed by seat id.
    pub fn new(match_sim: &MatchSim, sources: Vec<Box<dyn InputSource>>) -> Self {
        todo!()
    }

    pub fn is_over(&self) -> bool {
        todo!()
    }

    pub fn tick(&self) -> i32 {
        todo!()
    }

    pub fn step(&mut self) -> Vec<SimEvent> {
        todo!()
    }

    /// Steps until the match ends or so many more ticks have run; returns every event, in order.
    pub fn run(&mut self, max_ticks: i32) -> Vec<SimEvent> {
        todo!()
    }
}
