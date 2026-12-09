//! Whether a bot walking gets anywhere, as its thinks see it: headway is standing a body's radius
//! from each of the last places it made headway at, so jiggling at a wall or pacing between two
//! spots is none. Stalled long enough, its brain goes round by the floor, then through the rooms.

use crate::brawl_rules::BrawlRules;
use crate::vec2::Vec2;
use crate::vec3::Vec3;
use std::sync::Arc;

/// A bot's headway as its thinks see it. Several last places, not one, catch a bot pacing to and
/// fro at a pocket's end: one did so on the Titanic's boat deck for six minutes.
#[derive(Clone, Debug)]
pub struct BotHeadway {
    radius: f64,
    been_at: Vec<Vec3>,
    since: i32,
    /// How many times it has gone round since it last made headway.
    rounds: i32,
}

impl BotHeadway {
    /// The places of its last headway it must be clear of to make more.
    pub const BEEN: i32 = 2;

    pub fn new(rules: Arc<BrawlRules>) -> Self {
        BotHeadway {
            radius: rules.body_radius,
            been_at: Vec::new(),
            since: 0,
            rounds: 0,
        }
    }

    /// One think: the bot stands at a point as its view of a tick shows it, walking when it has meant to walk since its view could show it.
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

    /// How many ticks, at a tick, it has walked without headway.
    pub fn stalled_for(&self, tick: i32) -> i32 {
        tick - self.since
    }

    /// It goes round from a tick, with time for that to get it somewhere: whether through the rooms beside its deck this time, having gone by the floor the last.
    pub fn goes_round(&mut self, tick: i32) -> bool {
        self.since = tick;
        self.rounds += 1;
        self.rounds % 2 == 0
    }

    /// Whether a point is a body's radius or more from every place the bot was last seen at.
    fn comes_on(&self, at: Vec3) -> bool {
        self.been_at
            .iter()
            .all(|place| Vec2::new(at.x - place.x, at.z - place.z).length() >= self.radius)
    }
}
