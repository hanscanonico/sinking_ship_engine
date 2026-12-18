//! Where a watched replay stood, kept as it is stepped, for its seeks (ADR 0202).

use std::sync::{Arc, Mutex};

use shell::knockout_feed::FeedLine;
use sim::match_stats::MatchStats;
use sim::snapshot_digest::SnapshotDigest;
use sim::snapshot_field::Snapshot;

/// Ticks between two kept: five seconds.
pub const EVERY: i32 = 5 * sim::ticks::Ticks::RATE;

/// Shared by the replay shown and the one a seek makes in its place.
pub type Remembered = Arc<Mutex<ReplayMemory>>;

#[derive(Clone)]
pub struct Kept {
    pub tick: i32,
    pub stood: Arc<Snapshot>,
    pub digest: SnapshotDigest,
    pub stats: MatchStats,
    pub feed: Vec<FeedLine>,
}

#[derive(Default)]
pub struct ReplayMemory {
    /// By tick.
    kept: Vec<Kept>,
}

impl ReplayMemory {
    pub fn wants(&self, tick: i32) -> bool {
        tick > 0 && tick % EVERY == 0 && self.at(tick).is_err()
    }

    fn at(&self, tick: i32) -> Result<usize, usize> {
        self.kept.binary_search_by_key(&tick, |kept| kept.tick)
    }

    /// The first kept at a tick stays: every replay of a match stands the same there.
    pub fn keep(&mut self, kept: Kept) {
        if let Err(at) = self.at(kept.tick) {
            self.kept.insert(at, kept);
        }
    }

    /// The latest at or before `tick`.
    pub fn before(&self, tick: i32) -> Option<&Kept> {
        let past = self.kept.partition_point(|kept| kept.tick <= tick);
        past.checked_sub(1).map(|at| &self.kept[at])
    }
}

impl std::fmt::Debug for ReplayMemory {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} moments kept", self.kept.len())
    }
}
