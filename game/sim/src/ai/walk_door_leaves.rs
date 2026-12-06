//! Which of a WalkGraph's portals each watertight door's leaf can stand across, so that a door
//! sliding forgets only those portals' shut answers (WalkGraph.Shut) rather than every portal's
//! (#636). Per door a superset, judged from the same line and heights Surfaces.Blocked hands
//! DoorLeaves.Crossed: a line no shut of the door from 0 to 1 crosses (DoorLeaves.MayCross) is
//! never listed, and never needs to be.
//!
//! Ported from the C# `Ai/WalkDoorLeaves.cs`.

use crate::ai::walk_graph;
use crate::ai::walk_graph::WalkGraph;
use crate::door_leaves::DoorLeaves;
use crate::shared::Shared;
use crate::ship_pose::ShipPose;
use crate::sim_math::SimMath;
use crate::vec2::Vec2;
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
        portals: &[walk_graph::Portal],
        radius: f64,
        step: f64,
    ) -> Self {
        let mut lines = Vec::with_capacity(portals.len() * 2);
        let (doors, crossed) = {
            let held = leaves.borrow();
            let doors = held.count();
            let mut crossed: Vec<Vec<i32>> = vec![Vec::new(); doors as usize];
            for (index, portal) in portals.iter().enumerate() {
                let through = Vec3::new(portal.along.x, 0.0, portal.along.y) * radius;
                lines.push(portal.entry - through);
                lines.push(portal.exit + through);
                if portal.ramp != WalkGraph::NONE {
                    continue;
                }

                let first = lines[index * 2];
                let second = lines[(index * 2) + 1];
                let start = Vec2::new(first.x, first.z);
                let end = Vec2::new(second.x, second.z);
                let feet = SimMath::min(first.y, second.y) + step;
                let head = SimMath::max(first.y, second.y) + (step * 2.0);
                for door in 0..doors {
                    if held.may_cross(door, start, end, feet, head) {
                        crossed[door as usize].push(index as i32);
                    }
                }
            }

            (doors, crossed)
        };

        WalkDoorLeaves {
            lines,
            leaves,
            portals: crossed,
            shut: vec![0.0; doors as usize],
        }
    }

    /// The same lists over another Surfaces' leaves, of the same layout and never honoured, with no answer yet asked: what `new` makes of them (WalkGraph::built_like).
    pub fn over(&self, leaves: Shared<DoorLeaves>) -> Self {
        WalkDoorLeaves {
            lines: self.lines.clone(),
            leaves,
            portals: self.portals.clone(),
            shut: vec![0.0; self.shut.len()],
        }
    }

    /// Forgets in shut (per portal, 0 not yet known) the answers of the portals whose door stands otherwise under a pose than when they were asked — every one where every, or where a door stands past what the lists vouch for (0 to 1). Whether it forgot any.
    pub fn forget(&mut self, pose: &Arc<ShipPose>, shut: &mut [u8], every: bool) -> bool {
        let mut every = every;
        let mut moved = Vec::new();
        {
            let leaves = self.leaves.borrow();
            for door in 0..self.shut.len() {
                let now = DoorLeaves::shut_in(pose, &leaves.name_of(door as i32));
                if now == self.shut[door] {
                    continue;
                }

                if !((0.0..=1.0).contains(&now) && self.shut[door] <= 1.0) {
                    every = true;
                }

                self.shut[door] = now;
                moved.push(door);
            }
        }

        if every {
            shut.fill(0);
            return true;
        }

        for &door in &moved {
            for &portal in &self.portals[door] {
                shut[portal as usize] = 0;
            }
        }

        !moved.is_empty()
    }
}
