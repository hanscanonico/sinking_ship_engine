//! Out of a sliding crate's path; it remembers no tick, rolls no stream (ADR 0059).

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

/// Blind to edges: the brain keeps them after it.
#[derive(Clone, Debug)]
pub struct CargoDodge {
    profile: Arc<BotProfile>,
    rules: Arc<BrawlRules>,
    cargo: Vec<ShipProp>,
    dodged: Vec<i32>,
}

impl CargoDodge {
    /// Metres on, where what holds it is met.
    const HELD_M: f64 = 0.1;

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

    /// The unit walk out of the nearest oncoming crate's path; zero for none.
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

            if self.held(
                &self.cargo[snap::int(entry, "prop") as usize],
                pos,
                way,
                surfaces,
            ) {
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

    /// Against a rail or a wall that way it rolls at nobody, however steep she lies (ADR 0601).
    fn held(&self, prop: &ShipProp, pos: Vec3, way: Vec2, surfaces: &Surfaces) -> bool {
        let (step, railing) = (self.rules.step_height, self.rules.railing_height);
        let way = Vec3::new(way.x, 0.0, way.y);
        let on = surfaces.under(pos, step, Surfaces::NONE);
        let side = pos + way * (prop.radius + Self::HELD_M);
        surfaces.any_rail(pos + way * Self::HELD_M, prop.radius, on, step, railing)
            || surfaces.blocked(pos, side, prop.height, step)
    }
}
