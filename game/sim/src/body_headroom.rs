//! A swimmer's room under its ceiling, asked the one way by all of Movement that floats one.

use crate::brawl_rules::BrawlRules;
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
        sea: f64,
        bottom: f64,
        height: f64,
    ) -> f64 {
        let body = height + Surfaces::CLEARANCE_SLACK;
        let feet = Vec3::new(from.x, SimMath::max(from.y, bottom), from.z);
        let mut room = surfaces.ceiling(feet, rules.step_height) - body;
        if heading == Vec2::ZERO {
            return room;
        }

        let reach = rules.body_radius + (rules.swim_speed * Ticks::SECONDS_PER_TICK);
        let looks = SimMath::ceil_to_int(reach / Self::DUCK_LOOK);
        for look in 1..looks + 1 {
            let ahead = feet
                + (Vec3::new(heading.x, 0.0, heading.y) * (reach * look as f64 / looks as f64));
            let over = surfaces.ceiling(ahead, rules.step_height);
            if over > sea - rules.stand_depth && over - body >= bottom {
                room = SimMath::min(room, over - body);
            }
        }

        room
    }
}
