//! Where a bot stands now: its view shows it reaction_ticks ago, so it reckons on by its seen
//! velocity or, on its feet, by the walks it has sent since, which it knows. Nothing here rolls the
//! bot's stream.

use crate::ai::bot_footing::BotFooting;
use crate::ai::bot_profile::BotProfile;
use crate::brawl_rules::BrawlRules;
use crate::input_frame::InputFrame;
use crate::player_state::PlayerBody;
use crate::shared::Shared;
use crate::sim_math::SimMath;
use crate::snapshot_field::{SnapValue, Snapshot};
use crate::surfaces;
use crate::surfaces::RailBody;
use crate::surfaces::Surfaces;
use crate::ticks::Ticks;
use crate::vec2::Vec2;
use crate::vec3::Vec3;
use std::sync::Arc;

/// Where a bot stands now, asked of the footing and Surfaces of the floors it stands on (StandOn).
pub struct BotReckoning {
    rules: Arc<BrawlRules>,
    reaction_ticks: i32,
    footing: Option<Shared<BotFooting>>,
    surfaces: Option<Shared<Surfaces>>,
    /// The walks it has sent and the ticks it sent them on, for as long as its view lags: what it pressed and has yet to see itself do. A tick of -1 is none.
    sent_moves: Vec<Vec2>,
    sent_ticks: Vec<i32>,
    /// The railings that hold it at a tick it steps (Walked), found into this list tick after tick: read before the next is asked.
    held: Vec<surfaces::Contact>,
}

impl BotReckoning {
    pub fn new(profile: Arc<BotProfile>, rules: Arc<BrawlRules>) -> Self {
        let length = SimMath::max_i32(profile.reaction_ticks, 1) as usize;
        BotReckoning {
            rules,
            reaction_ticks: profile.reaction_ticks,
            footing: None,
            surfaces: None,
            sent_moves: vec![Vec2::ZERO; length],
            sent_ticks: vec![-1; length],
            held: Vec::new(),
        }
    }

    /// It stands on floors a footing reads, and their surfaces, from now.
    pub fn stand_on(&mut self, footing: Shared<BotFooting>, surfaces: Shared<Surfaces>) {
        self.footing = Some(footing);
        self.surfaces = Some(surfaces);
    }

    /// Keeps the walk a frame sends, on its tick: one it has yet to see itself make.
    pub fn sent(&mut self, frame: InputFrame) {
        let at = (frame.tick as usize) % self.sent_moves.len();
        self.sent_moves[at] = frame.move_vector();
        self.sent_ticks[at] = frame.tick;
    }

    /// Where the bot stands now, from where its view shows it: carried on by the velocity it was seen at. Its feet have risen or sunk with the walk, up a stair or onto the next deck.
    pub fn reckon(&self, me: &Snapshot) -> Vec3 {
        let seen_pos = Self::vec3_of(me, "pos");
        let my_vel = Self::vec3_of(me, "vel");
        let reaction_s = self.reaction_ticks as f64 * Ticks::SECONDS_PER_TICK;
        let mut now_pos = seen_pos + (Vec3::new(my_vel.x, 0.0, my_vel.z) * reaction_s);
        if Self::int_of(me, "surface") != Surfaces::NONE {
            let footing = self.footing.as_ref().expect("stood on a footing");
            now_pos = now_pos.with_y(footing.borrow().feet_at(seen_pos, now_pos));
        }

        now_pos
    }

    /// Where the bot stands now, on its feet, by the walks sent since its view's tick, each at full
    /// pace on its tick, held by every railing it meets (as by_steps is); position only. Otherwise,
    /// or with a wall across the walk, `reckoned`, by its seen velocity.
    pub fn by_walks(&self, me: &Snapshot, seen_tick: i32, reckoned: Vec3) -> Vec3 {
        self.stepped(me, seen_tick, reckoned, false)
    }

    /// As by_walks, but stepped as its feet take the walks (ground_accel, ground_friction), held by
    /// railings as the sim holds a body (Surfaces.RailContacts), on the side it came from, round a
    /// railing's end only once past it. Otherwise, or with a wall across the walk, `reckoned`.
    pub fn by_steps(&self, me: &Snapshot, seen_tick: i32, reckoned: Vec3) -> Vec3 {
        self.stepped(me, seen_tick, reckoned, true)
    }

