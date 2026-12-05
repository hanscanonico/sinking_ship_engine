//! How hard a bot fights, as its last think found the match (SH7d, R3). Early on, the ship
//! level, it spars (BotProfile.SparMargin): the margin fades as her deck area goes under and as
//! the match goes on from going live. Late in the sinking it presses, by late_hunt_gain times
//! the share under. Down to the last hunt_at_seats seats left — as the HUD counts them for
//! every player — it hunts them: no spar margin and the hunt and line-up pressed as hard as
//! late in the sinking. Under survival (#61) only the sinking paces it: a match that plays to
//! her end is not hurried along, so neither the clock nor the seats left take its spar margin
//! away — and while it spars, the margin is a shove's whole carry more: a seat sent over is a
//! life, not position, when outliving them is the game.
//!
//! Ported from the C# `Ai/BotPacing.cs`.

use crate::ai::bot_profile::BotProfile;
use crate::ai::snap;
use crate::match_rules;
use crate::match_state::MatchPhase;
use crate::snapshot_field::Snapshot;
use crate::ticks::Ticks;
use std::sync::Arc;

/// How hard a bot fights, as its last think found the match (SH7d, R3). Early on, the ship level, it spars (BotProfile.SparMargin): the margin fades as her deck area goes under and as the match goes on from going live. Late in the sinking it presses, by late_hunt_gain times the share under. Down to the last hunt_at_seats seats left — as the HUD counts them for every player — it hunts them: no spar margin and the hunt and line-up pressed as hard as late in the sinking. Under survival (#61) only the sinking paces it: a match that plays to her end is not hurried along, so neither the clock nor the seats left take its spar margin away — and while it spars, the margin is a shove's whole carry more: a seat sent over is a life, not position, when outliving them is the game.
#[derive(Clone, Debug)]
pub struct BotPacing {
    /// What the hunt and line-up scores are multiplied by: 1 with every deck dry, more the more are under, the most when hunting the last seats.
    pub pressing: f64,
    /// How far from the water, an open drop or a railing it keeps whoever it shoves; none once it fights to the death.
    pub spar: f64,
    /// Whether it hunts the last seats left, another among them: it goes looking for them (BotSearch).
    pub hunts: bool,
    profile: Arc<BotProfile>,
    plays_for: match_rules::MatchGoal,
    /// How far a shove carries an unbraced body on a level deck (BotTargeting.Carry).
    carry: f64,
    /// The tick of the first snapshot its view showed the match live on, or -1 before.
    live_from: i32,
}

impl BotPacing {
    /// playsFor is what the match is played for (MatchRules.MatchGoal); carry how far a shove carries an unbraced body on a level deck.
    /// C# defaults: playsFor = MatchRules.MatchGoal.LastStanding, carry = 0.0.
    pub fn new(profile: Arc<BotProfile>, plays_for: match_rules::MatchGoal, carry: f64) -> Self {
        BotPacing {
            pressing: 1.0,
            spar: 0.0,
            hunts: false,
            profile,
            plays_for,
            carry,
            live_from: -1,
        }
    }

    /// Paces the bot for the snapshot its view shows, with the share under of her deck area under water and so many seats left in the match.
    pub fn pace(&mut self, seen: &Snapshot, under: f64, seats_left: i32) {
        let tick = snap::int(seen, "tick");
        if self.live_from < 0 && snap::int(seen, "phase") != MatchPhase::Countdown as i32 {
            self.live_from = tick;
        }

        self.hunts = false;
        if self.plays_for == match_rules::MatchGoal::Survival {
            self.pressing = 1.0 + (self.profile.late_hunt_gain * under);
            let margin = self.profile.spar_margin(under, 0.0);
            self.spar = if margin > 0.0 {
                margin + self.carry
            } else {
                0.0
            };
            return;
        }

        if seats_left <= self.profile.hunt_at_seats {
            self.pressing = 1.0 + self.profile.late_hunt_gain;
            self.spar = 0.0;
            self.hunts = seats_left > 1;
            return;
        }

        self.pressing = 1.0 + (self.profile.late_hunt_gain * under);
        let live_s = if self.live_from >= 0 {
            Ticks::to_seconds(tick - self.live_from)
        } else {
            0.0
        };
        self.spar = self.profile.spar_margin(under, live_s);
    }
}
