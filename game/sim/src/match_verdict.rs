//! Won the tick one seat is left in, over with none; play after it changes nothing (ADR 0107).

use crate::match_state::{MatchPhase, MatchState};
use crate::player_state::{PlayerBody, PlayerState};
use crate::ship_pose::ShipPose;
use crate::sim_event::SimEvent;
use crate::sinking::cell_map::CellMap;

/// A seat is its index into `MatchState::seats`.
pub struct MatchVerdict;

impl MatchVerdict {
    /// Of `live` (one piece's seats), those still inside it the tick it is gone, as poseNow has it.
    pub fn gone_with(
        live: &[&PlayerState],
        pose_now: &ShipPose,
        tick: i32,
        gone_tick: i32,
    ) -> Vec<i32> {
        let mut going = Vec::new();
        for player in live {
            if tick == gone_tick && pose_now.cell_at(player.pos) != CellMap::NONE {
                going.push(player.seat);
            }
        }

        going
    }

    /// Once all swim and all of her is `wade_depth` under: all but the one with the most cold left.
    pub fn by_the_cold(
        left: &[&PlayerState],
        sunk: &mut dyn FnMut() -> bool,
        spares: &[f64],
    ) -> Vec<i32> {
        let mut going = Vec::new();
        if left.len() < 2 {
            return going;
        }

        for player in left {
            if player.body != PlayerBody::Swimming {
                return going;
            }
        }

        if !sunk() {
            return going;
        }

        let mut most = 0.0;
        let mut warmest = 0;
        for player in left {
            let cold = Self::cold_left(player, spares);
            if cold > most {
                most = cold;
                warmest = 0;
            }

            if cold == most {
                warmest += 1;
            }
        }

        for player in left {
            if warmest > 1 || Self::cold_left(player, spares) != most {
                going.push(player.seat);
            }
        }

        going
    }

    /// Seconds; each unspent spare meter (Double life) a full meter more. `spares` by seat.
    pub fn cold_left(player: &PlayerState, spares: &[f64]) -> f64 {
        player.cold
            + if !spares.is_empty() {
                spares[player.seat as usize]
            } else {
                0.0
            }
    }

    /// More cold left; then fewer ticks swum (the last one dry); then more shoves; else a tie.
    pub fn outlasts(one: &PlayerState, other: &PlayerState, spares: &[f64]) -> bool {
        let cold = Self::cold_left(one, spares) - Self::cold_left(other, spares);
        if cold != 0.0 {
            return cold > 0.0;
        }

        if one.wet_ticks != other.wet_ticks {
            return one.wet_ticks < other.wet_ticks;
        }

        one.shoves > other.shoves
    }

    /// Seats out together share a place unless one outlasts the other; one seat alone plays on.
    pub fn place(
        state: &mut MatchState,
        exits: &[i32],
        tick: i32,
        events: &mut Vec<SimEvent>,
        over_tick: i32,
        spares: Option<&[f64]>,
    ) {
        let spare = spares.unwrap_or(&[]);
        let won = state.winner();
        let remaining = state.remaining();
        for &seat in exits {
            let mut ahead = 0;
            for &other in exits {
                let player = &state.seats[seat as usize];
                if Self::outlasts(&state.seats[other as usize], player, spare) {
                    ahead += 1;
                }
            }

            let player = &mut state.seats[seat as usize];
            if seat != won {
                player.place = remaining + 1 + ahead;
            }

            events.push(SimEvent::seat_out(
                tick,
                player.seat,
                player.place,
                player.out_cause,
                player.last_hit_by,
                player.last_hit_crate,
            ));
        }

        if won != -1 {
            // The epilogue: over once the winner is out or her sinking is, and told no more.
            if remaining == 0 || tick >= over_tick {
                state.phase = MatchPhase::Ended;
            }

            return;
        }

        // Several seats in play on whatever her sinking does: the cold settles them.
        let alone = remaining == 1 && (state.seats.len() > 1 || tick >= over_tick);
        if remaining != 0 && !alone {
            return;
        }

        if remaining == 0 || tick >= over_tick {
            state.phase = MatchPhase::Ended;
        }

        let winner = state.seats.iter().find(|p| !p.is_out()).map(|p| p.seat);
        if let Some(seat) = winner {
            state.seats[seat as usize].place = 1;
        }

        events.push(SimEvent::match_ended(tick, state.winner()));
    }
}
