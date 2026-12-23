//! A swimmer's room under its ceiling, asked the one way by all of Movement that floats one.

use crate::brawl_rules::BrawlRules;
use crate::ship_pose::ShipPose;
use crate::sim_math::SimMath;
use crate::surfaces::Surfaces;
use crate::ticks::Ticks;
use crate::vec2::Vec2;
use crate::vec3::Vec3;
use std::sync::Arc;

pub struct BodyHeadroom;

impl BodyHeadroom {
    /// Step between ceiling looks ahead: half the thinnest lintel, so none slips between.
    pub const DUCK_LOOK: f64 = 0.1;

    /// Also under lintels ahead, so it ducks a flooded door; a deck it came up onto is no ceiling.
    pub fn swimming(
        surfaces: &Surfaces,
        rules: &Arc<BrawlRules>,
        from: Vec3,
        heading: Vec2,
        (sea, slope): (f64, Vec2),
        bottom: f64,
        height: f64,
    ) -> f64 {
        let body = height + Surfaces::CLEARANCE_SLACK;
        let feet = Vec3::new(from.x, SimMath::max(from.y, bottom), from.z);
        let ceiling = |at: Vec3| match rules.foot_round > 0.0 {
            true => surfaces.ceiling_or_funnel(at, rules.step_height),
            false => surfaces.ceiling(at, rules.step_height),
        };
        let mut room = ceiling(feet) - body;
        if heading == Vec2::ZERO {
            return room;
        }

        let reach = rules.body_radius + (rules.swim_speed * Ticks::SECONDS_PER_TICK);
        let looks = SimMath::ceil_to_int(reach / Self::DUCK_LOOK);
        for look in 1..looks + 1 {
            let on = heading * (reach * look as f64 / looks as f64);
            let ahead = feet + Vec3::new(on.x, 0.0, on.y);
            let over = ceiling(ahead);
            if over > sea + on.dot(slope) - rules.stand_depth && over - body >= bottom {
                room = SimMath::min(room, over - body);
            }
        }

        room
    }

    /// Ours: the lintel's own sea says if it ducks; its own changed as it was put back from it.
    pub fn sea_slope(rules: &BrawlRules, pose_now: &ShipPose) -> Vec2 {
        if rules.foot_round <= 0.0 {
            return Vec2::ZERO;
        }

        let down = pose_now.ship_gravity(1.0);
        Vec2::new(-down.x / down.y, -down.z / down.y)
    }
}