    fn stepped(&self, me: &Snapshot, seen_tick: i32, reckoned: Vec3, eased: bool) -> Vec3 {
        if !Self::walking(me) {
            return reckoned;
        }

        let surfaces = self
            .surfaces
            .as_ref()
            .expect("stood on its surfaces")
            .borrow();
        let seen_pos = Self::vec3_of(me, "pos");
        let height = self.rules.height_at(&surfaces, seen_pos);
        let pace = self.pace(height);
        let at = self.walked(&surfaces, me, seen_tick, pace, eased);
        if surfaces.blocked(seen_pos, at, height, self.rules.step_height) {
            return reckoned;
        }

        at
    }

    /// Where the walks sent since its view's tick take it from where `me` was seen, at a pace.
    fn walked(
        &self,
        surfaces: &Surfaces,
        me: &Snapshot,
        seen_tick: i32,
        pace: f64,
        eased: bool,
    ) -> Vec3 {
        let seen_pos = Self::vec3_of(me, "pos");
        let seen_vel = Self::vec3_of(me, "vel");
        let dt = Ticks::SECONDS_PER_TICK;
        let mut surface = Self::int_of(me, "surface");
        let mut vel = Vec2::new(seen_vel.x, seen_vel.z);
        let mut at = seen_pos;
        let length = self.sent_ticks.len() as i32;
        for tick in seen_tick..seen_tick + length {
            let index = (tick % length) as usize;
            if self.sent_ticks[index] != tick {
                break;
            }

            let wish = self.sent_moves[index] * pace;
            if eased {
                let rate = if wish != Vec2::ZERO {
                    self.rules.ground_accel * self.own_pace()
                } else {
                    self.rules.ground_friction
                };
                vel = vel.move_toward(wish, rate * dt);
            } else {
                vel = wish;
            }

            let came = Vec2::new(at.x, at.z);
            at = at + (Vec3::new(vel.x, 0.0, vel.y) * dt);
            let radius = self.rules.body_radius;
            let railing = self.rules.railing_height;
            for held in surfaces.rail_contacts(
                &RailBody {
                    ship_point: at,
                    radius,
                    surface,
                    step: self.rules.step_height,
                    railing_height: railing,
                },
                Some(came),
                Some(&self.held),
            ) {
                at = at + (Vec3::new(held.normal.x, 0.0, held.normal.y) * held.depth);
                vel = vel + (held.normal * SimMath::max(-vel.dot(held.normal), 0.0));
            }

            let under = surfaces.under(at, self.rules.step_height, Surfaces::NONE);
            if under != Surfaces::NONE {
                surface = under;
                at = at.with_y(surfaces.height_at(under, at));
            }
        }

        at
    }

    fn walking(me: &Snapshot) -> bool {
        Self::int_of(me, "state") == PlayerBody::Grounded as i32
            && Self::int_of(me, "stagger") == 0
            && Self::int_of(me, "hitstop") == 0
    }

    fn pace(&self, height: f64) -> f64 {
        let walk = if height >= self.rules.body_height {
            self.rules.walk_speed
        } else {
            self.rules.crawl_speed
        };
        walk * self.own_pace()
    }

    /// Its paces' multiple by its own rules (SeatRules.pace: Sprint).
    fn own_pace(&self) -> f64 {
        self.footing
            .as_ref()
            .map_or(1.0, |footing| footing.borrow().seat_rules.pace)
    }

    fn int_of(me: &Snapshot, key: &str) -> i32 {
        match me.get(key) {
            Some(SnapValue::Int(value)) => *value,
            other => panic!("a seat's {key}: {other:?}"),
        }
    }

    fn vec3_of(me: &Snapshot, key: &str) -> Vec3 {
        match me.get(key) {
            Some(SnapValue::Vec3(value)) => *value,
            other => panic!("a seat's {key}: {other:?}"),
        }
    }
}
