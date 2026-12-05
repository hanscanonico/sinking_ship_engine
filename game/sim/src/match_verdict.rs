//! How the sea settles a match and how its seats are placed (§5b.1, D4): who the sea puts out
//! on a tick, and each seat's place as it goes out, the match ending as its goal says
//! (MatchRules.MatchGoal). MatchSim asks it each tick, after the water, in seat order.
//!
//! Ported from the C# `MatchVerdict.cs`. C# hands the seats about as references to the
//! state's own players and sets a place on them; here a seat out is its seat number (an index
//! into `MatchState::seats`), and the players read are borrowed.

use crate::match_rules;
use crate::match_state::{MatchPhase, MatchState};
use crate::player_state::{PlayerBody, PlayerState};
use crate::ship_pose::ShipPose;
use crate::sim_event::SimEvent;
use crate::sinking::cell_map::CellMap;

/// How the sea settles a match and how its seats are placed (§5b.1, D4): who the sea puts out on a tick, and each seat's place as it goes out, the match ending as its goal says (MatchRules.MatchGoal). MatchSim asks it each tick, after the water, in seat order.
pub struct MatchVerdict;

impl MatchVerdict {
    /// The seats of live — the seats on one piece of her (Pieces, SH33): every seat, while she does not break — who go out with that piece on a tick: on the tick it is gone (goneTick), whoever is still inside it, in seat order, as poseNow has its cells — the frame the tick stands in on it (SH32). By seat number.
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

    /// The seats of left — every seat still in that no piece took with it (GoneWith) — the sea puts out once nothing but the cold can change: every one of them swims and sunk says every surface of her still standing is wade_depth under the sea (Surfaces.Sunk, asked only then). They all go out by the cold, but for the one with the most cold left — its spare meter counted (ColdLeft, spares) — when it has the most alone. In a tie for the most they all go out, and their places say who won, if any (Place): a draw, the sea's, only between seats alike in all it counts. Nothing else ends a match: on a wreck that keeps dry footing — on her side on the bottom, or upside down on her air — it goes on until one seat is left, however long (Q21). By seat number.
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

    /// The cold a player has left, in seconds: its meter's, and each unspent spare meter its bonuses give it (Double life, #307) a full meter more — spares each seat's, by seat, none when empty.
    pub fn cold_left(player: &PlayerState, spares: &[f64]) -> f64 {
        player.cold
            + if !spares.is_empty() {
                spares[player.seat as usize]
            } else {
                0.0
            }
    }

    /// Whether one places above other, both out on one tick: more cold left (ColdLeft, spares); as much, the drier — fewer ticks swum all match, the game being to be the last one dry (#856); as dry, more shoves landed. Alike in all three, neither does, and they share a place.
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

    /// Places exits, the seats out of state's match on a tick (by seat number), into events: seats out on the same tick share a place, unless one outlasts the other (Outlasts) — more cold left, then drier, then more shoves landed — and with every seat out, one alone at the top place has won (MatchState.Winner): the spare meters of spares, those of the seats the last swim put out (ByTheCold) as they stood before they went, counted and no other's. Under the goal LastStanding, one or none left as seats go out ends the match; under Survival none left does, or one once tick reaches overTick — the tick her sinking is over (EndTick) — so a lone seat plays on until then, and a wreck that keeps dry footing (Q21) cannot.
    /// C# defaults: goal = MatchRules.MatchGoal.LastStanding, overTick = -1, spares = null.
    pub fn place(
        state: &mut MatchState,
        exits: &[i32],
        tick: i32,
        events: &mut Vec<SimEvent>,
        goal: match_rules::MatchGoal,
        over_tick: i32,
        spares: Option<&[f64]>,
    ) {
        let spare = spares.unwrap_or(&[]);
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
            player.place = remaining + 1 + ahead;
            events.push(SimEvent::seat_out(
                tick,
                player.seat,
                player.place,
                player.out_cause,
                player.last_hit_by,
                player.last_hit_crate,
            ));
        }

        if !Self::ends(remaining, !exits.is_empty(), tick, goal, over_tick) {
            return;
        }

        state.phase = MatchPhase::Ended;
        let winner = state.winner();
        if winner != -1 {
            state.seats[winner as usize].place = 1;
        }

        events.push(SimEvent::match_ended(tick, winner));
    }

    fn ends(
        remaining: i32,
        went: bool,
        tick: i32,
        goal: match_rules::MatchGoal,
        over_tick: i32,
    ) -> bool {
        if goal == match_rules::MatchGoal::Survival {
            return remaining == 0 || (remaining == 1 && tick >= over_tick);
        }

        went && remaining <= 1
    }
}
