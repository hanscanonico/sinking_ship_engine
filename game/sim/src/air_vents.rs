//! The way a pocket's air goes out as it goes free (SinkTimeline's Vented, SH29): the opening
//! of its cell, not shut, whose top stands highest in the world — the last its water reaches.
//! One answer for the match, whose blast blows swimmers clear of it (Falls, #631), and for
//! InnerWater, which bursts the air out on the water there (D13). Ship space; nothing here is
//! match state (D5).
//!
//! Ported from the C# `AirVents.cs`; bodies are `todo!()` until its work package
//! (docs/port-plan.md) fills them.

use crate::aabb::Aabb;
use crate::ship_pose::ShipPose;
use crate::sinking::ship_opening::ShipOpening;
use crate::sinking::ship_structure::ShipStructure;
use crate::transform3d::Transform3D;
use crate::vec2::Vec2;
use std::sync::Arc;

/// The way a pocket's air goes out as it goes free (SinkTimeline's Vented, SH29): the opening of its cell, not shut, whose top stands highest in the world — the last its water reaches. One answer for the match, whose blast blows swimmers clear of it (Falls, #631), and for InnerWater, which bursts the air out on the water there (D13). Ship space; nothing here is match state (D5).
#[derive(Clone, Debug)]
pub struct AirVents {
    /// The openings water can pass, those shut until they fail after them (SinkSchedule): per one, its two sides — a cell, or -1 for the sea or the sky — its box, and 1 where it is shut until it fails; and per cell, the openings that touch it, by index.
    openings: Vec<ShipOpening>,
    sides: Vec<i32>,
    spans: Vec<Aabb>,
    shut: Vec<u8>,
    touching: Vec<Vec<i32>>,
}

impl AirVents {
    /// The ways out of a structure's cells: through its passages, the openings water can pass after the hit, and those failing, shut until they fail, in that order.
    pub fn new(
        structure: Arc<ShipStructure>,
        passages: Vec<ShipOpening>,
        failing: Vec<ShipOpening>,
    ) -> Self {
        todo!()
    }

    /// Of some openings, those of the piece a structure is whose stretch is a span (SinkSchedule.SpanOf): every cell they join its, their middle on it — the ways out of a piece of her once she breaks, as ShipPieces draws its water.
    pub fn kept(
        openings: &[ShipOpening],
        structure: &Arc<ShipStructure>,
        span: Vec2,
    ) -> Vec<ShipOpening> {
        todo!()
    }

    /// The openings, by index, as WayOut names them: the passages', then the failing.
    pub fn openings(&self) -> &[ShipOpening] {
        todo!()
    }

    /// The way a cell's air goes out under a pose — its piece's: the index of the opening of the cell, not shut — or given way — whose top stands highest in the world, the first of those as high; -1 for none.
    pub fn way_out(&self, cell: i32, pose: &Arc<ShipPose>) -> i32 {
        todo!()
    }

    /// The side of an opening across it from a cell: a cell, or -1 for the sea or the sky.
    pub fn beyond(&self, index: i32, cell: i32) -> i32 {
        todo!()
    }

    /// The world height the highest corner of a box stands at on a ship at a transform: its middle's and how far its half extents reach up.
    pub fn top_of(ship: Transform3D, box_: Aabb) -> f64 {
        todo!()
    }
}
