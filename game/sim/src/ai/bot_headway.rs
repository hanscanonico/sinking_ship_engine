//! Whether a walking bot gets anywhere: off each of its last places, and off where it paces.

use crate::brawl_rules::BrawlRules;
use crate::ticks::Ticks;
use crate::vec2::Vec2;
use crate::vec3::Vec3;
use std::sync::Arc;

/// Several last places, not one: a bot paced a pocket's end on the Titanic's boat deck for 6 min.
#[derive(Clone, Debug)]
pub struct BotHeadway {
    radius: f64,
    been_at: Vec<Vec3>,
    since: i32,
    /// Times gone round since it last made headway.
    rounds: i32,
    /// To and fro it is a body's radius off its last places for good: how long it has been here.
    paces_at: Vec3,
    paces_since: i32,
}

impl BotHeadway {
    const BEEN: i32 = 2;

    /// Body's radii round one place, and the seconds of walk in it, that are pacing: at a walk, 15 m.
    const PACES: f64 = 5.0;
    const PACES_S: f64 = 3.0;

    pub fn new(rules: Arc<BrawlRules>) -> Self {
        BotHeadway {
            radius: rules.body_radius,
            been_at: Vec::new(),
            since: 0,
            rounds: 0,
            paces_at: Vec3::INF,
            paces_since: 0,
        }
    }

    /// `walking`: it has meant to walk since its view of `tick` could show it.
    pub fn saw(&mut self, at: Vec3, walking: bool, tick: i32) {
        let off = Vec2::new(at.x - self.paces_at.x, at.z - self.paces_at.z).length();
        if !walking || self.paces_at == Vec3::INF || off >= self.radius * Self::PACES {
            self.paces_at = at;
            self.paces_since = tick;
        }

        if !walking {
            self.been_at.clear();
        } else if !self.comes_on(at) {
            return;
        }

        if self.been_at.len() as i32 == Self::BEEN {
            self.been_at.remove(0);
        }

        self.been_at.push(at);
        self.since = tick;
        self.rounds = 0;
    }

    pub fn stalled_for(&self, tick: i32) -> i32 {
        let paces = tick - self.paces_since;
        if paces >= Ticks::from_seconds(Self::PACES_S) {
            return paces;
        }

        tick - self.since
    }

    /// Whether through the rooms this time, having gone by the floor the last.
    pub fn goes_round(&mut self, tick: i32) -> bool {
        self.since = tick;
        self.paces_since = tick;
        self.rounds += 1;
        self.rounds % 2 == 0
    }

    fn comes_on(&self, at: Vec3) -> bool {
        self.been_at
            .iter()
            .all(|place| Vec2::new(at.x - place.x, at.z - place.z).length() >= self.radius)
    }
}
