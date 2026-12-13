//! A seek restores the latest keyframe and steps on; 8 seats on the steamer keep ~600 kB a minute.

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

pub struct ReplayTimeline {
    pub file: ReplayFile,
    /// Holds C#'s `_sim` and `_sources`: a MatchSim has one owner (docs/sim-architecture.md).
    runner: MatchRunner,
    every: i32,
    /// By the tick they are the state at.
    keyframes: IndexMap<i32, Arc<Snapshot>>,
}

impl ReplayTimeline {
    /// `config` handed in so the caller can bake its sinking ahead; it must be the log's.
    pub fn new(replay: &ReplayFile, rules: Arc<ReplayRules>, config: Arc<MatchConfig>) -> Self {
        let every = SimMath::max_i32(1, rules.keyframe_every);
        let log = replay.log.as_ref().expect("a replay's log");
        assert!(
            log.first_tick == 0 && log.matches(&config),
            "a timeline of a playable replay, on its own match"
        );

        let sim = MatchSim::create(&config);
        let sources = replay.replay_sources();
        let runner = MatchRunner::new(sim, sources);
        let mut timeline = ReplayTimeline {
            file: replay.clone(),
            runner,
            every,
            keyframes: IndexMap::new(),
        };
        timeline.keep();
        timeline
    }

    /// The next to be stepped.
    pub fn tick(&self) -> i32 {
        self.runner.tick()
    }

    pub fn first_tick(&self) -> i32 {
        self.file.log.as_ref().expect("a replay's log").first_tick
    }

    /// After the log's last frame.
    pub fn last_tick(&self) -> i32 {
        self.file.log.as_ref().expect("a replay's log").last_tick() + 1
    }

    /// The log used up, or the match over: the sim steps no further, whatever frames remain.
    pub fn at_end(&self) -> bool {
        self.tick() >= self.last_tick() || self.runner.sim.is_over()
    }

    pub fn snapshot(&self) -> Arc<Snapshot> {
        Arc::clone(&self.runner.snapshot)
    }

    /// For what presentation reads beyond the snapshot: the schedule, the ship.
    pub fn sim(&self) -> &MatchSim {
        &self.runner.sim
    }

    /// A seek back makes another, so ask again after one.
    pub fn runner(&self) -> &MatchRunner {
        &self.runner
    }

    pub fn step(&mut self) -> Vec<SimEvent> {
        if self.at_end() {
            return Vec::new();
        }

        let events = self.runner.step();
        self.keep();
        events
    }

    /// From the keyframe at or before it or from here, whichever is nearer; events dropped.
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

    /// The first tick's when none later is.
    fn keyframe_before(&self, at: i32) -> i32 {
        let mut found = self.first_tick();
        for &kept in self.keyframes.keys() {
            if kept <= at && kept > found {
                found = kept;
            }
        }

        found
    }

    /// No deep copy as C# makes: the records are behind `Arc` and never change.
    fn keep(&mut self) {
        let at = self.tick();
        if (at - self.first_tick()) % self.every != 0 || self.keyframes.contains_key(&at) {
            return;
        }

        self.keyframes.insert(at, Arc::clone(&self.runner.snapshot));
    }
}
