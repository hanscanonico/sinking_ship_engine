//! Where a cell's first water has run to (#642, D7): water let onto a dry floor runs out from
//! where it comes in as a thin gravity current, its front at u = Fr·√(g·h), h the current's
//! depth just behind it — with q = u·h the flux per metre of front, u = Fr^(2/3)·(g·q)^(1/3)
//! (Huppert &amp; Simpson 1980; Simpson, Gravity Currents, 1997). From a door or a gash in a
//! wall the flow Q spreads over a half-disc, q = Q / w with w = max(b, π·r), b the opening's
//! width and r the front's reach from it; from a hole in a floor — water rising through it, or
//! a pour landing under it — over a full disc, w = max(its perimeter, 2π·r). Either way w is at
//! most the widest the cell's floor runs across that way — twice its narrower side for a disc —
//! so a corridor's front runs on as a 2D current at q = Q / width. Hence dr/dt =
//! Fr^(2/3)·(g·Q(t)/w(r))^(1/3). Each opening that brings water into a cell (Currents.Joined:
//! its passages and their sides) starts a front there at the first kept stretch of the timeline
//! its inflow into that cell runs over — the cell downstream, its water lower than the other
//! side's, the sea's always upstream — integrated over the timeline's stretches from that
//! opening's flow (SinkTimeline.Flow) until it covers the cell's floor. A cell holding water at
//! the hit, and one no front reaches, has none: wet everywhere at once, as before. Its fronts
//! read beyond every one of them as no water on its floor (ShipPose.Reached), until one covers
//! the floor; then the cell is wet as before. A pure function of the timeline, made once a
//! schedule, lazily (SinkSchedule): never in a snapshot, nothing on a clock (D4, D5, D11). Its
//! points are ship space, x/z.
//!
//! Ported from the C# `Sinking/WaterFronts.cs`; bodies are `todo!()` until its work package
//! (docs/port-plan.md) fills them.

use crate::ship_pose::ShipPose;
use crate::sinking::ship_opening::ShipOpening;
use crate::sinking::ship_structure::ShipStructure;
use crate::sinking::sink_timeline::SinkTimeline;
use crate::vec2::Vec2;
use crate::vec2i::Vec2i;
use crate::vec4::Vec4;
use std::sync::Arc;

/// What a front needs to run (Spread), with its pull Fr^(2/3)·g^(1/3).
#[derive(Clone, Debug)]
struct Spreading {
    pub rect: Vec4,
    pub round_it: f64,
    pub least: f64,
    pub widest: f64,
    pub farthest: f64,
    pub inflow: Vec<f64>,
    pub pull: f64,
}

/// A front's samples (Run): when it covers the floor, infinity for never.
#[derive(Clone, Debug)]
struct Ran {
    pub times: Vec<f64>,
    pub reaches: Vec<f64>,
    pub done: f64,
}

/// Where a cell's first water has run to (#642, D7): water let onto a dry floor runs out from where it comes in as a thin gravity current, its front at u = Fr·√(g·h), h the current's depth just behind it — with q = u·h the flux per metre of front, u = Fr^(2/3)·(g·q)^(1/3) (Huppert &amp; Simpson 1980; Simpson, Gravity Currents, 1997). From a door or a gash in a wall the flow Q spreads over a half-disc, q = Q / w with w = max(b, π·r), b the opening's width and r the front's reach from it; from a hole in a floor — water rising through it, or a pour landing under it — over a full disc, w = max(its perimeter, 2π·r). Either way w is at most the widest the cell's floor runs across that way — twice its narrower side for a disc — so a corridor's front runs on as a 2D current at q = Q / width. Hence dr/dt = Fr^(2/3)·(g·Q(t)/w(r))^(1/3). Each opening that brings water into a cell (Currents.Joined: its passages and their sides) starts a front there at the first kept stretch of the timeline its inflow into that cell runs over — the cell downstream, its water lower than the other side's, the sea's always upstream — integrated over the timeline's stretches from that opening's flow (SinkTimeline.Flow) until it covers the cell's floor. A cell holding water at the hit, and one no front reaches, has none: wet everywhere at once, as before. Its fronts read beyond every one of them as no water on its floor (ShipPose.Reached), until one covers the floor; then the cell is wet as before. A pure function of the timeline, made once a schedule, lazily (SinkSchedule): never in a snapshot, nothing on a clock (D4, D5, D11). Its points are ship space, x/z.
#[derive(Clone, Debug)]
pub struct WaterFronts {
    /// Per cell: its first front and how many it has, when the first starts and when one covers its floor — infinity for never — in physics seconds after the hit.
    first: Vec<i32>,
    count: Vec<i32>,
    starts: Vec<f64>,
    dones: Vec<f64>,
    /// The cells with fronts, ascending.
    spreading: Vec<i32>,
    /// Per front: the x/z rectangle it runs out from (low x, low z, high x, high z), and its samples' span in _times and _reaches: from _from[front] to _from[front + 1].
    rects: Vec<Vec4>,
    from: Vec<i32>,
    times: Vec<f64>,
    reaches: Vec<f64>,
    /// Per front, its cell.
    cells: Vec<i32>,
}

