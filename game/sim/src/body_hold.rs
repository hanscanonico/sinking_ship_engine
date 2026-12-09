//! What holds a body back in the deck plane (Surfaces.ObstacleContacts), asked the one way by
//! Movement and Hazards: her walls hold a body a crate pushes as they hold one that walks, so a
//! crate never puts a body into a wall.

use crate::brawl_rules::BrawlRules;
use crate::movement::Movement;
use crate::player_state::{PlayerBody, PlayerState};
use crate::prop_state::PropState;
use crate::sim_math::SimMath;
use crate::surfaces;
use crate::surfaces::ObstacleBody;
use crate::surfaces::Surfaces;
use crate::vec2::Vec2;
use crate::vec3::Vec3;
use std::sync::Arc;

/// What holds a body back in the deck plane, for Movement and Hazards alike.
pub struct BodyHold;

impl BodyHold {
    /// What holds back a player with its feet at a point: on its feet it ducks under whatever it
    /// has a floor to crawl under; off them it is held by what its height meets.
    pub fn contacts(
        surfaces: &Surfaces,
        rules: &Arc<BrawlRules>,
        player: &PlayerState,
        feet: Vec3,
        swim_step: f64,
    ) -> Vec<surfaces::Contact> {
        let mut step = rules.step_height;
        let mut height = rules.body_height;
        let mut crawl = rules.crawl_height;
        if player.body != PlayerBody::Grounded {
            height = rules.height_at(surfaces, player.pos);
            crawl = f64::INFINITY;
        }

        if player.body == PlayerBody::Airborne {
            step = Movement::AIR_STEP;
        } else if player.body == PlayerBody::Swimming {
            step = swim_step;
        }

        surfaces.obstacle_contacts(
            &ObstacleBody {
                ship_point: feet,
                radius: rules.body_radius,
                body_height: height,
                step,
                except_prop: Surfaces::NONE,
                crawl_height: crawl,
                crawl_reach: -1.0,
                there: true,
            },
            None,
        )
    }

    /// Puts a player a crate just pushed back out of whatever holds it there but a crate: a wall,
    /// a blocker, a deck edge, a shut door. What the wall gives back the crate takes: against a
    /// body a wall holds, the crate stops as against the wall. A body no wall holds is left as is.
    pub fn walled(
        surfaces: &Surfaces,
        rules: &Arc<BrawlRules>,
        player: &mut PlayerState,
        crate_: &mut PropState,
        reach: f64,
    ) {
        let moving = if player.is_frozen() {
            player.held_vel
        } else {
            player.vel
        };
        let mut kept = Vec2::new(moving.x, moving.z);
        let mut held = false;
        for contact in Self::contacts(surfaces, rules, player, player.pos, 0.0) {
            if contact.prop != -1 {
                continue;
            }

            held = true;
            player.pos =
                player.pos + (Vec3::new(contact.normal.x, 0.0, contact.normal.y) * contact.depth);
            let into = -kept.dot(contact.normal);
            if into > 0.0 {
                kept = kept + (contact.normal * into);
            }
        }

        if !held {
            return;
        }

        let offset = Vec2::new(player.pos.x - crate_.pos.x, player.pos.z - crate_.pos.z);
        let distance = offset.length();
        if distance >= reach || distance == 0.0 {
            return;
        }

        let normal = offset / distance;
        crate_.pos = crate_.pos - (Vec3::new(normal.x, 0.0, normal.y) * (reach - distance));
        let mut planar = Vec2::new(crate_.vel.x, crate_.vel.z);
        let faster = planar.dot(normal) - SimMath::max(kept.dot(normal), 0.0);
        if faster > 0.0 {
            planar = planar - (normal * faster);
            crate_.vel = Vec3::new(planar.x, crate_.vel.y, planar.y);
        }
    }
}
