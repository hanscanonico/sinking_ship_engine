//! The room a swimmer has under what is over its head (Surfaces.Ceiling), asked the one way by
//! all of Movement that floats one: where it rests, and what stops it rising.

use crate::brawl_rules::BrawlRules;
use crate::sim_math::SimMath;
use crate::surfaces::Surfaces;
use crate::ticks::Ticks;
use crate::vec2::Vec2;
use crate::vec3::Vec3;
use std::sync::Arc;

/// The room a swimmer has under what is over its head (Surfaces.Ceiling), asked the one way by all of Movement that floats one: where it rests, and what stops it rising.
pub struct BodyHeadroom;

impl BodyHeadroom {
    /// How far apart a swimmer looks for a ceiling along the way it swims, out to where its circle reaches next (Swimming): half the thinnest lintel, so none slips between.
    pub const DUCK_LOOK: f64 = 0.1;

    /// The highest a swimmer with its feet at `from` may be: under the lowest deck over its head,
    /// and swimming, under any lintel or deck edge on its way, so it ducks through a flooded door.
    /// A deck it came up onto from deeper water is its floor, never a ceiling to be put under.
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
