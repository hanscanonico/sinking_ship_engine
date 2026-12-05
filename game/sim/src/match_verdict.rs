//! How the sea settles a match and how its seats are placed (§5b.1, D4): who the sea puts out
//! on a tick, and each seat's place as it goes out, the match ending as its goal says
//! (MatchRules.MatchGoal). MatchSim asks it each tick, after the water, in seat order.
//!
//! Ported from the C# `MatchVerdict.cs`; bodies are `todo!()` until its work package
//! (docs/port-plan.md) fills them.

use crate::match_rules;
use crate::match_state::MatchState;
use crate::player_state::PlayerState;
use crate::ship_pose::ShipPose;
use crate::sim_event::SimEvent;
use std::sync::Arc;

/// How the sea settles a match and how its seats are placed (§5b.1, D4): who the sea puts out on a tick, and each seat's place as it goes out, the match ending as its goal says (MatchRules.MatchGoal). MatchSim asks it each tick, after the water, in seat order.
pub struct MatchVerdict;

impl MatchVerdict {
    /// The seats of live — the seats on one piece of her (Pieces, SH33): every seat, while she does not break — who go out with that piece on a tick: on the tick it is gone (goneTick), whoever is still inside it, in seat order, as poseNow has its cells — the frame the tick stands in on it (SH32).
    pub fn gone_with(
        live: &[PlayerState],
        pose_now: &Arc<ShipPose>,
        tick: i32,
        gone_tick: i32,
    ) -> Vec<PlayerState> {
        todo!()
    }

    /// The seats of left — every seat still in that no piece took with it (GoneWith) — the sea puts out once nothing but the cold can change: every one of them swims and sunk says every surface of her still standing is wade_depth under the sea (Surfaces.Sunk, asked only then). They all go out by the cold, but for the one with the most cold left — its spare meter counted (ColdLeft, spares) — when it has the most alone. In a tie for the most they all go out, and their places say who won, if any (Place): a draw, the sea's, only between seats alike in all it counts. Nothing else ends a match: on a wreck that keeps dry footing — on her side on the bottom, or upside down on her air — it goes on until one seat is left, however long (Q21).
    pub fn by_the_cold(
        left: &[PlayerState],
        sunk: &dyn Fn() -> bool,
        spares: &[f64],
    ) -> Vec<PlayerState> {
        todo!()
    }

    /// The cold a player has left, in seconds: its meter's, and each unspent spare meter its bonuses give it (Double life, #307) a full meter more — spares each seat's, by seat, none when empty.
    pub fn cold_left(player: &PlayerState, spares: &[f64]) -> f64 {
        todo!()
    }

    /// Whether one places above other, both out on one tick: more cold left (ColdLeft, spares); as much, the drier — fewer ticks swum all match, the game being to be the last one dry (#856); as dry, more shoves landed. Alike in all three, neither does, and they share a place.
    pub fn outlasts(one: &PlayerState, other: &PlayerState, spares: &[f64]) -> bool {
        todo!()
    }

    /// Places exits, the seats out of state's match on a tick, into events: seats out on the same tick share a place, unless one outlasts the other (Outlasts) — more cold left, then drier, then more shoves landed — and with every seat out, one alone at the top place has won (MatchState.Winner): the spare meters of spares, those of the seats the last swim put out (ByTheCold) as they stood before they went, counted and no other's. Under the goal LastStanding, one or none left as seats go out ends the match; under Survival none left does, or one once tick reaches overTick — the tick her sinking is over (EndTick) — so a lone seat plays on until then, and a wreck that keeps dry footing (Q21) cannot.
    /// C# defaults: goal = MatchRules.MatchGoal.LastStanding, overTick = -1, spares = null.
    pub fn place(
        state: &mut MatchState,
        exits: &[PlayerState],
        tick: i32,
        events: &mut Vec<SimEvent>,
        goal: match_rules::MatchGoal,
        over_tick: i32,
        spares: Option<&[f64]>,
    ) {
        todo!()
    }
}