impl WaterFronts {
    /// How far a front moves between two samples of its reach at most, in metres: its reach between samples is read linearly.
    pub const STEP: f64 = 0.25;

    /// The least time a sample spans, in physics seconds.
    pub const SHORTEST: f64 = 1.0 / 120.0;

    /// The fronts of a timeline's cells of a structure — numbered in the timeline as at has them — through its openings and more (Currents.Joined), those holding water at the hit, wet (1 per cell), left without; spreading at a Froude number under a gravity (SeaPhysics). Per kept state, rises is the world height a cell's head stands over (its level, head + rise, against the sea's 0): none, 0 throughout.
    /// C# defaults: rises = null.
    pub fn new(
        timeline: Arc<SinkTimeline>,
        structure: Arc<ShipStructure>,
        more: Vec<ShipOpening>,
        at: &[i32],
        wet: &[u8],
        froude: f64,
        gravity: f64,
        rises: Option<&[f64]>,
    ) -> Self {
        todo!()
    }

    /// How far x/z lies from a rectangle (low x, low z, high x, high z).
    pub fn apart(rect: Vec4, x: f64, z: f64) -> f64 {
        todo!()
    }

    /// Whether no cell has a front.
    pub fn is_empty(&self) -> bool {
        todo!()
    }

    /// The cells with fronts, ascending.
    pub fn spreading_cells(&self) -> &[i32] {
        todo!()
    }

    /// Leaves a cell without fronts: one already holding water as its first front starts — from a leak or a deck's gaps, which start none — is wet everywhere, as before.
    pub fn drop(&mut self, cell: i32) {
        todo!()
    }

    /// Sets on a pose where the fronts stand so many seconds after the hit (ShipPose.Spreading, ShipPose.Reaches): nothing where no cell is spreading then.
    pub fn pose(&self, pose: &Arc<ShipPose>, seconds: f64) {
        todo!()
    }

    /// How far a front has run so many seconds after the hit: -1 before it starts.
    pub fn reach_of(&self, front: i32, seconds: f64) -> f64 {
        todo!()
    }

    /// Whether ship x/z of a cell is inside one of its fronts, standing at the reaches (ShipPose.Reaches).
    pub fn within(&self, cell: i32, x: f64, z: f64, reaches: &[f64]) -> bool {
        todo!()
    }

    /// How far inside its nearest front ship x/z of a cell lies, standing at the reaches: below 0 beyond every one — what InnerWater's mask reads.
    pub fn margin(&self, cell: i32, x: f64, z: f64, reaches: &[f64]) -> f64 {
        todo!()
    }

    /// A cell's fronts: their first number and how many.
    pub fn of_cell(&self, cell: i32) -> Vec2i {
        todo!()
    }

    /// A front's rectangle (low x, low z, high x, high z).
    pub fn rect_of(&self, front: i32) -> Vec4 {
        todo!()
    }

    /// When a cell's first front starts and when one covers its floor, in physics seconds after the hit; infinity for never. Each as the 32-bit float nearest it, as the Godot game's Vector2 hands them out: a front starts on a kept state's own second, and the schedule asks which kept state stands at that second (SinkSchedule.WaterFronts) — at the float's, which may be the state before.
    pub fn span_of(&self, cell: i32) -> Vec2 {
        todo!()
    }
}
