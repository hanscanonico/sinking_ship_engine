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
//! Ported from the C# `ReplayTimeline.cs`.

use crate::match_config::MatchConfig;
use crate::match_runner::MatchRunner;
use crate::match_sim::MatchSim;
use crate::replay_file::ReplayFile;
use crate::replay_rules::ReplayRules;
use crate::sim_event::SimEvent;
use crate::sim_math::SimMath;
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
        let every = SimMath::max_i32(1, rules.keyframe_every);
        let log = replay.log.as_ref().expect("a replay's log");
        if log.first_tick != 0 || !log.matches(&config) {
            panic!("a timeline of a playable replay, on its own match");
        }

        let sim = MatchSim::create(&config);
        let sources = replay.replay_sources();
        let runner = MatchRunner::new(sim, sources);
        let mut timeline = ReplayTimeline {
            file: replay.clone(),
            config,
            runner,
            every,
            keyframes: IndexMap::new(),
        };
        timeline.keep();
        timeline
    }

    /// The sim's tick: the next to be stepped.
    pub fn tick(&self) -> i32 {
        self.runner.tick()
    }

    pub fn first_tick(&self) -> i32 {
        self.file.log.as_ref().expect("a replay's log").first_tick
    }

    /// The position after the last frame of the log: the end of the replay.
    pub fn last_tick(&self) -> i32 {
        self.file.log.as_ref().expect("a replay's log").last_tick() + 1
    }

    /// Whether there is nothing more to step: the log is used up, or the match ended before it was (the sim steps no further once over, whatever frames remain).
    pub fn at_end(&self) -> bool {
        self.tick() >= self.last_tick() || self.runner.sim.is_over()
    }

    pub fn snapshot(&self) -> Arc<Snapshot> {
        Arc::clone(&self.runner.snapshot)
    }

    /// The sim as it stands at Tick(), for what presentation reads of a match beyond its snapshot (the schedule, the ship).
    pub fn sim(&self) -> &MatchSim {
        &self.runner.sim
    }

    /// The one loop stepping the replay now: a seek back makes another (MatchRunner, D13), so whoever holds it asks again after one. Its sim is Sim(), the same object throughout.
    pub fn runner(&self) -> &MatchRunner {
        &self.runner
    }

    /// One tick on, from the log's frames; nothing, at the end.
    pub fn step(&mut self) -> Vec<SimEvent> {
        if self.at_end() {
            return Vec::new();
        }

        let events = self.runner.step();
        self.keep();
        events
    }

    /// To a target, clamped to the replay: back through the latest keyframe at or before it, or on from here — whichever is nearer — then step by step, those steps' events dropped.
    pub fn seek(&mut self, target: i32) {
        let to = SimMath::clamp_i32(target, self.first_tick(), self.last_tick());
        let from = self.keyframe_before(to);
        if to < self.tick() || from > self.tick() {
            let keyframe = Arc::clone(&self.keyframes[&from]);
            self.runner.sim.restore(&keyframe);
            self.runner.restart();
        }

        while self.tick() < to && !self.runner.sim.is_over() {
            self.runner.step();
            self.keep();
        }
    }

    /// The latest keyframe at or before a tick: the first tick's when none later is.
    fn keyframe_before(&self, at: i32) -> i32 {
        let mut found = self.first_tick();
        for &kept in self.keyframes.keys() {
            if kept <= at && kept > found {
                found = kept;
            }
        }

        found
    }

    /// Keeps the snapshot as it stands as a keyframe, on its beat and once. C# copies it deep
    /// first, since its records are mutable; here they are behind `Arc` and never change.
    fn keep(&mut self) {
        let at = self.tick();
        if (at - self.first_tick()) % self.every != 0 || self.keyframes.contains_key(&at) {
            return;
        }

        self.keyframes.insert(at, Arc::clone(&self.runner.snapshot));
    }
}
