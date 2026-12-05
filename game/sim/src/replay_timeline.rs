//! A replay played back a tick at a time, and sought to any tick of it (R2, #210): the match's
//! sim run again from its ReplayFile's log through the one loop (MatchRunner, D13). A position
//! is the sim's tick — the next to be stepped — from the log's first tick to one past its last,
//! the state after the last frame. Stepping forward keeps a keyframe — the sim's snapshot —
//! every keyframe_every ticks of ReplayRules, the first tick included. Seek() restores the
//! latest keyframe at or before its target (MatchSim.Restore, D5) and steps on to it, keeping
//! keyframes as it goes past the furthest kept; the events of those steps are dropped, since
//! presentation resyncs from the snapshot. Keyframes are bounded by the log: at 60 ticks
//! between them an 8-seat steamer match keeps one snapshot of about 20 kB every two seconds,
//! some 600 kB a minute of match, however often it is sought.
//!
//! Ported from the C# `ReplayTimeline.cs`; bodies are `todo!()` until its work package
//! (docs/port-plan.md) fills them.

use crate::match_config::MatchConfig;
use crate::match_runner::MatchRunner;
use crate::match_sim::MatchSim;
use crate::replay_file::ReplayFile;
use crate::replay_rules::ReplayRules;
use crate::sim_event::SimEvent;
use crate::snapshot_field::Snapshot;
use indexmap::IndexMap;
use std::sync::Arc;

/// A replay played back a tick at a time, and sought to any tick of it (R2, #210): the match's sim run again from its ReplayFile's log through the one loop (MatchRunner, D13). A position is the sim's tick — the next to be stepped — from the log's first tick to one past its last, the state after the last frame. Stepping forward keeps a keyframe — the sim's snapshot — every keyframe_every ticks of ReplayRules, the first tick included. Seek() restores the latest keyframe at or before its target (MatchSim.Restore, D5) and steps on to it, keeping keyframes as it goes past the furthest kept; the events of those steps are dropped, since presentation resyncs from the snapshot. Keyframes are bounded by the log: at 60 ticks between them an 8-seat steamer match keeps one snapshot of about 20 kB every two seconds, some 600 kB a minute of match, however often it is sought.
pub struct ReplayTimeline {
    pub file: ReplayFile,
    config: Arc<MatchConfig>,
    // C# `_sim`: the runner's (`runner.sim`): a MatchSim has one owner (docs/sim-architecture.md)
    // C# `_sources`: the runner's: its input sources move into each runner made
    runner: MatchRunner,
    every: i32,
    /// Keyframes by the tick they are the state at.
    keyframes: IndexMap<i32, Arc<Snapshot>>,
}

impl ReplayTimeline {
    /// A replay played under rules, on a config — the match its choices make (ReplayFile.Config), handed in so the caller can have its sinking baked ahead rather than here. A config the log was not played under is an error: the replay would not be the match (Playable()).
    pub fn new(replay: &ReplayFile, rules: Arc<ReplayRules>, config: Arc<MatchConfig>) -> Self {
        todo!()
    }

    /// The sim's tick: the next to be stepped.
    pub fn tick(&self) -> i32 {
        todo!()
    }

    pub fn first_tick(&self) -> i32 {
        todo!()
    }

    /// The position after the last frame of the log: the end of the replay.
    pub fn last_tick(&self) -> i32 {
        todo!()
    }

    /// Whether there is nothing more to step: the log is used up, or the match ended before it was (the sim steps no further once over, whatever frames remain).
    pub fn at_end(&self) -> bool {
        todo!()
    }

    pub fn snapshot(&self) -> Arc<Snapshot> {
        todo!()
    }

    /// The sim as it stands at Tick(), for what presentation reads of a match beyond its snapshot (the schedule, the ship).
    pub fn sim(&self) -> &MatchSim {
        todo!()
    }

    /// The one loop stepping the replay now: a seek back makes another (MatchRunner, D13), so whoever holds it asks again after one. Its sim is Sim(), the same object throughout.
    pub fn runner(&self) -> &MatchRunner {
        todo!()
    }

    /// One tick on, from the log's frames; nothing, at the end.
    pub fn step(&mut self) -> Vec<SimEvent> {
        todo!()
    }

    /// To a target, clamped to the replay: back through the latest keyframe at or before it, or on from here — whichever is nearer — then step by step, those steps' events dropped.
    pub fn seek(&mut self, target: i32) {
        todo!()
    }
}
