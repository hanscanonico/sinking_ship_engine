//! What a shove would do to a body, and a bot's own footing against one; it rolls no stream.

use crate::ai::bot_footing::BotFooting;
use crate::ai::bot_view::BotView;
use crate::ai::snap;
use crate::brawl_rules::BrawlRules;
use crate::player_state::PlayerBody;
use crate::shared::Shared;
use crate::ship_pose::ShipPose;
use crate::sim_math::SimMath;
use crate::snapshot_field::Snapshot;
use crate::surfaces::Surfaces;
use crate::ticks::Ticks;
use crate::vec2::Vec2;
use crate::vec3::Vec3;
use std::sync::Arc;

/// A body where a shove would meet it.
#[derive(Clone, Copy, Debug)]
pub struct Struck {
    pub at: Vec3,
    pub surface: i32,
    /// Just off its feet, a shove moves it and does not stagger it (BrawlRules.stagger_guard).
    pub guarded: bool,
}

/// The shove that would put a body over an edge or a railing.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Throw {
    /// Looking this way: straight at it, or off its middle to send it aside.
    Quick(Vec2),
    Charged,
}

pub struct BotThrows {
    seat: i32,
    piece: i32,
    rules: Arc<BrawlRules>,
    footing: Shared<BotFooting>,
    surfaces: Shared<Surfaces>,
}

impl BotThrows {
    /// Past the autoaim's cone, inside the shove's: the body goes where the shover looks.
    const ASIDE_DEG: f64 = 34.0;

    /// Metres a railing is looked for by along a throw.
    const RAIL_STEP: f64 = 0.2;

    /// Metres a throw must have to spare: a body set down at the very edge stands.
    const SHORT_BY: f64 = 0.15;

    /// Of the way off a line of attack, tried in turn: round it, then back past it.
    const STEPS_ASIDE: [f64; 6] = [90.0, -90.0, 135.0, -135.0, 60.0, -60.0];

    pub fn new(
        seat: i32,
        piece: i32,
        rules: Arc<BrawlRules>,
        footing: Shared<BotFooting>,
        surfaces: Shared<Surfaces>,
    ) -> Self {
        BotThrows {
            seat,
            piece,
            rules,
            footing,
            surfaces,
        }
    }

    /// Where a seen body is `ticks` on, slowed by its stagger; on `share` of its way.
    pub fn ahead(&self, entry: &Snapshot, ticks: i32, share: f64) -> Vec3 {
        let pos = snap::vec3(entry, "pos");
        let vel = snap::vec3(entry, "vel");
        let planar = Vec2::new(vel.x, vel.z);
        let mut time = ticks as f64 * Ticks::SECONDS_PER_TICK;
        let mut slowed = 0.0;
        if snap::int(entry, "stagger") > 0 {
            slowed = self.rules.stagger_friction;
            time = SimMath::min(time, planar.length() / slowed);
        }

        let gone = (planar * time) - (planar.normalized() * (0.5 * slowed * time * time));
        pos + (Vec3::new(gone.x, 0.0, gone.y) * share)
    }

    pub fn struck(&self, entry: &Snapshot, at: Vec3, tick: i32) -> Struck {
        let staggered_at = snap::int(entry, "staggered_at");
        let guard = Ticks::from_seconds(self.rules.stagger_guard);
        Struck {
            at,
            surface: snap::surface_on(entry, self.piece),
            guarded: snap::int(entry, "stagger") == 0
                && staggered_at >= 0
                && tick - staggered_at < guard,
        }
    }

    /// Metres to a stop, and its speed squared left after `gone` of them.
    fn carried(&self, speed: f64, guarded: bool, pull: f64) -> f64 {
        let stops = SimMath::max(self.rules.ground_friction - pull, 1.0);
        if guarded {
            return speed * speed / (2.0 * stops);
        }

        let slows = SimMath::max(self.rules.stagger_friction - pull, 0.0);
        let after = speed - (slows * self.rules.stagger);
        if after <= 0.0 {
            return speed * speed / (2.0 * slows);
        }

        ((speed + after) * 0.5 * self.rules.stagger) + (after * after / (2.0 * stops))
    }

    fn speed_after(&self, speed: f64, guarded: bool, pull: f64, gone: f64) -> f64 {
        let stops = self.rules.ground_friction - pull;
        let slows = self.rules.stagger_friction - pull;
        let (mut speed, mut left) = (speed, gone);
        if !guarded {
            let after = SimMath::max(speed - (slows * self.rules.stagger), 0.0);
            let staggers = (speed + after) * 0.5 * self.rules.stagger;
            if left <= staggers {
                return SimMath::sqrt(SimMath::max((speed * speed) - (2.0 * slows * left), 0.0));
            }

            speed = after;
            left -= staggers;
        }

        SimMath::sqrt(SimMath::max((speed * speed) - (2.0 * stops * left), 0.0))
    }

    pub fn sends(&self, body: &Struck, way: Vec2, speed: f64, pose: &Arc<ShipPose>) -> bool {
        self.sent_over(body, way, speed, pose) < f64::INFINITY
    }

