//! A seat's temper: its tier's profile leaned one way, so a match's bots do not all play alike.

use crate::ai::bot_profile::BotProfile;
use crate::seed_streams::SeedStreams;
use crate::sim_math::SimMath;
use std::sync::Arc;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BotTemper {
    /// Goes at anyone, a crowd or not, and pays every shove back.
    Bruiser,
    /// Waits for the one by the edge and keeps off a fight others are in.
    Stalker,
    /// Up high early, clear of the edges.
    Survivor,
    /// After her bonuses first.
    Scavenger,
}

impl BotTemper {
    pub const ALL: [BotTemper; 4] = [
        BotTemper::Bruiser,
        BotTemper::Stalker,
        BotTemper::Survivor,
        BotTemper::Scavenger,
    ];

    /// Dealt round the seats from a place the match's seed draws: every temper sits in a match.
    pub fn of(match_seed: i64, seat: i32) -> BotTemper {
        let count = Self::ALL.len() as i64;
        let first = i64::from(SeedStreams::derive(match_seed, "tempers").randi()) % count;
        Self::ALL[((first + i64::from(seat)) % count) as usize]
    }

    /// Times each knob, at a `temper_spread` of 1.
    fn leans(self) -> &'static [(&'static str, f64)] {
        match self {
            BotTemper::Bruiser => &[
                ("hunt_weight", 1.6),
                ("survival_hunt_scale", 3.0),
                ("crowd_aversion", 0.3),
                ("king_of_hill_bias", 0.7),
                ("bonus_weight", 0.8),
                ("grudge_weight", 1.5),
                ("grudge_s", 1.5),
            ],
            BotTemper::Stalker => &[
                ("exposure_weight", 1.5),
                ("crowd_aversion", 1.6),
                ("back_reach_m", 1.3),
                ("grudge_weight", 0.6),
            ],
            BotTemper::Survivor => &[
                ("edge_margin_m", 1.25),
                ("king_of_hill_bias", 1.25),
                ("survival_hunt_scale", 0.5),
                ("back_reach_m", 1.5),
                ("grudge_weight", 0.4),
            ],
            BotTemper::Scavenger => &[
                ("bonus_weight", 1.4),
                ("bonus_range_m", 1.3),
                ("bonus_swim_m", 1.2),
                ("lineup_weight", 0.9),
            ],
        }
    }

    pub fn lean(self, profile: &Arc<BotProfile>) -> Arc<BotProfile> {
        if profile.temper_spread == 0.0 {
            return Arc::clone(profile);
        }

        let mut leaned = (**profile).clone();
        for &(knob, times) in self.leans() {
            let value = profile.get(knob) * SimMath::lerp(1.0, times, profile.temper_spread);
            let share = BotProfile::SHARES.contains(&knob);
            leaned.set(
                knob,
                if share {
                    SimMath::min(value, 1.0)
                } else {
                    value
                },
            );
        }

        Arc::new(leaned)
    }
}
