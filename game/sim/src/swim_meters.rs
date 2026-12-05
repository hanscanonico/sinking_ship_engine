//! The two meters a swimmer runs on (#861), each its own: the cold is the water's on its body,
//! the breath the air its head has not got. MatchSim counts both each tick (Water).
//!
//! Ported from the C# `SwimMeters.cs`.

use crate::body_water::BodyWater;
use crate::brawl_rules::BrawlRules;
use crate::player_state;
use crate::player_state::{PlayerBody, PlayerState};
use crate::seat_rules::SeatRules;
use crate::ship_pose::ShipPose;
use crate::sim_math::SimMath;
use crate::surfaces::Surfaces;
use crate::ticks::Ticks;
use crate::vec3::Vec3;
use std::sync::Arc;

/// The two meters a swimmer runs on (#861), each its own: the cold is the water's on its body, the breath the air its head has not got. MatchSim counts both each tick (Water).
pub struct SwimMeters;

impl SwimMeters {
    /// Whether a player, so tall, has its head under the water it swims in under a pose with her as surfaces has her: a swimmer's, not climbing, its head (BrawlRules.HeadHeight) below where that water stands over it (BodyWater.Height) — held down by a deck with no air under it, or dunked by a dive or a pour. Afloat its head rides above the water, in a pocket as on the open sea; and a body on its feet stands no deeper than it wades.
    pub fn head_under(
        player: &PlayerState,
        height: f64,
        surfaces: &Surfaces,
        rules: &Arc<BrawlRules>,
        pose: &Arc<ShipPose>,
    ) -> bool {
        if player.body != PlayerBody::Swimming || player.is_climbing() {
            return false;
        }

        let head = player.pos.y + rules.head_height_height(height);
        head < BodyWater::height(surfaces, rules, pose, player.pos)
    }

    /// One tick of the breath of a player, so tall, under rules: running out with its head under the water (HeadUnder), coming back at breath_regen with it in the air — afloat, on its feet or climbing.
    pub fn breathe(
        player: &mut PlayerState,
        height: f64,
        surfaces: &Surfaces,
        rules: &Arc<BrawlRules>,
        pose: &Arc<ShipPose>,
    ) {
        let dt = Ticks::SECONDS_PER_TICK;
        if Self::head_under(player, height, surfaces, rules, pose) {
            player.breath = SimMath::max(player.breath - dt, 0.0);
        } else {
            player.breath = SimMath::min(
                player.breath + (rules.breath_regen * dt),
                rules.breath_meter,
            );
        }
    }

    /// One tick of the cold on a player, so tall, swimming and not climbing, its seat's rules mine: its meter drains at pocket_cold_rate of the open water's with its head in trapped air (Q22), at the sea_cold_rate of a prop it holds that keeps it afloat (#273), the lower of the two where both do.
    pub fn chill(
        player: &mut PlayerState,
        height: f64,
        mine: &Arc<SeatRules>,
        rules: &Arc<BrawlRules>,
        pose: &Arc<ShipPose>,
    ) {
        let head = player.pos + (Vec3::UP * rules.head_height_height(height));
        let mut rate = if pose.in_pocket(head) {
            rules.pocket_cold_rate
        } else {
            1.0
        };
        rate = SimMath::min(rate, mine.sea_cold_rate);
        player.cold = SimMath::max(player.cold - (Ticks::SECONDS_PER_TICK * rate), 0.0);
    }

    /// A spare life's (Double life): both of a player's meters full again.
    pub fn refill(player: &mut PlayerState, rules: &Arc<BrawlRules>) {
        player.cold = rules.cold_meter;
        player.breath = rules.breath_meter;
    }

    /// How a player, a meter of its empty in the water, goes out: by the cold when that meter is, drowned when only its breath is.
    pub fn cause(player: &PlayerState) -> player_state::Cause {
        if player.cold > 0.0 {
            player_state::Cause::Drowned
        } else {
            player_state::Cause::Cold
        }
    }
}
