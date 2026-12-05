//! What a walk from where a bot stands would meet, for one bot's edge margin: the water, an
//! open edge, the trench between two decks, a wall or a stair's solid side; what the deck round
//! a seat would do with a shove; and whether the deck pulls the bot, by its seat's own rules.
//! Every answer is asked of Surfaces (D6, D13) under the pose handed in; nothing here remembers
//! a tick.
//!
//! Ported from the C# `Ai/BotFooting.cs`; bodies are `todo!()` until its work package
//! (docs/port-plan.md) fills them.

use crate::ai::walk_graph::WalkGraph;
use crate::brawl_rules::BrawlRules;
use crate::seat_rules::SeatRules;
use crate::shared::Shared;
use crate::ship_pose::ShipPose;
use crate::snapshot_field::Snapshot;
use crate::surfaces::Surfaces;
use crate::vec2::Vec2;
use crate::vec3::Vec3;
use std::sync::Arc;

/// What a walk from where a bot stands would meet, for one bot's edge margin: the water, an open edge, the trench between two decks, a wall or a stair's solid side; what the deck round a seat would do with a shove; and whether the deck pulls the bot, by its seat's own rules. Every answer is asked of Surfaces (D6, D13) under the pose handed in; nothing here remembers a tick.
pub struct BotFooting {
    /// How far from water and open edges the bot keeps, in metres: its profile's edge margin, or less once few dry decks are left to share.
    pub margin: f64,
    /// Whether the water is a danger, as it is but to a bot wading out (BotRefuge.WadeOut): then only open edges are.
    pub heed_water: bool,
    /// The rules as they stand for the bot's seat, by what its view shows it holding and its bonus (SeatRules) — Sure footing's grip angle, say: set as it decides, as HeedWater is; the shared ones until then.
    pub seat_rules: Arc<SeatRules>,
    surfaces: Shared<Surfaces>,
    walk_graph: Shared<WalkGraph>,
    rules: Arc<BrawlRules>,
    /// How far ahead a heading is looked along: the profile's edge margin, whatever the late game makes of the margin.
    look_ahead: f64,
    /// How long the bot takes to find the deck carrying it at an edge, in seconds: its view's lag and the wait for its next think. An idle slide over it is what SlideReach covers.
    lag_s: f64,
    /// How deep the water stands over the floor the bot stands on, in metres, as its view shows it (Stand): 0 dry.
    wading: f64,
}

impl BotFooting {
    /// Directions probed round the bot.
    pub const PROBES: i32 = 8;

    /// C# defaults: lagS = 0.0.
    pub fn new(
        surfaces: Shared<Surfaces>,
        walk_graph: Shared<WalkGraph>,
        rules: Arc<BrawlRules>,
        edge_margin: f64,
        lag_s: f64,
    ) -> Self {
        todo!()
    }

    /// Takes the water over the floor the bot stands on, a surface under its feet, in a pose — its view's — for its grip (Slides): set as it decides, as SeatRules is; none until then.
    pub fn stand(&mut self, feet: Vec3, surface: i32, pose: &Arc<ShipPose>) {
        todo!()
    }

    /// Whether the deck under a pose is tilted past the bot's own grip angle (SeatRules), lower in the water it stands in (Stand; BrawlRules.WetAngle): idle there it is pulled downhill, and wherever it walks it slides; under it, it holds where it stands.
    pub fn slides(&self, pose: &Arc<ShipPose>) -> bool {
        todo!()
    }

    /// How far down the deck under a pose the bot, going at a velocity, would be carried before it could find itself slipping: on at its speed downhill, and an idle slide (BrawlRules.IdleSlide) on top, over its lag. None under its grip angle, where it holds where it stands.
    pub fn slide_reach(&self, pose: &Arc<ShipPose>, my_vel: Vec3) -> f64 {
        todo!()
    }

    /// Whether the deck under a pose, tilted past the bot's grip angle, would carry it, going at a velocity, toward water or an open edge within its margin and its SlideReach (#341). Stood idle up the slope from there, the deck would bring it into its margin too fast to stop before its lag let it see where it was: at 40° a bot with Sure footing went over the edge that way. Asked at the margin too: on a narrow deck the farther probes find its high edge as well, which would balance the low one out.
    pub fn slipping(
        &self,
        my_pos: Vec3,
        my_vel: Vec3,
        my_surface: i32,
        pose: &Arc<ShipPose>,
        mark: Option<&Snapshot>,
    ) -> bool {
        todo!()
    }

