//! Whose eyes the view is in: the local seat's while it is dry; once out, the best-placed dry
//! seat's, kept until that one is out too or Q / E cycles. A watcher (no local seat, -1) starts
//! in the best-placed dry seat's and never jumps as the standings change.

use crate::match_stats::MatchStats;
use crate::shared::Shared;
use crate::sim_math::SimMath;
use crate::snapshot_field::field;
use crate::snapshot_field::Snapshot;

/// Whose eyes the view is in, for a local seat or a watcher.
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
        SpectateOrder {
            local: local_seat,
            stats,
            picked: -1,
            following: local_seat,
        }
    }

    /// The seat whose eyes to look through in a snapshot.
    pub fn target(&mut self, snapshot: &Snapshot) -> i32 {
        let dry = Self::dry(snapshot);
        if dry.contains(&self.local) {
            self.following = self.local;
        } else if dry.contains(&self.picked) {
            self.following = self.picked;
        } else {
            self.picked = -1;
            if !dry.is_empty() {
                self.following = self.stats.borrow().best_of(&dry);

                // A watcher keeps to the seat it was put in, as if it had picked it.
                if self.local < 0 {
                    self.picked = self.following;
                }
            }
        }

        self.following
    }

    /// Moves to the next dry seat by seat id (step 1) or the previous (-1); nothing while the local seat is still dry.
    pub fn cycle(&mut self, snapshot: &Snapshot, step: i32) {
        let dry = Self::dry(snapshot);
        if dry.is_empty() || dry.contains(&self.local) {
            return;
        }

        let target = self.target(snapshot);
        let at = dry
            .iter()
            .position(|seat| *seat == target)
            .map_or(-1, |at| at as i32);
        self.picked = dry[SimMath::pos_mod(at + step, dry.len() as i32) as usize];
    }

    /// The seat a step on from a seat round every one of so many seats, out or not: a replay's cycling, where the snapshot keeps every seat where it ended and any pair of eyes may be looked through.
    pub fn every(seat: i32, step: i32, count: i32) -> i32 {
        SimMath::pos_mod(seat + step, count)
    }

    /// The seats a snapshot has dry, in its order.
    fn dry(snapshot: &Snapshot) -> Vec<i32> {
        let mut dry = Vec::new();
        for entry in field(snapshot, "seats").as_records().iter() {
            if !field(entry, "out").as_bool() {
                dry.push(field(entry, "seat").as_i32());
            }
        }

        dry
    }
}
