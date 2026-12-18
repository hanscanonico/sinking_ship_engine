//! The results screen's numbers, built from the match's events and nothing else.

use crate::player_state;
use crate::sim_event::EventKind;
use crate::sim_event::SimEvent;
use crate::sim_math::SimMath;
use crate::snapshot_field::SnapValue;
use crate::snapshot_field::Snapshot;
use std::cmp::Ordering;
use std::sync::Arc;

#[derive(Clone, Debug)]
pub struct SeatStats {
    pub seat: i32,
    /// 0 until the seat is out or the match has ended.
    pub place: i32,
    /// From the brawl's start; -1 while still dry in a match that has not ended.
    pub dry_ticks: i32,
    /// One per shove that hit, however many bodies it hit.
    pub shoves_landed: i32,
    pub knockouts: i32,
    /// Its SeatOut's credit, or -1.
    pub out_by: i32,
    pub out_cause: player_state::Cause,
}

impl SeatStats {
    pub fn new(seat_id: i32) -> Self {
        SeatStats {
            seat: seat_id,
            place: 0,
            dry_ticks: -1,
            shoves_landed: 0,
            knockouts: 0,
            out_by: -1,
            out_cause: player_state::Cause::None,
        }
    }

    pub fn to_dict(&self) -> Snapshot {
        let mut entry = Snapshot::new();
        entry.insert("seat".into(), SnapValue::Int(self.seat));
        entry.insert("place".into(), SnapValue::Int(self.place));
        entry.insert("dry_ticks".into(), SnapValue::Int(self.dry_ticks));
        entry.insert("shoves_landed".into(), SnapValue::Int(self.shoves_landed));
        entry.insert("knockouts".into(), SnapValue::Int(self.knockouts));
        entry.insert("out_by".into(), SnapValue::Int(self.out_by));
        entry.insert("out_cause".into(), SnapValue::Int(self.out_cause as i32));
        entry
    }
}

#[derive(Clone, Debug)]
pub struct MatchStats {
    pub seats: Vec<SeatStats>,
    pub ended: bool,
    /// Won, though play may go on; -1 before then.
    pub ended_tick: i32,
    /// -1 before the end, or for a draw.
    pub winner: i32,
    /// After the countdown: time dry counts from here.
    live_from: i32,
    /// So a shove hitting two bodies counts once.
    landed_at: Vec<i32>,
}

impl MatchStats {
    pub fn new(seat_count: i32, live_from_tick: i32) -> Self {
        MatchStats {
            seats: (0..seat_count).map(SeatStats::new).collect(),
            ended: false,
            ended_tick: -1,
            winner: -1,
            live_from: live_from_tick,
            landed_at: vec![-1; seat_count.max(0) as usize],
        }
    }

    /// A time dry as the match's clock read then, its countdown in it: the HUD's clock (ADR 0206).
    pub fn on_clock(&self, dry_ticks: i32) -> i32 {
        if dry_ticks < 0 {
            dry_ticks
        } else {
            dry_ticks + self.live_from
        }
    }

    /// Up to the one that ends the match: nothing in play after it changes the result (ADR 0107).
    pub fn add(&mut self, events: &[SimEvent]) {
        for sim_event in events {
            if self.ended {
                return;
            }

            match sim_event.kind {
                EventKind::ShoveLanded => {
                    let seat = sim_event.seat as usize;
                    if self.landed_at[seat] != sim_event.tick {
                        self.landed_at[seat] = sim_event.tick;
                        self.seats[seat].shoves_landed += 1;
                    }
                }
                EventKind::SeatOut => {
                    let dry = self.dry_until(sim_event.tick);
                    let gone = &mut self.seats[sim_event.seat as usize];
                    gone.place = sim_event.place;
                    gone.dry_ticks = dry;
                    gone.out_by = sim_event.credit;
                    gone.out_cause = sim_event.cause;
                    if sim_event.credit != -1 {
                        self.seats[sim_event.credit as usize].knockouts += 1;
                    }
                }
                EventKind::MatchEnded => {
                    self.ended = true;
                    self.ended_tick = sim_event.tick;
                    self.winner = sim_event.seat;
                    if self.winner != -1 {
                        let dry = self.dry_until(sim_event.tick);
                        let winner = &mut self.seats[self.winner as usize];
                        winner.place = sim_event.place;
                        winner.dry_ticks = dry;
                    }
                }
                _ => {}
            }
        }
    }

    /// Most knock-outs, then most shoves landed, then lowest seat; -1 for none.
    pub fn best_of(&self, candidates: &[i32]) -> i32 {
        let mut best = -1;
        for &seat in candidates {
            if best == -1 || Self::ahead(&self.seats[seat as usize], &self.seats[best as usize]) {
                best = seat;
            }
        }

        best
    }

    /// Best place first; seats still without a place come last, in seat order.
    pub fn standings(&self) -> Vec<SeatStats> {
        // The order is total (the seat breaks every tie), so a stable sort ranks as C#'s does.
        let mut ranked = self.seats.clone();
        ranked.sort_by(|a, b| {
            if Self::placed_before(a, b) {
                Ordering::Less
            } else if Self::placed_before(b, a) {
                Ordering::Greater
            } else {
                Ordering::Equal
            }
        });
        ranked
    }

    pub fn to_dict(&self) -> Snapshot {
        let entries: Vec<Arc<Snapshot>> = self
            .seats
            .iter()
            .map(|line| Arc::new(line.to_dict()))
            .collect();
        let mut stats = Snapshot::new();
        stats.insert("ended".into(), SnapValue::Bool(self.ended));
        stats.insert("winner".into(), SnapValue::Int(self.winner));
        stats.insert("seats".into(), SnapValue::Records(Arc::new(entries)));
        stats
    }

    fn dry_until(&self, tick: i32) -> i32 {
        SimMath::max_i32(tick - self.live_from, 0)
    }

    fn ahead(a: &SeatStats, b: &SeatStats) -> bool {
        if a.knockouts != b.knockouts {
            return a.knockouts > b.knockouts;
        }

        if a.shoves_landed != b.shoves_landed {
            return a.shoves_landed > b.shoves_landed;
        }

        a.seat < b.seat
    }

    fn placed_before(a: &SeatStats, b: &SeatStats) -> bool {
        if (a.place == 0) != (b.place == 0) {
            return b.place == 0;
        }

        if a.place != b.place {
            return a.place < b.place;
        }

        a.seat < b.seat
    }
}
