//! Walls hold a body a crate pushes as one that walks, so a crate never puts a body in a wall.

use crate::brawl_rules::BrawlRules;
use crate::movement::Movement;
use crate::plane_shapes::PlaneShapes;
use crate::player_state::{PlayerBody, PlayerState};
use crate::prop_state::PropState;
use crate::sim_math::SimMath;
use crate::surfaces;
use crate::surfaces::Foot;
use crate::surfaces::ObstacleBody;
use crate::surfaces::RailBody;
use crate::surfaces::Surfaces;
use crate::vec2::Vec2;
use crate::vec3::Vec3;
use std::sync::Arc;

pub struct BodyHold;

impl BodyHold {
    /// On its feet it ducks under what it has a floor to crawl under; off them its height meets.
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

        let mut foot = Foot::FLAT;
        if player.body == PlayerBody::Airborne {
            step = Movement::AIR_STEP;
            foot.round = rules.foot_round;
            if rules.foot_round > 0.0 {
                foot.up = rules.step_height;
            }
        } else if player.body == PlayerBody::Swimming {
            step = swim_step;
            if rules.foot_round > 0.0 {
                foot.awash = Movement::AWASH;
            }
        } else {
            foot.bevel = rules.end_bevel;
        }
        if rules.foot_round > 0.0 && player.body != PlayerBody::Swimming {
            foot.low = rules.crawl_height;
        }

        let mut held = surfaces.footed_contacts(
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
            foot,
        );
        if player.body == PlayerBody::Swimming && rules.foot_round > 0.0 {
            held.extend(surfaces.her_side(feet, rules.body_radius, step, height));
        }
        held
    }

    /// The railings that hold a body on its feet.
    pub fn railed(
        surfaces: &Surfaces,
        rules: &BrawlRules,
        player: &PlayerState,
        at: Vec3,
        came_from: Vec2,
    ) -> Vec<surfaces::Contact> {
        surfaces.rail_contacts(
            &RailBody {
                ship_point: at,
                radius: rules.body_radius,
                surface: player.surface,
                step: rules.step_height,
                railing_height: rules.railing_height,
                near: rules.rail_near,
                bevel: rules.end_bevel,
            },
            Some(came_from),
            None,
        )
    }

    /// What the wall gives back the crate takes: on a body a wall holds, it stops as at the wall.
    pub fn walled(
        surfaces: &Surfaces,
        rules: &Arc<BrawlRules>,
        player: &mut PlayerState,
        crate_: &mut PropState,
        (half, reach): (Vec2, f64),
        most: f64,
    ) {
        let moving = if player.is_frozen() {
            player.held_vel
        } else {
            player.vel
        };
        let mut kept = Vec2::new(moving.x, moving.z);
        let mut held = false;
        let stood = Vec2::new(player.pos.x, player.pos.z);
        for contact in Self::contacts(surfaces, rules, player, player.pos, 0.0) {
            if contact.prop != -1 {
                continue;
            }

            held = true;
            let depth = SimMath::min(contact.depth, most);
            player.pos = player.pos + (Vec3::new(contact.normal.x, 0.0, contact.normal.y) * depth);
            let into = -kept.dot(contact.normal);
            if into > 0.0 {
                kept = kept + (contact.normal * into);
            }
        }

        if !held {
            return;
        }

        // The rail has the last word, as when it walks: else each puts it back at the other a tick.
        if rules.foot_round > 0.0 && player.body == PlayerBody::Grounded {
            for contact in Self::railed(surfaces, rules, player, player.pos, stood) {
                let off = Vec3::new(contact.normal.x, 0.0, contact.normal.y);
                player.pos = player.pos + (off * contact.depth);
            }
        }

        let offset = Vec2::new(player.pos.x - crate_.pos.x, player.pos.z - crate_.pos.z);
        if offset == Vec2::ZERO {
            return;
        }

        let Some((normal, overlap)) = PlaneShapes::prop_meets(offset, half, reach) else {
            return;
        };
        crate_.pos = crate_.pos - (Vec3::new(normal.x, 0.0, normal.y) * overlap);
        let mut planar = Vec2::new(crate_.vel.x, crate_.vel.z);
        let faster = planar.dot(normal) - SimMath::max(kept.dot(normal), 0.0);
        if faster > 0.0 {
            planar = planar - (normal * faster);
            crate_.vel = Vec3::new(planar.x, crate_.vel.y, planar.y);
        }
    }
}
