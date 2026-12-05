//! Which of a WalkGraph's portals each watertight door's leaf can stand across, so that a door
//! sliding forgets only those portals' shut answers (WalkGraph.Shut) rather than every portal's
//! (#636). Per door a superset, judged from the same line and heights Surfaces.Blocked hands
//! DoorLeaves.Crossed: a line no shut of the door from 0 to 1 crosses (DoorLeaves.MayCross) is
//! never listed, and never needs to be.
//!
//! Ported from the C# `Ai/WalkDoorLeaves.cs`; bodies are `todo!()` until its work package
//! (docs/port-plan.md) fills them.

use crate::ai::walk_graph;
use crate::door_leaves::DoorLeaves;
use crate::shared::Shared;
use crate::ship_pose::ShipPose;
use crate::vec3::Vec3;
use std::sync::Arc;

/// Which of a WalkGraph's portals each watertight door's leaf can stand across, so that a door sliding forgets only those portals' shut answers (WalkGraph.Shut) rather than every portal's (#636). Per door a superset, judged from the same line and heights Surfaces.Blocked hands DoorLeaves.Crossed: a line no shut of the door from 0 to 1 crosses (DoorLeaves.MayCross) is never listed, and never needs to be.
#[derive(Clone, Debug)]
pub struct WalkDoorLeaves {
    /// Per portal, the line WalkGraph.Shut asks Surfaces.Blocked about — from a body's width before its entry to a body's width past its exit —, laid out flat: its start at index * 2, its end at index * 2 + 1.
    pub lines: Vec<Vec3>,
    leaves: Shared<DoorLeaves>,
    /// Per door, the portals its leaf may stand across.
    portals: Vec<Vec<i32>>,
    /// Per door, how far shut it stood (DoorLeaves.ShutIn) when the answers kept were asked.
    shut: Vec<f64>,
}

impl WalkDoorLeaves {
    /// Lists each of the portals — its line asked about for a body radius wide and step * 2 tall with its feet able to step, as WalkGraph.Shut asks it — under every door whose leaf may stand across it.
    pub fn new(
        leaves: Shared<DoorLeaves>,
        portals: Vec<walk_graph::Portal>,
        radius: f64,
        step: f64,
    ) -> Self {
        todo!()
    }

    /// Forgets in shut (per portal, 0 not yet known) the answers of the portals whose door stands otherwise under a pose than when they were asked — every one where every, or where a door stands past what the lists vouch for (0 to 1). Whether it forgot any.
    pub fn forget(&mut self, pose: &Arc<ShipPose>, shut: &mut [u8], every: bool) -> bool {
        todo!()
    }
}
