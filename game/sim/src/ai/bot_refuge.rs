//! A bot's refuge once the ship founders: the reachable zone standing highest now, marked down by
//! how fast it has seen the water rise under it (seen, never foreseen), kept through a lurch; and
//! where a bot below decks wades to when every dry way leads to floors going under.

use crate::ai::bot_profile::BotProfile;
use crate::ai::walk_graph;
use crate::ai::walk_graph::{LowestSeen, WalkGraph};
use crate::ai::walk_search::WalkSearch;
use crate::shared::Shared;
use crate::ship_pose::ShipPose;
use crate::sim_math::SimMath;
use crate::ticks::Ticks;
use crate::vec3::Vec3;
use std::sync::Arc;

/// A bot's refuge: kept unless another would stand refuge_keep_m higher.
pub struct BotRefuge {
    graph: Shared<WalkGraph>,
    window: i32,
    rise_seconds: f64,
    keep: f64,
    clear_by: f64,
    margin: f64,
    /// The poses the bot saw a window ago and at its latest look, and the ticks it saw them on (-1 for not yet): a zone's floor over its water under each is read off them as it is weighed.
    then: Option<LowestSeen>,
    then_tick: i32,
    now: Option<LowestSeen>,
    now_tick: i32,
    /// How many zones it has marked down by the water seen rising: what a test counts.
    marked: u64,
}

impl BotRefuge {
    pub fn new(graph: Shared<WalkGraph>, profile: Arc<BotProfile>) -> Self {
        BotRefuge {
            graph,
            window: Ticks::from_seconds(profile.refuge_window_s),
            rise_seconds: profile.refuge_rise_s,
            keep: profile.refuge_keep_m,
            clear_by: profile.climb_margin_m,
            margin: profile.refuge_margin_m,
            then: None,
            then_tick: -1,
            now: None,
            now_tick: -1,
            marked: 0,
        }
    }

    /// The refuge for a bot whose search is found, seeing a pose as it stood on a tick, its refuge till now kept (WalkGraph.None for none).
    pub fn choose(
        &mut self,
        found: &mut WalkSearch,
        pose: &Arc<ShipPose>,
        tick: i32,
        kept: i32,
    ) -> i32 {
        self.look(pose, tick);
        let mut best = WalkGraph::NONE;
        let mut best_height = f64::NEG_INFINITY;
        let mut kept_height = f64::NEG_INFINITY;
        let reached = found.reached().to_vec();
        let graph = self.graph.clone();
        let mut graph = graph.borrow_mut();

        // A rise is never under 0, so a zone marked down stands no higher than it stands:
        // one no higher than the best so far cannot be the best, and is not marked down.
        let only_down = self.rise_seconds >= 0.0;
        for (zone, &reach) in reached.iter().enumerate() {
            let zone = zone as i32;
            if reach == 0 || graph.doomed(zone, pose) {
                continue;
            }

            let stands = graph.world_height(zone, pose);
            let higher = stands > best_height;
            if only_down && zone != kept && !higher {
                continue;
            }

            let height = stands - (self.rise(&graph, zone) * self.rise_seconds);
            if zone == kept {
                kept_height = height;
            }

            if height > best_height {
                best = zone;
                best_height = height;
            }
        }

        if kept_height > f64::NEG_INFINITY
            && (pose.lurch != 0.0 || best_height <= kept_height + self.keep)
        {
            return kept;
        }

        best
    }

    /// The wade out (WalkGraph.WadeOut) to the nearest floor climb_margin_m out of the water, when
    /// neither its own floor nor its refuge is; or, `onward` (wading for a goal not its zone), on
    /// through the water on the way. Empty when it need not, or has no way.
    pub fn wade_out(
        &self,
        zone: i32,
        at: Vec3,
        surface: i32,
        pose: &Arc<ShipPose>,
        refuge: i32,
        onward: bool,
    ) -> Vec<walk_graph::Portal> {
        let mut graph = self.graph.borrow_mut();
        if zone == WalkGraph::NONE || graph.floor_height(zone, at, pose) >= self.clear_by {
            return Vec::new();
        }

        let trapped = refuge != WalkGraph::NONE
            && graph.room_of(refuge) != WalkGraph::NONE
            && graph.lowest_above_water(refuge, pose) < self.clear_by;
        if !trapped && !onward {
            return Vec::new();
        }

        graph.wade_out(at, surface, pose, self.clear_by)
    }

    /// Whether a portal on legs has an end lower than below — how high above its water under a pose the bot's feet stand — and within refuge_margin_m of its own water: the way dips toward the water and will be under before the bot is through. A way along its own floor is that floor's to answer for.
    pub fn going_under(
        &self,
        legs: &[walk_graph::Portal],
        pose: &Arc<ShipPose>,
        below: f64,
    ) -> bool {
        for leg in legs {
            // Its entry, then its exit.
            for end in [leg.entry, leg.exit] {
                let height = pose.above_water(end);
                if height < below && height < self.margin {
                    return true;
                }
            }
        }

        false
    }

    /// How many zones it has marked down by the water it saw rise, over every choice it made.
    #[doc(hidden)]
    pub fn marked_down(&self) -> u64 {
        self.marked
    }

    /// How fast the lowest point of a zone has come nearer the water over the window, in metres a second: 0 until a window has been looked over, or where the water fell back.
    fn rise(&mut self, graph: &WalkGraph, zone: i32) -> f64 {
        if self.then_tick < 0 || self.now_tick <= self.then_tick {
            return 0.0;
        }

        let (Some(then), Some(now)) = (&self.then, &self.now) else {
            return 0.0;
        };
        self.marked += 1;
        let seconds = Ticks::to_seconds(self.now_tick - self.then_tick);
        let fell = graph.lowest_under(zone, then) - graph.lowest_under(zone, now);
        SimMath::max(fell / seconds, 0.0)
    }

    /// Looks at her under a pose, once a tick, the window's start moved on to the latest look once the window has passed. The pose is kept, not every zone's floor over its water under it: a liner on end has zones by the ten thousand, and a choice weighs a few.
    fn look(&mut self, pose: &Arc<ShipPose>, tick: i32) {
        if tick == self.now_tick {
            return;
        }

        if self.now_tick >= 0 && (self.then_tick < 0 || tick - self.then_tick >= self.window) {
            // The latest look becomes the window's start.
            self.then = self.now.take();
            self.then_tick = self.now_tick;
        }

        self.now = Some(self.graph.borrow().lowest_seen(pose));
        self.now_tick = tick;
    }
}
