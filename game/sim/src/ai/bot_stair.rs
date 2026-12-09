//! A bot on the stair its route runs along: on one no wider than narrow_stair_m it walks the
//! middle, which alone keeps it off the open sides: on a ladder the edge margin's probes find a
//! drop on every side and would turn it any way at all.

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

/// Steers a bot along a narrow stair, asked of the Surfaces and walk graph it stands on.
pub struct BotStair {
    surfaces: Shared<Surfaces>,
    walk_graph: Shared<WalkGraph>,
    rules: Arc<BrawlRules>,
    narrow: f64,
}

impl BotStair {
    /// How long a walk short of a stair's end a bot turning onto it follows its route from where its own walks have stepped it (Nears): a second's, room enough to turn and the lag of its view several times over.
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

    /// The unit walk onto and along a leg's stair no wider than narrow_stair_m, closing on its
    /// middle over the next two bodies' widths; else zero. Beside the near end, straight onto it a
    /// body's width: a side is a step up there, and a narrow foot may be crowded (a capstan).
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

    /// Whether a point is within TurningS's walk of the near end of a leg's stair, where a bot
    /// turns onto it: its view, a lag behind, still shows the walk it turned from, so it follows
    /// the route from where its steps put it (BotReckoning.BySteps).
    pub fn nears(&self, leg: &walk_graph::Portal, at: Vec3) -> bool {
        if leg.ramp == WalkGraph::NONE {
            return false;
        }

        let off = Vec2::new(at.x - leg.entry.x, at.z - leg.entry.z).length();
        off <= self.rules.walk_speed * Self::TURNING_S
    }

    /// Whether a point stands at the head (or the foot, the way the leg runs) of a leg's stair,
    /// within its width and a body's width of its end (WalkGraph.EndZone): whatever room's floor
    /// that is, a body there is at the stair and turns onto it.
    pub fn at_head(&self, leg: &walk_graph::Portal, at: Vec3) -> bool {
        if leg.ramp == WalkGraph::NONE {
            return false;
        }

        let offset = Vec2::new(at.x - leg.entry.x, at.z - leg.entry.z);
        let ahead = offset.dot(leg.along);
        let lead = self.rules.body_radius * 2.0;
        ahead <= 0.0 && ahead >= -lead && SimMath::abs(offset.cross(leg.along)) <= leg.half_width
    }

    /// Whether the one leg left runs down a stair (up one, its sides drop away at its head) and a
    /// point stands on it within a step of its foot's floor: the bot is in the zone the stair leads
    /// to there, the sides a step up, and steps off straight for what it goes to take.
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

    /// The way along the stair the bot stands on — seen there, mySurface, and still there at a point — when legs run down it off a deck giving way under a pose, else zero: fleeing, the stair's far end is the way off, not an edge to back away from.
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
