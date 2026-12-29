//! A bot's refuge: the highest reachable zone, marked down by the water seen rising under it.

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

/// Kept through a lurch, or unless another would stand refuge_keep_m higher.
pub struct BotRefuge {
    graph: Shared<WalkGraph>,
    window: i32,
    rise_seconds: f64,
    keep: f64,
    clear_by: f64,
    margin: f64,
    /// What it saw a window ago and at its latest look; a tick of -1 is not yet.
    then: Option<LowestSeen>,
    then_tick: i32,
    now: Option<LowestSeen>,
    now_tick: i32,
    marked: u64,
    /// The tick the water last called it back up, and the one it stays up till.
    called: i32,
    stays: i32,
}

impl BotRefuge {
    /// Seconds within which a second call back up is of the same going down.
    const AGAIN_S: f64 = 10.0;

    /// Seconds it then stays up: the rule that sends it down and the one that calls it disagree.
    const STAYS_S: f64 = 8.0;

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
            called: -1,
            stays: -1,
        }
    }

    /// The water calls it back up: the second time in seconds, it is to stay there a while.
    pub fn calls_up(&mut self, tick: i32) {
        if self.called != -1 && tick - self.called < Ticks::from_seconds(Self::AGAIN_S) {
            self.stays = tick + Ticks::from_seconds(Self::STAYS_S);
        }

        self.called = tick;
    }

    pub fn stays_up(&self, tick: i32) -> bool {
        tick < self.stays
    }

    /// `kept`: its refuge till now, or WalkGraph::NONE.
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

        // A rise is never under 0: a zone no higher than the best so far need not be marked down.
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

    /// When its floor and refuge are both under, or `onward` (wading for a goal); empty for none.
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
        if zone == WalkGraph::NONE {
            return Vec::new();
        }

        // Up a stair its feet are clear before it is out: no way but back down is dry (ADR 0601).
        if !onward && graph.floor_height(zone, at, pose) >= self.clear_by {
            return Vec::new();
        }

        if refuge == WalkGraph::NONE {
            return graph.wade_up(at, surface, pose);
        }

        let trapped = graph.room_of(refuge) != WalkGraph::NONE
            && graph.lowest_above_water(refuge, pose) < self.clear_by;
        if !trapped && !onward {
            return Vec::new();
        }

        graph.wade_out(at, surface, pose, self.clear_by)
    }

    /// Whether a leg's end dips below its feet (`below`) to within refuge_margin_m of the water.
    pub fn going_under(
        &self,
        legs: &[walk_graph::Portal],
        pose: &Arc<ShipPose>,
        below: f64,
    ) -> bool {
        for leg in legs {
            for end in [leg.entry, leg.exit] {
                let height = pose.above_water(end);
                if height < below && height < self.margin {
                    return true;
                }
            }
        }

        false
    }

    #[doc(hidden)]
    pub fn marked_down(&self) -> u64 {
        self.marked
    }

    /// m/s the zone's lowest point neared the water over the window; 0 before one, or if it fell.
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

    /// Keeps the pose, not every zone's height: a liner on end has 10,000s of zones; a choice few.
    fn look(&mut self, pose: &Arc<ShipPose>, tick: i32) {
        if tick == self.now_tick {
            return;
        }

        if self.now_tick >= 0 && (self.then_tick < 0 || tick - self.then_tick >= self.window) {
            self.then = self.now.take();
            self.then_tick = self.now_tick;
        }

        self.now = Some(self.graph.borrow().lowest_seen(pose));
        self.now_tick = tick;
    }
}
