//! The results screen's numbers, built from the match's events and nothing else (D5): places,
//! time dry and how each seat went out from SeatOut and MatchEnded, shoves landed from
//! ShoveLanded, and knock-outs and who shoved each seat out from the credit each SeatOut
//! carries.
//!
//! Ported from the C# `MatchStats.cs`; bodies are `todo!()` until its work package
//! (docs/port-plan.md) fills them.

use crate::player_state;
use crate::sim_event::SimEvent;
use crate::snapshot_field::Snapshot;

/// C# `MatchStats.SeatStats`.
#[derive(Clone, Debug)]
pub struct SeatStats {
    pub seat: i32,
    /// 0 until the seat is out or the match has ended.
    pub place: i32,
    /// Ticks from the start of the brawl to going out or to the end; -1 while still dry in a match that has not ended.
    pub dry_ticks: i32,
    /// One per shove that hit, however many bodies it hit.
    pub shoves_landed: i32,
    /// Seats out with this one's shove as their credit.
    pub knockouts: i32,
    /// The seat whose shove sent this one out — its SeatOut's credit — or -1.
    pub out_by: i32,
    /// How it went out — its SeatOut's cause — or None while it is in.
    pub out_cause: player_state::Cause,
}

impl SeatStats {
    pub fn new(seat_id: i32) -> Self {
        todo!()
    }

    pub fn to_dict(&self) -> Snapshot {
        todo!()
    }
}

/// The results screen's numbers, built from the match's events and nothing else (D5): places, time dry and how each seat went out from SeatOut and MatchEnded, shoves landed from ShoveLanded, and knock-outs and who shoved each seat out from the credit each SeatOut carries.
#[derive(Clone, Debug)]
pub struct MatchStats {
    pub seats: Vec<SeatStats>,
    pub ended: bool,
    /// The tick the match ended on; -1 before then.
    pub ended_tick: i32,
    /// The last seat dry once the match has ended; -1 before then, or for a draw.
    pub winner: i32,
    /// The tick the brawl starts on, after the countdown: time dry counts from here.
    live_from: i32,
    /// Each seat's last tick with a landed shove, so a shove hitting two bodies counts once.
    landed_at: Vec<i32>,
}

impl MatchStats {
    pub fn new(seat_count: i32, live_from_tick: i32) -> Self {
        todo!()
    }

    pub fn add(&mut self, events: &[SimEvent]) {
        todo!()
    }

    /// The seat among candidates doing best so far: the most knock-outs credited, then the most shoves landed, then the lowest seat id; -1 when there are none.
    pub fn best_of(&self, candidates: &[i32]) -> i32 {
        todo!()
    }

    /// Every seat, best place first; seats still without a place come last, in seat order. The order is total — the seat settles any tie — so the sort's own way with ties never shows.
    pub fn standings(&self) -> Vec<SeatStats> {
        todo!()
    }

    pub fn to_dict(&self) -> Snapshot {
        todo!()
    }
}
