//! The one loop: the game, the headless tool and the tests all step a match through here, one
//! frame per seat in seat order; the frames go to the log, the snapshot to the digest and sources.

use crate::input_frame::InputFrame;
use crate::input_log::InputLog;
use crate::input_source::InputSource;
use crate::match_sim::MatchSim;
use crate::sim_event::SimEvent;
use crate::snapshot_digest::{Checkpoint, SnapshotDigest};
use crate::snapshot_field::Snapshot;
use crate::spread::{InOrder, SeatSlot, Spread};
use std::sync::Arc;

/// The one loop. The scene, the headless tool, the tests and later the server all step a match through here: one frame per seat in seat order, the sim steps, the frames go to the log, the snapshot goes to the digest and to every source.
pub struct MatchRunner {
    pub sim: MatchSim,
    pub input_log: InputLog,
    pub digest: SnapshotDigest,
    /// The digest every CHECKPOINT_TICKS since the log's first tick, for a replay (ADR 0057).
    checkpoints: Vec<Checkpoint>,
    /// The latest snapshot — what presentation and bots read.
    pub snapshot: Arc<Snapshot>,
    seats: Vec<SeatSlot>,
    /// How the seats are asked and shown: in order unless a host spreads them (`set_spread`).
    spread: Arc<dyn Spread>,
}

impl MatchRunner {
    /// sources holds one source per seat, indexed by seat id.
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

    /// Starts this runner again where its sim now stands, as C#'s `new MatchRunner(sim,
    /// sources)` over the same sim and sources does (ReplayTimeline.Seek): a log and digest from
    /// here, the snapshot taken and shown anew.
    pub(crate) fn restart(&mut self) {
        self.input_log = InputLog::new(Some(&self.sim.config), self.sim.state.tick);
        self.snapshot = self.sim.snapshot();
        self.digest = SnapshotDigest::new();
        self.digest.add(&self.snapshot, self.sim.is_over());
        self.checkpoints.clear();
        self.show();
    }

    /// Has the seats asked for their frames and shown each snapshot by `spread`: side by side
    /// on a host's workers, say. The match plays the same whatever spreads it.
    pub fn set_spread(&mut self, spread: Arc<dyn Spread>) {
        self.spread = spread;
    }

    pub fn is_over(&self) -> bool {
        self.sim.is_over()
    }

    /// Whether the match has its result (`MatchSim::is_decided`); it may play on (ADR 0107).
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

    /// The digest's checkpoints so far, and where it stands now as the last: what a replay of
    /// the match keeps (ReplayFile::with_checkpoints).
    pub fn checkpoints(&self) -> Vec<Checkpoint> {
        let mut kept = self.checkpoints.clone();
        if kept.last().is_none_or(|last| last.tick != self.tick()) {
            kept.push(Checkpoint {
                tick: self.tick(),
                digest: self.digest.hex().to_string(),
            });
        }

        kept
    }

    /// Steps until the match ends or so many more ticks have run; returns every event, in order.
    pub fn run(&mut self, max_ticks: i32) -> Vec<SimEvent> {
        let mut events = Vec::new();
        let stop = self.sim.state.tick + max_ticks;
        while !self.sim.is_over() && self.sim.state.tick < stop {
            events.extend(self.step());
        }

        events
    }

    /// Shows every source the latest snapshot and the pose it stands in.
    fn show(&mut self) {
        let pose = self.sim.pose();
        let snapshot = &self.snapshot;
        self.spread.each(&mut self.seats, &|seat: &mut SeatSlot| {
            seat.source.observe(snapshot, &pose);
        });
    }
}
