//! A seat's temper: what its bot is after, so that a match's bots go different ways about it.

use crate::ai::bot_profile::BotProfile;
use crate::seed_streams::SeedStreams;
use crate::sim_math::SimMath;
use std::sync::Arc;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BotTemper {
    /// Goes at anyone, anywhere, and pays every shove back.
    Bruiser,
    /// Goes at one with nobody near it, best by an edge, and keeps off a fight others are in.
    Stalker,
    /// Alone on ground of its own, away from whoever comes near.
    Survivor,
    /// After her bonuses, walking her rooms between them.
    Scavenger,
    /// Goes at whoever holds bonuses, for what a shove knocks loose.
    Thief,
    /// Lets everyone be till one shoves it, then goes at that one wherever it is.
    Avenger,
    /// Goes at the staggered, the winded and those at blows with another.
    Vulture,
    /// Walks her rooms and decks, seldom where the others are.
    Rover,
    /// By the water, sending back whoever climbs out.
    Warden,
    /// Holds her highest ground against all comers.
    King,
}

/// What a temper makes of a tier's knob, at a `temper_spread` of 1.
enum Lean {
    Times(f64),
    Is(f64),
}

impl BotTemper {
    pub const ALL: [BotTemper; 10] = [
        BotTemper::Bruiser,
        BotTemper::Stalker,
        BotTemper::Survivor,
        BotTemper::Scavenger,
        BotTemper::Thief,
        BotTemper::Avenger,
        BotTemper::Vulture,
        BotTemper::Rover,
        BotTemper::Warden,
        BotTemper::King,
    ];

    /// Share of her decks under past which every bot plays for its life, whatever its temper.
    pub const UNTIL: f64 = 0.3;

    /// Dealt like cards by the match's seed: none twice till every one sits in the match.
    pub fn of(match_seed: i64, seat: i32) -> BotTemper {
        let mut rng = SeedStreams::derive(match_seed, "tempers");
        let mut dealt = Self::ALL;
        for last in (1..dealt.len()).rev() {
            dealt.swap(last, rng.randi_range(0, last as i32) as usize);
        }

        dealt[seat as usize % dealt.len()]
    }

