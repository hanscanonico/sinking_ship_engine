//! The portals each door's leaf may cross, so a door sliding forgets only their shut answers.

use crate::ai::walk_graph;
use crate::ai::walk_graph::WalkGraph;
use crate::door_leaves::DoorLeaves;
use crate::shared::Shared;
use crate::ship_pose::ShipPose;
use crate::sim_math::SimMath;
use crate::vec2::Vec2;
use crate::vec3::Vec3;
use std::sync::Arc;

/// Per door a superset: a portal no shut of the door crosses (DoorLeaves.MayCross) is left out.
#[derive(Clone, Debug)]
pub struct WalkDoorLeaves {
    /// The line WalkGraph.Shut asks about per portal: start at index * 2, end at index * 2 + 1.
    pub lines: Arc<Vec<Vec3>>,
    leaves: Shared<DoorLeaves>,
    portals: Arc<Vec<Vec<i32>>>,
    /// Per door, how far shut it stood (DoorLeaves.ShutIn) when the answers kept were asked.
    shut: Vec<f64>,
}

impl WalkDoorLeaves {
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
            lines: Arc::new(lines),
            leaves,
            portals: Arc::new(crossed),
            shut: vec![0.0; doors as usize],
        }
    }

    /// The same lists over another Surfaces' leaves of the same layout (WalkGraph::built_like).
    pub fn over(&self, leaves: Shared<DoorLeaves>) -> Self {
        WalkDoorLeaves {
            lines: Arc::clone(&self.lines),
            leaves,
            portals: Arc::clone(&self.portals),
            shut: vec![0.0; self.shut.len()],
        }
    }

    /// Zeroes (unknown) the shut answers of portals whose door moved; all past 0..1. Whether any.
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
