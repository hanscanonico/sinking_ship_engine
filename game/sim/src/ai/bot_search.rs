//! Where a bot looks for seats it cannot see (#737). Down to the last seats (BotPacing) with
//! none of them in sight or memory, it goes to the highest ground first, as any bot with nobody
//! to go at does; stood there, it does not wait on its perch: it walks to the zone it can reach
//! that it has stood in least lately — never one giving way, nor one whose lowest corner stands
//! within climb_margin_m of the water, as the CLIMB_OUT that would bring it straight back out
//! of it reads a floor — the nearest of those it has not stood in for search_forget_s, else the
//! one it stood in longest ago, and keeps that goal until it stands there. Standing in a zone
//! is looking into it: a seat hiding there is seen (BotView) and becomes its target.
//!
//! Ported from the C# `Ai/BotSearch.cs`; bodies are `todo!()` until its work package
//! (docs/port-plan.md) fills them.

use crate::ai::bot_profile::BotProfile;
use crate::ai::walk_graph::WalkGraph;
use crate::ai::walk_search::WalkSearch;
use crate::shared::Shared;
use crate::ship_pose::ShipPose;
use std::sync::Arc;

/// Where a bot looks for seats it cannot see (#737). Down to the last seats (BotPacing) with none of them in sight or memory, it goes to the highest ground first, as any bot with nobody to go at does; stood there, it does not wait on its perch: it walks to the zone it can reach that it has stood in least lately — never one giving way, nor one whose lowest corner stands within climb_margin_m of the water, as the CLIMB_OUT that would bring it straight back out of it reads a floor — the nearest of those it has not stood in for search_forget_s, else the one it stood in longest ago, and keeps that goal until it stands there. Standing in a zone is looking into it: a seat hiding there is seen (BotView) and becomes its target.
pub struct BotSearch {
    graph: Shared<WalkGraph>,
    forget_ticks: i32,
    margin: f64,
    /// Per zone, the snapshot tick the bot last stood in it, or -1 for never.
    stood: Vec<i32>,
    /// The zone it is making for, or None.
    goal: i32,
}

impl BotSearch {
    pub const NONE: i32 = WalkGraph::NONE;

    pub fn new(graph: Shared<WalkGraph>, profile: Arc<BotProfile>) -> Self {
        todo!()
    }

    /// The bot stands in a zone on a snapshot's tick: looked into.
    pub fn stood_in(&mut self, zone: i32, tick: i32) {
        todo!()
    }

    /// The zone to look in next on a snapshot's tick, of those found reaches under a pose: highest until it has stood there lately, and again when it reaches no other zone worth walking to.
    pub fn goal(
        &mut self,
        found: &mut WalkSearch,
        pose: &Arc<ShipPose>,
        tick: i32,
        highest: i32,
    ) -> i32 {
        todo!()
    }
}