    fn leans(self) -> &'static [(&'static str, Lean)] {
        use Lean::{Is, Times};
        match self {
            BotTemper::Bruiser => &[
                ("brawl_draw", Is(0.4)),
                ("prize_draw", Is(0.2)),
                ("hunt_weight", Times(1.6)),
                ("crowd_aversion", Times(0.3)),
                ("king_of_hill_bias", Times(0.4)),
                ("throw_read", Times(2.0)),
                ("shove_lead", Times(2.0)),
                ("brace_read", Times(1.3)),
                ("bonus_yield", Is(0.4)),
                ("grudge_weight", Times(1.5)),
                ("grudge_s", Times(1.5)),
            ],
            BotTemper::Stalker => &[
                ("lone_draw", Is(0.5)),
                ("hunt_weight", Times(1.6)),
                ("exposure_weight", Times(1.5)),
                ("crowd_aversion", Times(2.0)),
                ("king_of_hill_bias", Times(0.5)),
                ("keep_off_m", Is(5.0)),
                ("perch_share_m", Is(3.0)),
                ("bonus_yield", Is(0.5)),
                ("throw_read", Times(2.0)),
                ("shove_lead", Times(2.0)),
                ("back_read", Times(2.0)),
                ("back_reach_m", Times(1.3)),
                ("grudge_weight", Times(0.6)),
            ],
            BotTemper::Survivor => &[
                ("keep_off_m", Is(5.0)),
                ("roam_weight", Is(0.4)),
                ("roam_m", Is(45.0)),
                ("perch_share_m", Is(3.0)),
                ("hunt_weight", Times(0.3)),
                ("lineup_weight", Times(0.5)),
                ("survival_hunt_scale", Times(0.5)),
                ("bonus_weight", Times(0.8)),
                ("bonus_yield", Is(1.0)),
                ("edge_margin_m", Times(1.25)),
                ("back_reach_m", Times(1.5)),
                ("grudge_weight", Times(0.4)),
            ],
            BotTemper::Scavenger => &[
                ("roam_weight", Is(0.3)),
                ("roam_m", Is(25.0)),
                ("bonus_weight", Times(1.2)),
                ("bonus_range_m", Times(0.5)),
                ("bonus_yield", Is(0.6)),
                ("hunt_weight", Times(0.6)),
                ("lineup_weight", Times(0.6)),
                ("throw_read", Times(0.4)),
                ("shove_lead", Times(0.6)),
                ("back_read", Times(0.4)),
            ],
            BotTemper::Thief => &[
                ("prize_draw", Is(0.8)),
                ("roam_weight", Is(0.3)),
                ("roam_m", Is(25.0)),
                ("king_of_hill_bias", Times(0.5)),
                ("hunt_weight", Times(1.6)),
                ("bonus_weight", Times(1.3)),
                ("bonus_range_m", Times(0.4)),
                ("perch_share_m", Is(1.0)),
            ],
            BotTemper::Avenger => &[
                ("grudge_weight", Is(1.0)),
                ("grudge_s", Is(40.0)),
                ("hunt_weight", Times(1.6)),
                ("survival_hunt_scale", Times(0.5)),
                ("keep_off_m", Is(3.5)),
                ("perch_share_m", Is(3.0)),
                ("bonus_weight", Times(0.8)),
                ("bonus_yield", Is(0.8)),
                ("throw_read", Times(2.0)),
                ("brace_read", Times(1.3)),
                ("back_read", Times(2.0)),
            ],
            BotTemper::Vulture => &[
                ("weak_draw", Is(0.6)),
                ("keep_off_m", Is(4.5)),
                ("crowd_aversion", Is(0.0)),
                ("king_of_hill_bias", Times(0.7)),
                ("perch_share_m", Is(2.0)),
                ("hunt_weight", Times(1.6)),
                ("bonus_yield", Is(0.4)),
                ("throw_read", Times(2.0)),
                ("shove_lead", Times(2.0)),
                ("brace_read", Times(1.5)),
                ("back_read", Times(2.0)),
                ("back_reach_m", Times(1.5)),
            ],
            BotTemper::Rover => &[
                ("roam_weight", Is(0.5)),
                ("roam_m", Is(45.0)),
                ("perch_share_m", Is(3.0)),
                ("bonus_weight", Times(1.3)),
                ("bonus_range_m", Times(0.4)),
                ("bonus_yield", Is(0.5)),
                ("back_read", Times(2.0)),
                ("survival_hunt_scale", Times(0.5)),
            ],
            BotTemper::Warden => &[
                ("waterside", Is(1.0)),
                ("guard_range_m", Times(3.0)),
                ("bonus_weight", Times(0.7)),
                ("bonus_yield", Is(0.8)),
            ],
            BotTemper::King => &[
                ("king_of_hill_bias", Times(1.4)),
                ("crowd_taper", Is(0.0)),
                ("survival_hunt_scale", Is(0.0)),
                ("hunt_weight", Times(1.4)),
                ("bonus_weight", Times(0.6)),
                ("bonus_yield", Is(1.0)),
            ],
        }
    }

    pub fn lean(self, profile: &Arc<BotProfile>) -> Arc<BotProfile> {
        if profile.temper_spread == 0.0 {
            return Arc::clone(profile);
        }

        let mut leaned = (**profile).clone();
        for (knob, lean) in self.leans() {
            let tiers = profile.get(knob);
            let whole = match lean {
                Lean::Times(times) => tiers * times,
                Lean::Is(value) => *value,
            };
            let value = SimMath::lerp(tiers, whole, profile.temper_spread);
            let share = BotProfile::SHARES.contains(knob);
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
