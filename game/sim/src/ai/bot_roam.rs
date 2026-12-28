//! Where a bot walks of its own accord: round her rooms and decks, a stop at a time.

use crate::ai::bot_bonuses::BotBonuses;
use crate::ai::bot_profile::BotProfile;
use crate::ai::bot_temper::BotTemper;
use crate::ai::snap;
use crate::ai::walk_graph::WalkGraph;
use crate::ai::walk_search::WalkSearch;
use crate::brawl_rules::BrawlRules;
use crate::player_state::PlayerBody;
use crate::seed_streams::SeedStreams;
use crate::shared::Shared;
use crate::ship_pose::ShipPose;
use crate::sim_math::SimMath;
use crate::sim_rng::SimRng;
use crate::snapshot_field::Snapshot;
use crate::surfaces::{ObstacleBody, Surfaces};
use crate::ticks::Ticks;
use crate::vec2::Vec2;
use crate::vec3::{flat, Vec3};
use indexmap::IndexMap;
use std::sync::Arc;

#[derive(Clone, Copy)]
struct Stop {
    at: Vec3,
    /// The tick it was last done with, -1 for never.
    been: i32,
}

/// It goes to stops it has not been at first, then to the one it left longest ago.
pub struct BotRoam {
    seat: i32,
    graph: Shared<WalkGraph>,
    profile: Arc<BotProfile>,
    rules: Arc<BrawlRules>,
    /// Its own stream: the brain's draws stay the same with a roam or without.
    rng: SimRng,
    /// By zone, found as each first comes in reach.
    stops: IndexMap<i32, Vec<Stop>>,
    going_to: Option<(i32, usize)>,
    /// Ticks it has walked at this stop, other intents' left out, and when it last looked.
    walked: i32,
    looked_at: i32,
    /// Till when it stands at the stop it has come to, -1 for not there.
    rests_till: i32,
    looks: Vec2,
    /// With nowhere to go, when it looks again.
    again_at: i32,
}

impl BotRoam {
    const NEAR_M: f64 = 0.8;

    /// Another this near a stop has it: a bot that roams goes where the others are not.
    const TAKEN_M: f64 = 6.0;

    /// Hiding: metres past which others are far enough, those walls are worth, and a walk's share.
    const FAR_M: f64 = 20.0;
    const WALLS_M: f64 = 4.0;
    const WALK_SHARE: f64 = 0.2;

    const GIVE_UP: i32 = Ticks::RATE * 20;
    const AGAIN: i32 = Ticks::RATE;

    /// A stop it left, there or never reached, it goes to no sooner than this.
    const LET_BE: i32 = Ticks::RATE * 20;
    const RESTS: (i32, i32) = (Ticks::RATE / 2, Ticks::RATE * 3);

    pub fn new(
        seat: i32,
        graph: Shared<WalkGraph>,
        profile: Arc<BotProfile>,
        rules: Arc<BrawlRules>,
        brains: &SimRng,
    ) -> Self {
        BotRoam {
            seat,
            graph,
            profile,
            rules,
            rng: SeedStreams::derive(brains.seed(), "roam"),
            stops: IndexMap::new(),
            going_to: None,
            walked: 0,
            looked_at: 0,
            rests_till: -1,
            looks: Vec2::ZERO,
            again_at: 0,
        }
    }

    /// Other floors, other zones: every stop is found again.
    pub fn stand_on(&mut self, graph: Shared<WalkGraph>) {
        self.graph = graph;
        self.stops.clear();
        self.going_to = None;
        self.rests_till = -1;
    }

    pub fn zone(&self) -> i32 {
        self.going_to.map_or(WalkGraph::NONE, |(zone, _)| zone)
    }

    pub fn stop(&self) -> Option<Vec3> {
        self.going_to.map(|(zone, at)| self.stops[&zone][at].at)
    }

    /// The way it looks while it stands at a stop.
    pub fn looks(&self) -> Option<Vec2> {
        (self.rests_till != -1).then_some(self.looks)
    }

    /// `going`: it is what the bot does now; roam_weight with a stop to go to, else 0.
    pub fn choose(
        &mut self,
        seen: &Snapshot,
        me: &Snapshot,
        found: &mut WalkSearch,
        pose: &Arc<ShipPose>,
        bonuses: &BotBonuses,
        (going, stalled, under): (bool, bool, f64),
    ) -> f64 {
        let tick = snap::int(seen, "tick");
        let since = tick - self.looked_at;
        self.looked_at = tick;
        if self.profile.roam_weight == 0.0 || under >= BotTemper::UNTIL {
            self.going_to = None;
            self.rests_till = -1;
            return 0.0;
        }

        // Off a step or in a jump it keeps its stop: no floor to search from says nothing of it.
        if found.is_empty() || snap::int(me, "state") != PlayerBody::Grounded as i32 {
            return self.score();
        }

        if going {
            self.walked += since;
        }

        let my_pos = snap::vec3(me, "pos");
        let found_out = self.hides()
            && self.rests_till != -1
            && self.nearest_other(seen, my_pos) < self.profile.keep_off_m;
        if found_out || self.is_done(my_pos, found, pose, bonuses, stalled, tick) {
            self.leave(tick);
        }

        if self.going_to.is_none() && tick >= self.again_at {
            self.again_at = tick + Self::AGAIN;
            self.pick(seen, me, found, pose, bonuses);
        }

        self.score()
    }

