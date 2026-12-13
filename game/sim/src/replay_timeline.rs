//! A seek restores the latest keyframe and steps on; 8 seats on the steamer keep ~600 kB a minute.

use crate::match_config::MatchConfig;
use crate::match_runner::MatchRunner;
use crate::match_setup::Warm;
use crate::match_sim::MatchSim;
use crate::replay_file::ReplayFile;
use crate::replay_rules::ReplayRules;
use crate::replayed::{Replay, ReplayedMatch};
use crate::sim_event::SimEvent;
use crate::sim_math::SimMath;
use crate::snapshot_field::Snapshot;
use std::sync::Arc;

pub struct ReplayTimeline {
    pub file: ReplayFile,
    /// Holds C#'s `_sim`, `_sources` and keyframes: a MatchSim has one owner (ADR 0136).
    replayed: ReplayedMatch,
}

impl ReplayTimeline {
    /// `config` handed in so the caller can bake its sinking ahead; it must be the log's.
    pub fn new(replay: &ReplayFile, rules: Arc<ReplayRules>, config: Arc<MatchConfig>) -> Self {
        let log = replay.log.as_ref().expect("a replay's log");
        assert!(
            log.first_tick == 0 && log.matches(&config),
            "a timeline of a playable replay, on its own match"
        );

        let (mut replayed, _) = Replay::of(replay.clone(), config, "").play(Warm::Cold);
        replayed.keyframes_every(SimMath::max_i32(1, rules.keyframe_every));
        ReplayTimeline {
            file: replay.clone(),
            replayed,
        }
    }

    /// The next to be stepped.
    pub fn tick(&self) -> i32 {
        self.replayed.tick()
    }

    pub fn first_tick(&self) -> i32 {
        self.file.log.as_ref().expect("a replay's log").first_tick
    }

    /// After the log's last frame.
    pub fn last_tick(&self) -> i32 {
        self.replayed.end()
    }

    /// The log used up, or the match over: the sim steps no further, whatever frames remain.
    pub fn at_end(&self) -> bool {
        self.replayed.done()
    }

    pub fn snapshot(&self) -> Arc<Snapshot> {
        Arc::clone(&self.replayed.runner().snapshot)
    }

    /// For what presentation reads beyond the snapshot: the schedule, the ship.
    pub fn sim(&self) -> &MatchSim {
        self.replayed.sim()
    }

    pub fn runner(&self) -> &MatchRunner {
        self.replayed.runner()
    }

    pub fn step(&mut self) -> Vec<SimEvent> {
        self.replayed.step().events
    }

    /// From the keyframe at or before it or from here, whichever is nearer; events dropped.
    pub fn seek(&mut self, target: i32) {
        self.replayed.seek(target);
    }
}
