//! What holds a body back in the deck plane (Surfaces.ObstacleContacts, D6), asked the one way
//! by all that move one: Movement, as a body walks, slides or is knocked on; and Hazards, as a
//! crate runs into one or leans on it — her walls hold a body a crate pushes as they hold one
//! that walks, so a crate never puts a body into a wall, to come out of its far side.
//!
//! Ported from the C# `BodyHold.cs`.

use crate::brawl_rules::BrawlRules;
use crate::movement::Movement;
use crate::player_state::{PlayerBody, PlayerState};
use crate::prop_state::PropState;
use crate::sim_math::SimMath;
use crate::surfaces;
use crate::surfaces::Surfaces;
use crate::vec2::Vec2;
use crate::vec3::Vec3;
use std::sync::Arc;

/// What holds a body back in the deck plane (Surfaces.ObstacleContacts, D6), asked the one way by all that move one: Movement, as a body walks, slides or is knocked on; and Hazards, as a crate runs into one or leans on it — her walls hold a body a crate pushes as they hold one that walks, so a crate never puts a body into a wall, to come out of its far side.
pub struct BodyHold;

impl BodyHold {
    /// What holds back a player of the rules with its feet at a point, as the surfaces have her: on its feet it ducks under whatever it has a floor to crawl under, and off them it is held by what its height where it is meets; in the air it steps onto nothing (Movement.AirStep), and a swimmer steps swimStep.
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
            feet,
            rules.body_radius,
            height,
            step,
            Surfaces::NONE,
            crawl,
            -1.0,
            true,
            None,
        )
    }

    /// A player, on its feet or in the air, just pushed by a crate — the two touching at reach between their middles — is put back out of whatever of the surfaces holds it there but a crate (those part from it in their own turn): a wall, a blocker, a deck edge, a shut door. What the wall gives back the crate takes: it is moved out of the body, and keeps no more speed toward the body than the body keeps going on from it once the wall has taken what goes into it — against a body a wall holds, the crate stops as against the wall, and as against a wall it is given no speed: a body the wall leaves going at the crate meets it in its own move, as any body does (Movement). A body no wall holds is left as it is.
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
