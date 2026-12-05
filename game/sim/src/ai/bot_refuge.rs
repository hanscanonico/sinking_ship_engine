//! A bot's refuge once the ship founders (§5b.3, D10): of the zones it can reach, the one
//! standing highest now, marked down by how fast the water under it has come up toward it over
//! the bot's own view window — its floor over its water then against now, as the bot saw both —
//! times refuge_rise_s: seen, never foreseen. Nothing is extrapolated from her lean. A refuge
//! once made for is kept through a lurch — a swing, not the way she founders — and else unless
//! another would stand refuge_keep_m higher. And where a bot below deck wades to when every dry
//! way it has leads only to floors going under, and whether its way dips toward the water on
//! the way there.
//!
//! Ported from the C# `Ai/BotRefuge.cs`.

use crate::ai::bot_profile::BotProfile;
use crate::ai::walk_graph;
use crate::ai::walk_graph::WalkGraph;
use crate::ai::walk_search::WalkSearch;
use crate::shared::Shared;
use crate::ship_pose::ShipPose;
use crate::sim_math::SimMath;
use crate::ticks::Ticks;
use crate::vec3::Vec3;
use std::sync::Arc;

/// A bot's refuge once the ship founders (§5b.3, D10): of the zones it can reach, the one standing highest now, marked down by how fast the water under it has come up toward it over the bot's own view window — its floor over its water then against now, as the bot saw both — times refuge_rise_s: seen, never foreseen. Nothing is extrapolated from her lean. A refuge once made for is kept through a lurch — a swing, not the way she founders — and else unless another would stand refuge_keep_m higher. And where a bot below deck wades to when every dry way it has leads only to floors going under, and whether its way dips toward the water on the way there.
pub struct BotRefuge {
    graph: Shared<WalkGraph>,
    window: i32,
    rise_seconds: f64,
    keep: f64,
    clear_by: f64,
    margin: f64,
    /// Each zone's floor over its water as the bot saw it a window ago and at its latest look, and the ticks it saw them on; -1 for not yet.
    then: Vec<f64>,
    then_tick: i32,
    now: Vec<f64>,
    now_tick: i32,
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
            then: Vec::new(),
            then_tick: -1,
            now: Vec::new(),
            now_tick: -1,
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
        let mut graph = self.graph.borrow_mut();
        for (zone, &reach) in reached.iter().enumerate() {
            let zone = zone as i32;
            if reach == 0 || graph.doomed(zone, pose) {
                continue;
            }

            let height = graph.world_height(zone, pose) - (self.rise(zone) * self.rise_seconds);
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

    /// The wade out (WalkGraph.WadeOut) for a bot standing in a zone at a point on a surface under a pose, to the nearest floor climb_margin_m out of its water: its own floor not, and refuge — the best its dry ways reach — a room whose floor is not either; or, wading for a goal and not there yet, on through whatever water lies on the way. Empty when it need not, or has no way.
    pub fn wade_out(
        &self,
        zone: i32,
        at: Vec3,
        surface: i32,
        pose: &Arc<ShipPose>,
        refuge: i32,
        goal: i32,
        wading: bool,
    ) -> Vec<walk_graph::Portal> {
        let mut graph = self.graph.borrow_mut();
        if zone == WalkGraph::NONE || graph.floor_height(zone, at, pose) >= self.clear_by {
            return Vec::new();
        }

        let trapped = refuge != WalkGraph::NONE
            && graph.room_of(refuge) != WalkGraph::NONE
            && graph.lowest_above_water(refuge, pose) < self.clear_by;
        if !trapped && !(wading && goal != zone) {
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

    /// How fast the lowest point of a zone has come nearer the water over the window, in metres a second: 0 until a window has been looked over, or where the water fell back.
    fn rise(&self, zone: i32) -> f64 {
        if self.then_tick < 0 || self.now_tick <= self.then_tick {
            return 0.0;
        }

        let seconds = Ticks::to_seconds(self.now_tick - self.then_tick);
        let at = zone as usize;
        SimMath::max((self.then[at] - self.now[at]) / seconds, 0.0)
    }

    /// Looks at every zone's lowest point above the water under a pose, once a tick, the window's start moved on to the latest look once the window has passed.
    fn look(&mut self, pose: &Arc<ShipPose>, tick: i32) {
        if tick == self.now_tick {
            return;
        }

        if self.now_tick >= 0 && (self.then_tick < 0 || tick - self.then_tick >= self.window) {
            // The latest look becomes the window's start: the two arrays change places, the
            // one the start had filled again below.
            std::mem::swap(&mut self.then, &mut self.now);
            self.then_tick = self.now_tick;
        }

        // Its own copy: the graph fills its own afresh for the next pose it is asked of.
        let mut graph = self.graph.borrow_mut();
        let lowest = graph.lowest_all(pose);
        self.now.clear();
        self.now.extend_from_slice(lowest);
        self.now_tick = tick;
    }
}