    fn score(&self) -> f64 {
        if self.going_to.is_some() {
            self.profile.roam_weight
        } else {
            0.0
        }
    }

    fn is_done(
        &mut self,
        my_pos: Vec3,
        found: &mut WalkSearch,
        pose: &Arc<ShipPose>,
        bonuses: &BotBonuses,
        stalled: bool,
        tick: i32,
    ) -> bool {
        let (Some((zone, _)), Some(stop)) = (self.going_to, self.stop()) else {
            return false;
        };
        let clear = {
            let graph = self.graph.borrow();
            found.reaches(zone) && bonuses.clear(&graph, found, zone, stop, pose)
        };
        if !clear {
            return true;
        }

        let level = SimMath::abs(my_pos.y - stop.y) < self.rules.body_height;
        let off = if level {
            flat(my_pos, stop)
        } else {
            f64::INFINITY
        };
        if self.rests_till != -1 {
            if off > Self::NEAR_M * 2.0 {
                // Shoved off it, or gone after something else: it walks back.
                self.rests_till = -1;
                self.walked = 0;
                return false;
            }

            return !self.hides() && tick >= self.rests_till;
        }

        if off < Self::NEAR_M {
            let (least, most) = Self::RESTS;
            self.rests_till = tick + self.rng.randi_range(least, most);
            self.looks = Vec2::from_angle(self.rng.randf() * SimMath::TAU);
            return false;
        }

        stalled || self.walked >= Self::GIVE_UP
    }

    /// One that keeps off the others stays at its stop till somebody comes.
    fn hides(&self) -> bool {
        self.profile.keep_off_m > 0.0
    }

    fn leave(&mut self, tick: i32) {
        if let Some((zone, at)) = self.going_to.take() {
            self.stops[&zone][at].been = tick;
        }

        self.rests_till = -1;
        self.again_at = tick;
    }

    fn pick(
        &mut self,
        seen: &Snapshot,
        me: &Snapshot,
        found: &mut WalkSearch,
        pose: &Arc<ShipPose>,
        bonuses: &BotBonuses,
    ) {
        let my_pos = snap::vec3(me, "pos");
        let tick = snap::int(seen, "tick");
        let reached = found.reached().to_vec();
        let mut best = f64::NEG_INFINITY;
        let mut fit: Vec<(i32, usize)> = Vec::new();
        for (zone, &reach) in reached.iter().enumerate() {
            let zone = zone as i32;
            if reach == 0 {
                continue;
            }

            let walked = found.cost_to(zone, self.profile.roam_m);
            if walked == f64::INFINITY {
                continue;
            }

            if self.graph.borrow_mut().doomed(zone, pose) {
                continue;
            }

            if !self.stops.contains_key(&zone) {
                let stops = self.find_stops(zone);
                self.stops.insert(zone, stops);
            }

            let graph = self.graph.borrow();
            for (at, stop) in self.stops[&zone].iter().enumerate() {
                let others = self.nearest_other(seen, stop.at);
                let score = if self.hides() {
                    let walls = if graph.room_of(zone) == WalkGraph::NONE {
                        0.0
                    } else {
                        Self::WALLS_M
                    };
                    SimMath::min(others, Self::FAR_M) + walls - (walked * Self::WALK_SHARE)
                } else {
                    -f64::from(stop.been)
                };
                let left_lately = stop.been != -1 && tick - stop.been < Self::LET_BE;
                if score < best
                    || left_lately
                    || others < Self::TAKEN_M
                    || flat(stop.at, my_pos) < Self::NEAR_M * 2.0
                    || !bonuses.clear(&graph, found, zone, stop.at, pose)
                {
                    continue;
                }

                if score > best {
                    best = score;
                    fit.clear();
                }

                fit.push((zone, at));
            }
        }

        if fit.is_empty() {
            return;
        }

        let drawn = self.rng.randi_range(0, fit.len() as i32 - 1) as usize;
        self.going_to = Some(fit[drawn]);
        self.walked = 0;
    }

    /// Metres from `at` to the nearest other seat it knows of on her.
    fn nearest_other(&self, seen: &Snapshot, at: Vec3) -> f64 {
        let mut nearest = f64::INFINITY;
        for entry in snap::records(seen, "seats").iter() {
            if snap::int(entry, "seat") != self.seat
                && !snap::flag(entry, "out")
                && snap::int(entry, "state") != PlayerBody::Swimming as i32
            {
                nearest = SimMath::min(nearest, snap::vec3(entry, "pos").distance_to(at));
            }
        }

        nearest
    }

    /// Those of a zone a body can stand at.
    fn find_stops(&self, zone: i32) -> Vec<Stop> {
        let graph = self.graph.borrow();
        let surfaces = graph.surfaces();
        let surfaces = surfaces.borrow();
        graph
            .stops(zone)
            .into_iter()
            .filter(|&at| {
                let on = surfaces.under(at, self.rules.step_height, Surfaces::NONE);
                let body = ObstacleBody::on_foot(at, self.rules.body_radius, &self.rules);
                on != Surfaces::NONE
                    && graph.zone_at(at, on) == zone
                    && !surfaces.any_obstacle(&body)
            })
            .map(|at| Stop { at, been: -1 })
            .collect()
    }
}
