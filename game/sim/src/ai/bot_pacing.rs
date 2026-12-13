//! How hard a bot fights: it spars early, presses late; only the sinking paces it (ADR 0056).

use crate::ai::bot_profile::BotProfile;
use std::sync::Arc;

#[derive(Clone, Debug)]
pub struct BotPacing {
    /// The hunt and line-up scores' factor: 1 with every deck dry, more the more are under.
    pub pressing: f64,
    /// How far from the water, a drop or a railing it keeps whoever it shoves; 0: to the death.
    pub spar: f64,
    profile: Arc<BotProfile>,
    /// How far a shove carries an unbraced body on a level deck (BotTargeting.Carry).
    carry: f64,
}

impl BotPacing {
    pub fn new(profile: Arc<BotProfile>, carry: f64) -> Self {
        BotPacing {
            pressing: 1.0,
            spar: 0.0,
            profile,
            carry,
        }
    }

    /// `under`: the share of her deck area under water.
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
