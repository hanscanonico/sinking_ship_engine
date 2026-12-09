//! The way out of the path of a solid crate a bot sees sliding at it, square to the path toward the
//! bot's side. Crates are seen as old as the view, carried on by speed and slope; one behind a wall
//! is not coming (ADR 0059). Nothing here remembers a tick or rolls the bot's stream.

use crate::ai::bot_profile::BotProfile;
use crate::ai::snap;
use crate::brawl_rules::BrawlRules;
use crate::prop_state::PropBody;
use crate::ship_pose::ShipPose;
use crate::ship_prop::ShipProp;
use crate::sim_math::SimMath;
use crate::snapshot_field::Snapshot;
use crate::surfaces::Surfaces;
use crate::ticks::Ticks;
use crate::vec2::Vec2;
use crate::vec3::Vec3;
use std::sync::Arc;

/// The dodge for one bot's profile: from the nearest crate ahead, within what it slides in the
/// bot's reaction and stopping time plus the edge margin, passing within a body's radius plus that
/// margin. It knows nothing of edges: the brain keeps them after it.
#[derive(Clone, Debug)]
pub struct CargoDodge {
    profile: Arc<BotProfile>,
    rules: Arc<BrawlRules>,
    /// The layout's cargo: each crate's grip, against the deck's slope; and the crates worth stepping out of the way of, by index.
    cargo: Vec<ShipProp>,
    dodged: Vec<i32>,
}

impl CargoDodge {
    pub fn new(profile: Arc<BotProfile>, rules: Arc<BrawlRules>, cargo: Vec<ShipProp>) -> Self {
        let dodged = cargo
            .iter()
            .enumerate()
            .filter(|(_, prop)| {
                let kind = prop.prop_kind().expect("a cargo prop's kind");
                kind.solid && !kind.harmless
            })
            .map(|(index, _)| index as i32)
            .collect();
        CargoDodge {
            profile,
            rules,
            cargo,
            dodged,
        }
    }

    /// The unit walk out of the path of the nearest crate in a snapshot coming at a bot reckoned at a point, under a pose, on its surfaces; zero for none, and always for a tier that does not dodge cargo.
    pub fn way_out(
        &self,
        seen: &Snapshot,
        now_pos: Vec3,
        pose: &Arc<ShipPose>,
        surfaces: &Surfaces,
    ) -> Vec2 {
        if !self.profile.dodges_cargo {
            return Vec2::ZERO;
        }

        let reaction_s = self.profile.reaction_ticks as f64 * Ticks::SECONDS_PER_TICK;
        let lead_s = reaction_s + (self.rules.walk_speed / self.rules.ground_friction);
        let clearance = self.rules.body_radius + self.profile.edge_margin_m;
        let gravity = pose.ship_gravity(self.rules.gravity);
        let pull = Vec2::new(gravity.x, gravity.z) * reaction_s;
        let slope = pose.slope_deg();
        let mut dodge = Vec2::ZERO;
        let mut nearest = f64::INFINITY;
        let entries = snap::records(seen, "props");
        for &index in &self.dodged {
            let entry = &entries[index as usize];
            let state = snap::int(entry, "state");
            if state == PropBody::Lost as i32 {
                continue;
            }

            let vel = snap::vec3(entry, "vel");
            let mut path = Vec2::new(vel.x, vel.z);
            if state == PropBody::Grounded as i32
                && slope > self.cargo[snap::int(entry, "prop") as usize].grip_angle_deg
            {
                path = path + pull;
            }

            let pos = snap::vec3(entry, "pos");
            if path == Vec2::ZERO || SimMath::abs(pos.y - now_pos.y) >= self.rules.body_height {
                continue;
            }

            let now = pos + (Vec3::new(path.x, 0.0, path.y) * reaction_s);
            let offset = Vec2::new(now_pos.x - now.x, now_pos.z - now.z);
            let way = path.normalized();
            let ahead = offset.dot(way);
            let aside = offset - (way * ahead);
            if ahead <= 0.0 || ahead > (path.length() * lead_s) + self.profile.edge_margin_m {
                continue;
            }

            if aside.length() >= clearance || ahead >= nearest {
                continue;
            }

            // Behind a wall from the bot, at a body's middle, it slides into the wall.
            let middle = Vec3::new(0.0, self.rules.body_height * 0.5, 0.0);
            if !surfaces.line_of_sight(pos + middle, now_pos + middle, pose) {
                continue;
            }

            nearest = ahead;
            dodge = if aside != Vec2::ZERO {
                aside.normalized()
            } else {
                way.orthogonal()
            };
        }

        dodge
    }
}
