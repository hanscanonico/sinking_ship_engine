//! A bot's refuge once the ship founders (§5b.3, D10): of the zones it can reach, the one
//! standing highest now, marked down by how fast the water under it has come up toward it over
//! the bot's own view window — its floor over its water then against now, as the bot saw both —
//! times refuge_rise_s: seen, never foreseen. Nothing is extrapolated from her lean. A refuge
//! once made for is kept through a lurch — a swing, not the way she founders — and else unless
//! another would stand refuge_keep_m higher. And where a bot below deck wades to when every dry
//! way it has leads only to floors going under, and whether its way dips toward the water on
//! the way there.
//!
//! Ported from the C# `Ai/BotRefuge.cs`; bodies are `todo!()` until its work package
//! (docs/port-plan.md) fills them.

use crate::ai::bot_profile::BotProfile;
use crate::ai::walk_graph;
use crate::ai::walk_graph::WalkGraph;
use crate::ai::walk_search::WalkSearch;
use crate::shared::Shared;
use crate::ship_pose::ShipPose;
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
        todo!()
    }

    /// The refuge for a bot whose search is found, seeing a pose as it stood on a tick, its refuge till now kept (WalkGraph.None for none).
    pub fn choose(
        &mut self,
        found: &mut WalkSearch,
        pose: &Arc<ShipPose>,
        tick: i32,
        kept: i32,
    ) -> i32 {
        todo!()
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
        todo!()
    }

    /// Whether a portal on legs has an end lower than below — how high above its water under a pose the bot's feet stand — and within refuge_margin_m of its own water: the way dips toward the water and will be under before the bot is through. A way along its own floor is that floor's to answer for.
    pub fn going_under(
        &self,
        legs: &[walk_graph::Portal],
        pose: &Arc<ShipPose>,
        below: f64,
    ) -> bool {
        todo!()
    }
}
