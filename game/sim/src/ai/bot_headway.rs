//! Whether a walking bot gets anywhere: a body's radius from each of its last places of headway.

use crate::brawl_rules::BrawlRules;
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
}

impl BotHeadway {
    pub const BEEN: i32 = 2;

    /// Times gone round with no headway before it asks whether it is wedged (ADR 0252).
    pub const NOWHERE: i32 = 2;

    pub fn new(rules: Arc<BrawlRules>) -> Self {
        BotHeadway {
            radius: rules.body_radius,
            been_at: Vec::new(),
            since: 0,
            rounds: 0,
        }
    }

    /// `walking`: it has meant to walk since its view of `tick` could show it.
    pub fn saw(&mut self, at: Vec3, walking: bool, tick: i32) {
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
        tick - self.since
    }

    /// Whether through the rooms this time, having gone by the floor the last.
    pub fn goes_round(&mut self, tick: i32) -> bool {
        self.since = tick;
        self.rounds += 1;
        self.rounds % 2 == 0
    }

    pub fn gets_nowhere(&self) -> bool {
        self.rounds >= Self::NOWHERE
    }

    fn comes_on(&self, at: Vec3) -> bool {
        self.been_at
            .iter()
            .all(|place| Vec2::new(at.x - place.x, at.z - place.z).length() >= self.radius)
    }
}
