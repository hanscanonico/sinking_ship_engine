//! The one loop: the game, the headless tool and the tests all step a match through here.

use crate::input_frame::InputFrame;
use crate::input_log::InputLog;
use crate::input_source::InputSource;
use crate::match_sim::MatchSim;
use crate::sim_event::SimEvent;
use crate::snapshot_digest::{Checkpoint, SnapshotDigest};
use crate::snapshot_field::Snapshot;
use crate::spread::{InOrder, SeatSlot, Spread};
use std::sync::Arc;

pub struct MatchRunner {
    pub sim: MatchSim,
    pub input_log: InputLog,
    pub digest: SnapshotDigest,
    /// Every CHECKPOINT_TICKS since the log's first tick, for a replay (ADR 0057).
    checkpoints: Vec<Checkpoint>,
    pub snapshot: Arc<Snapshot>,
    seats: Vec<SeatSlot>,
    spread: Arc<dyn Spread>,
}

impl MatchRunner {
    /// A source per seat, by seat.
    pub fn new(match_sim: MatchSim, sources: Vec<Box<dyn InputSource>>) -> Self {
        assert!(
            sources.len() as i32 == match_sim.config.seats,
            "one input source per seat"
        );

        let mut sim = match_sim;
        let input_log = InputLog::new(Some(&sim.config), sim.state.tick);
        let snapshot = sim.snapshot();
        let mut digest = SnapshotDigest::new();
        digest.add(&snapshot, sim.is_over());
        let mut runner = MatchRunner {
            sim,
            input_log,
            digest,
            checkpoints: Vec::new(),
            snapshot,
            seats: sources.into_iter().map(SeatSlot::new).collect(),
            spread: Arc::new(InOrder),
        };
        runner.show();
        runner
    }

    /// At a state it stepped through, the digest as it stood there (C# restarts it: ADR 0136).
    pub(crate) fn resume(&mut self, at: &Snapshot, digest: SnapshotDigest) {
        self.sim.restore(at);
        self.input_log = InputLog::new(Some(&self.sim.config), self.sim.state.tick);
        self.snapshot = self.sim.snapshot();
        self.digest = digest;
        self.checkpoints.clear();
        self.show();
    }

    /// Side by side on a host's workers, say; the match plays the same whatever spreads it.
    pub fn set_spread(&mut self, spread: Arc<dyn Spread>) {
        self.spread = spread;
    }

    pub fn is_over(&self) -> bool {
        self.sim.is_over()
    }

    /// It may play on after (ADR 0107).
    pub fn is_decided(&self) -> bool {
        self.sim.is_decided()
    }

    pub fn tick(&self) -> i32 {
        self.sim.state.tick
    }

    pub fn step(&mut self) -> Vec<SimEvent> {
        if self.sim.is_over() {
            return Vec::new();
        }

        let tick_now = self.sim.state.tick;
        self.spread.each(&mut self.seats, &|seat: &mut SeatSlot| {
            seat.frame = seat.source.next_frame(tick_now);
        });
        let frames: Vec<Option<InputFrame>> = self
            .seats
            .iter_mut()
            .map(|seat| seat.frame.take())
            .collect();

        self.input_log.record(tick_now, &frames);
        let events = self.sim.step(&frames);
        self.snapshot = self.sim.snapshot();
        self.digest.add(&self.snapshot, self.sim.is_over());
        if self.sim.state.tick % SnapshotDigest::CHECKPOINT_TICKS == 0 {
            self.checkpoints.push(Checkpoint {
                tick: self.sim.state.tick,
                digest: self.digest.hex().to_string(),
            });
        }

        self.show();
        events
    }

    /// Where the digest stands now as the last (ReplayFile::with_checkpoints).
    pub fn checkpoints(&self) -> Vec<Checkpoint> {
        let mut kept = self.checkpoints.clone();
        if kept.last().is_none_or(|last| last.tick != self.tick()) {
            kept.push(self.stood());
        }

        kept
    }

    /// Where the digest stands now: what its log alone is held to (`ReplayedMatch::of_log`).
    pub fn stood(&self) -> Checkpoint {
        Checkpoint {
            tick: self.tick(),
            digest: self.digest.hex().to_string(),
        }
    }

    pub fn run(&mut self, max_ticks: i32) -> Vec<SimEvent> {
        let mut events = Vec::new();
        let stop = self.sim.state.tick + max_ticks;
        while !self.sim.is_over() && self.sim.state.tick < stop {
            events.extend(self.step());
        }

        events
    }

    fn show(&mut self) {
        let pose = self.sim.pose();
        let snapshot = &self.snapshot;
        self.spread.each(&mut self.seats, &|seat: &mut SeatSlot| {
            seat.source.observe(snapshot, &pose);
        });
    }
}
