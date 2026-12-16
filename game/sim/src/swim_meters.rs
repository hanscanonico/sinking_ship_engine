//! A swimmer's two meters: the cold (water on its body) and the breath (air its head lacks).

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

pub struct SwimMeters;

impl SwimMeters {
    /// Held down by a deck with no air under it, or dunked by dive or pour; never when climbing.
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

    /// Wet at once to where the water stands on it; dries from there once out.
    pub fn soak(
        player: &mut PlayerState,
        height: f64,
        surfaces: &Surfaces,
        rules: &Arc<BrawlRules>,
        pose: &Arc<ShipPose>,
    ) {
        if rules.soak_dries <= 0.0 {
            return;
        }

        let under = if player.body == PlayerBody::Swimming {
            1.0
        } else if surfaces.wet(player.pos, pose) {
            let depth = pose.water_height(player.pos) - player.pos.y;
            SimMath::clamp(depth / height, 0.0, 1.0)
        } else {
            0.0
        };
        let dried = player.soak - (Ticks::SECONDS_PER_TICK / rules.soak_dries);
        player.soak = SimMath::max(dried, under);
    }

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

    /// Slower with the head in trapped air or holding a floating prop; the lower rate where both.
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

    /// A spare life's (Double life).
    pub fn refill(player: &mut PlayerState, rules: &Arc<BrawlRules>) {
        player.cold = rules.cold_meter;
        player.breath = rules.breath_meter;
    }

    /// Cold when that meter ran out, drowned when only the breath did.
    pub fn cause(player: &PlayerState) -> player_state::Cause {
        if player.cold > 0.0 {
            player_state::Cause::Drowned
        } else {
            player_state::Cause::Cold
        }
    }
}
