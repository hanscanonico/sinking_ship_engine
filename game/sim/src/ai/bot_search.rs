//! Where a bot looks for seats it cannot see (#737). Down to the last seats (BotPacing) with
//! none of them in sight or memory, it goes to the highest ground first, as any bot with nobody
//! to go at does; stood there, it does not wait on its perch: it walks to the zone it can reach
//! that it has stood in least lately — never one giving way, nor one whose lowest corner stands
//! within climb_margin_m of the water, as the CLIMB_OUT that would bring it straight back out
//! of it reads a floor — the nearest of those it has not stood in for search_forget_s, else the
//! one it stood in longest ago, and keeps that goal until it stands there. Standing in a zone
//! is looking into it: a seat hiding there is seen (BotView) and becomes its target.
//!
//! Ported from the C# `Ai/BotSearch.cs`.

use crate::ai::bot_profile::BotProfile;
use crate::ai::walk_graph::WalkGraph;
use crate::ai::walk_search::WalkSearch;
use crate::shared::Shared;
use crate::ship_pose::ShipPose;
use crate::ticks::Ticks;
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
        BotSearch {
            graph,
            forget_ticks: Ticks::from_seconds(profile.search_forget_s),
            margin: profile.climb_margin_m,
            stood: Vec::new(),
            goal: Self::NONE,
        }
    }

    /// The bot stands in a zone on a snapshot's tick: looked into.
    pub fn stood_in(&mut self, zone: i32, tick: i32) {
        if zone == Self::NONE {
            return;
        }

        while zone as usize >= self.stood.len() {
            self.stood.push(-1);
        }

        self.stood[zone as usize] = tick;
        if zone == self.goal {
            self.goal = Self::NONE;
        }
    }

    /// The zone to look in next on a snapshot's tick, of those found reaches under a pose: highest until it has stood there lately, and again when it reaches no other zone worth walking to.
    pub fn goal(
        &mut self,
        found: &mut WalkSearch,
        pose: &Arc<ShipPose>,
        tick: i32,
        highest: i32,
    ) -> i32 {
        if highest != Self::NONE && !self.lately(highest, tick) {
            return highest;
        }

        if self.goal != Self::NONE && found.reaches(self.goal) && self.safe(self.goal, pose) {
            return self.goal;
        }

        self.goal = Self::NONE;
        let costs = found.costs().to_vec();
        let mut nearest = f64::INFINITY;
        let mut oldest = tick + 1;
        let mut oldest_zone = Self::NONE;
        for (zone, &cost) in costs.iter().enumerate() {
            let zone = zone as i32;
            if cost == f64::INFINITY || cost == 0.0 || !self.safe(zone, pose) {
                continue;
            }

            if !self.lately(zone, tick) {
                if cost < nearest {
                    nearest = cost;
                    self.goal = zone;
                }
            } else if self.stood[zone as usize] < oldest {
                oldest = self.stood[zone as usize];
                oldest_zone = zone;
            }
        }

        if self.goal == Self::NONE {
            self.goal = oldest_zone;
        }

        if self.goal != Self::NONE {
            self.goal
        } else {
            highest
        }
    }

    /// Whether a zone is safe to search: not doomed, and its lowest point the climb margin or more above the water.
    fn safe(&self, zone: i32, pose: &Arc<ShipPose>) -> bool {
        let mut graph = self.graph.borrow_mut();
        !graph.doomed(zone, pose) && graph.lowest_above_water(zone, pose) >= self.margin
    }

    /// Whether the bot stood in a zone within the forget time.
    fn lately(&self, zone: i32, tick: i32) -> bool {
        (zone as usize) < self.stood.len()
            && self.stood[zone as usize] >= 0
            && tick - self.stood[zone as usize] < self.forget_ticks
    }
}
