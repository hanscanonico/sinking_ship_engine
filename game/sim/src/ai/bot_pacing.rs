//! How hard a bot fights, as its last think found the match (SH7d, R3). Early on, the ship
//! level, it spars (BotProfile.SparMargin): the margin fades as her deck area goes under, and
//! while it spars it is a shove's whole carry more: a seat sent over is a life, not position,
//! when outliving them is the game. Late in the sinking it presses, by late_hunt_gain times the
//! share under. Only the sinking paces it: every match plays to her end (ADR 0056), so neither
//! the clock nor the seats left hurry it along.
//!
//! Ported from the C# `Ai/BotPacing.cs`, its survival pace (#61) — the battle royale's gone.

use crate::ai::bot_profile::BotProfile;
use std::sync::Arc;

/// How hard a bot fights, as its last think found the match (SH7d, R3): early on it spars, by a margin that fades as her deck area goes under and is a shove's whole carry more while it lasts; late in the sinking it presses. Only the sinking paces it (ADR 0056).
#[derive(Clone, Debug)]
pub struct BotPacing {
    /// What the hunt and line-up scores are multiplied by: 1 with every deck dry, more the more are under.
    pub pressing: f64,
    /// How far from the water, an open drop or a railing it keeps whoever it shoves; none once it fights to the death.
    pub spar: f64,
    profile: Arc<BotProfile>,
    /// How far a shove carries an unbraced body on a level deck (BotTargeting.Carry).
    carry: f64,
}

impl BotPacing {
    /// carry is how far a shove carries an unbraced body on a level deck.
    pub fn new(profile: Arc<BotProfile>, carry: f64) -> Self {
        BotPacing {
            pressing: 1.0,
            spar: 0.0,
            profile,
            carry,
        }
    }

    /// Paces the bot with the share under of her deck area under water.
    pub fn pace(&mut self, under: f64) {
        self.pressing = 1.0 + (self.profile.late_hunt_gain * under);
        let margin = self.profile.spar_margin(under);
        self.spar = if margin > 0.0 {
            margin + self.carry
        } else {
            0.0
        };
    }
}