    /// Metres to the open edge, the water or the railing it vaults a shove sends it over; INF: none.
    pub fn sent_over(&self, body: &Struck, way: Vec2, speed: f64, pose: &Arc<ShipPose>) -> f64 {
        let gravity = pose.ship_gravity(self.rules.gravity);
        let pull = if pose.slope_deg() > self.rules.grip_angle_deg {
            Vec2::new(gravity.x, gravity.z).dot(way)
        } else {
            0.0
        };
        let carry = self.carried(speed, body.guarded, pull) - Self::SHORT_BY;
        let footing = self.footing.borrow();
        let edge = footing.edge_toward(body.at, body.surface, way, carry, pose, true);
        if edge == f64::INFINITY {
            return edge;
        }

        let surfaces = self.surfaces.borrow();
        let mut gone = 0.0;
        while gone < edge {
            gone = SimMath::min(gone + Self::RAIL_STEP, edge);
            let to = body.at + (Vec3::new(way.x, 0.0, way.y) * gone);
            if surfaces.railed(body.at, to, body.surface, &self.rules) {
                let run = SimMath::max(gone - self.rules.body_radius, 0.0);
                let meets = self.speed_after(speed, body.guarded, pull, run);
                return if meets >= self.rules.vault_speed {
                    gone
                } else {
                    f64::INFINITY
                };
            }
        }

        edge
    }

    /// `None` where no shove would; a charge only where `may_charge`.
    pub fn throw(
        &self,
        from: Vec3,
        body: &Struck,
        strength: f64,
        may_charge: bool,
        pose: &Arc<ShipPose>,
    ) -> Option<Throw> {
        let at = Vec2::new(body.at.x - from.x, body.at.z - from.z).normalized();
        if at == Vec2::ZERO {
            return None;
        }

        let quick = self.rules.knockback * strength;
        for aside in [0.0, Self::ASIDE_DEG, -Self::ASIDE_DEG] {
            let way = at.rotated(SimMath::deg_to_rad(aside));
            if self.sends(body, way, quick, pose) {
                return Some(Throw::Quick(way));
            }
        }

        let charged = self.rules.charged_knockback * strength;
        (may_charge && self.sends(body, at, charged, pose)).then_some(Throw::Charged)
    }

    /// Away from every edge a shove could put it over from here, the nearer the more; zero, safe.
    pub fn inboard(&self, me: &Snapshot, now_pos: Vec3, pose: &Arc<ShipPose>) -> Vec2 {
        let mine = Struck {
            at: now_pos,
            surface: snap::int(me, "surface"),
            guarded: false,
        };
        let carry = self.carried(self.rules.knockback, false, 0.0);
        let mut push = Vec2::ZERO;
        for index in 0..BotFooting::PROBES {
            let way = BotFooting::probe(index);
            let edge = self.sent_over(&mine, way, self.rules.knockback, pose);
            if edge < f64::INFINITY {
                push = push - (way * SimMath::max(1.0 - (edge / carry), 0.2));
            }
        }

        push.limit_length(1.0)
    }

    /// The way off the line of a seat within `reach` whose shove would throw it; none, safe.
    pub fn off_the_line(
        &self,
        seen: &Snapshot,
        me: &Snapshot,
        now_pos: Vec3,
        reach: f64,
        pose: &Arc<ShipPose>,
    ) -> Option<Vec2> {
        let mine = |at: Vec3| Struck {
            at,
            surface: snap::int(me, "surface"),
            guarded: false,
        };
        let mut nearest = reach;
        let mut line = None;
        for entry in snap::records(seen, "seats").iter() {
            if snap::int(entry, "seat") == self.seat
                || snap::int(entry, "state") != PlayerBody::Grounded as i32
                || snap::int(entry, "stagger") > 0
                || entry.contains_key(BotView::REMEMBERED)
                || snap::int(entry, "piece") != self.piece
            {
                continue;
            }

            let pos = snap::vec3(entry, "pos");
            let off = Vec2::new(now_pos.x - pos.x, now_pos.z - pos.z);
            let near = off.length() - (self.rules.body_radius * 2.0);
            if near >= nearest || SimMath::abs(now_pos.y - pos.y) >= self.rules.body_height {
                continue;
            }

            let way = off.normalized();
            if way != Vec2::ZERO && self.sends(&mine(now_pos), way, self.rules.knockback, pose) {
                nearest = near;
                line = Some((pos, way));
            }
        }

        let (pos, way) = line?;
        let stride = self.rules.body_radius * 2.0;
        let footing = self.footing.borrow();
        let safe = Self::STEPS_ASIDE.iter().find_map(|&turn| {
            let step = way.rotated(SimMath::deg_to_rad(turn));
            let step = footing.clear_heading(now_pos, step, &[], &[]);
            let there = now_pos + (Vec3::new(step.x, 0.0, step.y) * stride);
            let line = Vec2::new(there.x - pos.x, there.z - pos.z).normalized();
            let thrown = self.sends(&mine(there), line, self.rules.knockback, pose);
            (!thrown).then_some(step)
        });
        safe.or(Some(-way))
    }
}