    /// Where to walk to reach a target: straight at it, except past the brawl rules' grip angle, where the bot first gets uphill of it so that its shove goes downhill. Past it the target slides on after its stagger, whatever the bot's own grip (#341): only a bonus of its own would hold it.
    pub fn approach(&self, my_pos: Vec3, target_pos: Vec3, pose: &Arc<ShipPose>) -> Vec3 {
        todo!()
    }

    /// The probe direction at an index, of Probes.
    pub fn probe(index: i32) -> Vec2 {
        todo!()
    }

    /// Away from some dangers: a unit vector when they lie to one side, shorter the more they balance out — a stair with a drop either side pushes only off the nearer.
    pub fn away(dangers: &[Vec2]) -> Vec2 {
        todo!()
    }

    /// The directions of the probes at the margin round a point — beyond past it — that are wet or past an open edge, as DangerToward finds them.
    /// C# defaults: heedDrops = true, beyond = 0.0.
    pub fn dangers(
        &self,
        my_pos: Vec3,
        my_surface: i32,
        pose: &Arc<ShipPose>,
        mark: Option<&Snapshot>,
        stair_ahead: Vec2,
        heed_drops: bool,
        beyond: f64,
    ) -> Vec<Vec2> {
        todo!()
    }

    /// Whether the probe at the margin from a point along a direction — beyond past it — is wet or past an open edge: walking there would drop off it, even onto a surface within a step of its feet beyond — a trench is an edge. One past a railing of the surface is safe; one through a gap is not, unless the mark is lined up for a shove through it — nor one into the sea, when the mark is climbing out of it there. On a stair whose way on is stairAhead, an open edge ahead of it is the stair's far end and its sides, and is no danger. Unless heedDrops, only a wet one is; unless HeedWater, only one past an edge.
    /// C# defaults: beyond = 0.0.
    pub fn danger_toward(
        &self,
        my_pos: Vec3,
        my_surface: i32,
        pose: &Arc<ShipPose>,
        mark: Option<&Snapshot>,
        stair_ahead: Vec2,
        direction: Vec2,
        heed_drops: bool,
        beyond: f64,
    ) -> bool {
        todo!()
    }

    /// Whether any probe at a reach round a point is wet or past an edge, railed or not, even onto a deck beyond — a trench is an edge: the look further out that says whether the margin's probes are worth making until the next think. A railing counts — a step along it may bring a gap in it into the margin.
    pub fn danger_within(&self, my_pos: Vec3, pose: &Arc<ShipPose>, reach: f64) -> bool {
        todo!()
    }

    /// Whether any probe at the margin round a point is wet.
    pub fn water_near(&self, my_pos: Vec3, pose: &Arc<ShipPose>) -> bool {
        todo!()
    }

    /// How far a walk from a point on a surface along a direction goes before it meets the water or a drop within a reach — a body's width at a time — or INF when it meets neither, or a wall stands before it, or, unless throughRailings, a railing of a surface it walked on does: a deck in pieces railed along its outer one's edge stops a walk from an inner one.
    pub fn edge_toward(
        &self,
        from: Vec3,
        surface: i32,
        direction: Vec2,
        reach: f64,
        pose: &Arc<ShipPose>,
        through_railings: bool,
    ) -> f64 {
        todo!()
    }

    /// How high the feet of a walk from a point straight to another's x/z come, a step at a time: up a stair, its top is a deck to walk onto, not a wall. Where the walk leaves every surface, the height they had there.
    pub fn feet_at(&self, from: Vec3, to: Vec3) -> f64 {
        todo!()
    }

    /// Whether feet at a point would stand inside something that holds a body back — a stair's solid side, a deck's edge too high to step onto — as the sim asks it of a body on its feet, which ducks under what it can crawl under.
    pub fn walled(&self, point: Vec3) -> bool {
        todo!()
    }

    /// A wish turned as little as it can, a probe direction at a time either way, so that the walk's next edge margin neither runs into a blocker or a stair's side nor, when keepTo lists surfaces, steps onto any surface but those or a platform of the zones keepZones; unturned when every way does.
    pub fn clear_heading(
        &self,
        my_pos: Vec3,
        wish: Vec2,
        keep_to: &[i32],
        keep_zones: &[i32],
    ) -> Vec2 {
        todo!()
    }

    /// The share of her deck area under water under a pose: each platform by its area, under once the water stands over its middle — a small platform going under floods little of her: its walk graph's answer (WalkGraph.FloodedShare), worked out once per pose for every bot reading that graph.
    pub fn flooded_share(&self, pose: &Arc<ShipPose>) -> f64 {
        todo!()
    }
}
