//! Whose eyes: the local seat's while dry, then the best-placed dry seat's until out or cycled.

use crate::match_stats::MatchStats;
use crate::shared::Shared;
use crate::sim_math::SimMath;
use crate::snapshot_field::field;
use crate::snapshot_field::Snapshot;

#[derive(Clone, Debug)]
pub struct SpectateOrder {
    local: i32,
    stats: Shared<MatchStats>,
    /// -1 to follow the best-placed.
    picked: i32,
    /// Held once nobody is dry.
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

                // A watcher never jumps as the standings change.
                if self.local < 0 {
                    self.picked = self.following;
                }
            }
        }

        self.following
    }

    /// Nothing while the local seat is still dry.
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

    /// A replay's cycling: every seat, out or not, may be looked through.
    pub fn every(seat: i32, step: i32, count: i32) -> i32 {
        SimMath::pos_mod(seat + step, count)
    }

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
