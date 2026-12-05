//! A bot on the stair its route runs along (D10): onto, up or down one no wider than its
//! profile's narrow_stair_m it walks the stair's middle, along it, and keeps off its open sides
//! by that alone — on a ladder a body's width wide the edge margin's probes find a drop on
//! every side and turn it any way at all, off the side among them (#447). Asked of the Surfaces
//! and the walk graph of the floors it stands on; nothing here rolls the bot's stream.
//!
//! Ported from the C# `Ai/BotStair.cs`; bodies are `todo!()` until its work package
//! (docs/port-plan.md) fills them.

use crate::ai::bot_profile::BotProfile;
use crate::ai::walk_graph;
use crate::ai::walk_graph::WalkGraph;
use crate::brawl_rules::BrawlRules;
use crate::shared::Shared;
use crate::ship_pose::ShipPose;
use crate::surfaces::Surfaces;
use crate::vec2::Vec2;
use crate::vec3::Vec3;
use std::sync::Arc;

/// A bot on the stair its route runs along (D10): onto, up or down one no wider than its profile's narrow_stair_m it walks the stair's middle, along it, and keeps off its open sides by that alone — on a ladder a body's width wide the edge margin's probes find a drop on every side and turn it any way at all, off the side among them (#447). Asked of the Surfaces and the walk graph of the floors it stands on; nothing here rolls the bot's stream.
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
        todo!()
    }

    /// The walk onto and along a leg's stair from a point, a unit vector, when the leg runs along a stair no wider than narrow_stair_m; else zero. Seen on the stair, seenSurface, or reckoned on it, along it, closing on its middle over the next two bodies' widths of it. Beside its near end, a body's width onto it, straight: a stair's side is a step up there, and a narrow stair's foot may be crowded — a capstan before the docking bridge's — so that a body steps onto it only from beside it.
    pub fn heading(&self, leg: &walk_graph::Portal, seen_surface: i32, at: Vec3) -> Vec2 {
        todo!()
    }

    /// Whether a point stands within TurningS's walk of the near end of a leg's stair, where a bot turns onto it: there its view, a lag behind, still shows the walk it turned from, and it follows the route from where its own walks have stepped it (BotReckoning.BySteps) — past its railing's end, short of the berth that stops it.
    pub fn nears(&self, leg: &walk_graph::Portal, at: Vec3) -> bool {
        todo!()
    }

    /// Whether a point stands at the head of a leg's stair — or its foot, the way the leg runs — within its width and no more than a body's width short of its end: where the walk graph reads the zone the leg leaves from (WalkGraph.EndZone). The floor there may be laid in another room, or between rooms, but a body there is at the stair, and turns onto it.
    pub fn at_head(&self, leg: &walk_graph::Portal, at: Vec3) -> bool {
        todo!()
    }

    /// Whether legs are down to one, down a stair, and a point stands on that stair within a step of the floor at its foot: there the bot is in the zone the stair leads to (WalkGraph.ZoneAt), the stair's sides a step up off that floor, and it steps off straight for what it goes to take in that zone. Beside the foot, that is back across the foot it would otherwise come on down past: on to the leg's end, and round, with its view a lag behind (#562). Up a stair, its sides drop away at its head: it goes on through the head.
    pub fn through(&self, legs: &[walk_graph::Portal], at: Vec3) -> bool {
        todo!()
    }

    /// The way along the stair the bot stands on — seen there, mySurface, and still there at a point — when legs run down it off a deck giving way under a pose, else zero: fleeing, the stair's far end is the way off, not an edge to back away from.
    pub fn ahead(
        &self,
        legs: &[walk_graph::Portal],
        my_surface: i32,
        my_pos: Vec3,
        pose: &Arc<ShipPose>,
    ) -> Vec2 {
        todo!()
    }
}
