//! A narrow stair walked by its middle: on a ladder the edge probes find a drop on every side.

use crate::ai::bot_profile::BotProfile;
use crate::ai::walk_graph;
use crate::ai::walk_graph::WalkGraph;
use crate::brawl_rules::BrawlRules;
use crate::shared::Shared;
use crate::ship_pose::ShipPose;
use crate::sim_math::SimMath;
use crate::surfaces::Surfaces;
use crate::vec2::Vec2;
use crate::vec3::Vec3;
use std::sync::Arc;

pub struct BotStair {
    surfaces: Shared<Surfaces>,
    walk_graph: Shared<WalkGraph>,
    rules: Arc<BrawlRules>,
    narrow: f64,
}

impl BotStair {
    /// Seconds of walk short of a stair's end (`nears`): room to turn, its view's lag many times.
    pub const TURNING_S: f64 = 1.0;

    pub fn new(
        walk_graph: Shared<WalkGraph>,
        rules: Arc<BrawlRules>,
        profile: Arc<BotProfile>,
    ) -> Self {
        let surfaces = walk_graph.borrow().surfaces();
        BotStair {
            surfaces,
            walk_graph,
            rules,
            narrow: profile.narrow_stair_m,
        }
    }

    /// Straight onto the near end a body's width: a side is a step up there, a foot may be crowded.
    pub fn heading(&self, leg: &walk_graph::Portal, seen_surface: i32, at: Vec3) -> Vec2 {
        if leg.ramp == WalkGraph::NONE || leg.half_width * 2.0 > self.narrow {
            return Vec2::ZERO;
        }

        let radius = self.rules.body_radius;
        let offset = Vec2::new(at.x - leg.entry.x, at.z - leg.entry.z);
        let ahead = offset.dot(leg.along);
        let surfaces = self.surfaces.borrow();
        let stair = surfaces.ramp_surface(leg.ramp);
        if seen_surface == stair
            || surfaces.under(at, self.rules.step_height, Surfaces::NONE) == stair
        {
            let aside = offset - (leg.along * ahead);
            return ((leg.along * radius * 4.0) - aside).normalized();
        }

        let onto = (leg.along * radius) - offset;
        if ahead >= -radius && onto.length() <= leg.half_width + (radius * 2.0) {
            return onto.normalized();
        }

        Vec2::ZERO
    }

    /// Its lagging view still shows the walk it turned from: follow from its steps (by_steps).
    pub fn nears(&self, leg: &walk_graph::Portal, at: Vec3) -> bool {
        if leg.ramp == WalkGraph::NONE {
            return false;
        }

        let off = Vec2::new(at.x - leg.entry.x, at.z - leg.entry.z).length();
        off <= self.rules.walk_speed * Self::TURNING_S
    }

    /// Within a body's width of the stair's near end (WalkGraph.EndZone), whatever floor that is.
    pub fn at_head(&self, leg: &walk_graph::Portal, at: Vec3) -> bool {
        if leg.ramp == WalkGraph::NONE {
            return false;
        }

        let offset = Vec2::new(at.x - leg.entry.x, at.z - leg.entry.z);
        let ahead = offset.dot(leg.along);
        let lead = self.rules.body_radius * 2.0;
        ahead <= 0.0 && ahead >= -lead && SimMath::abs(offset.cross(leg.along)) <= leg.half_width
    }

    /// The last leg runs down a stair and it stands within a step of the foot: it steps off straight.
    pub fn through(&self, legs: &[walk_graph::Portal], at: Vec3) -> bool {
        if legs.len() != 1 || legs[0].ramp == WalkGraph::NONE || legs[0].exit.y >= legs[0].entry.y {
            return false;
        }

        let surfaces = self.surfaces.borrow();
        if surfaces.under(at, self.rules.step_height, Surfaces::NONE)
            != surfaces.ramp_surface(legs[0].ramp)
        {
            return false;
        }

        SimMath::abs(at.y - legs[0].exit.y) <= self.rules.step_height
    }

    /// Fleeing a doomed deck by its stair, the far end is the way off, not an edge to back from.
    pub fn ahead(
        &self,
        legs: &[walk_graph::Portal],
        my_surface: i32,
        my_pos: Vec3,
        pose: &Arc<ShipPose>,
    ) -> Vec2 {
        let Some(leg) = legs.first() else {
            return Vec2::ZERO;
        };
        if leg.ramp == WalkGraph::NONE {
            return Vec2::ZERO;
        }

        let off_its_stair = {
            let surfaces = self.surfaces.borrow();
            my_surface != surfaces.ramp_surface(leg.ramp)
                || surfaces.under(my_pos, self.rules.step_height, Surfaces::NONE) != my_surface
        };
        if off_its_stair || !self.walk_graph.borrow_mut().doomed(leg.from_zone, pose) {
            return Vec2::ZERO;
        }

        leg.along
    }
}
