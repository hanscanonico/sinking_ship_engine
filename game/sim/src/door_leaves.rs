//! A leaf holds a body like a wall but pushes it aside, never along the doorway. Ship metres.

use crate::aabb::Aabb;
use crate::rect2::Rect2;
use crate::ship_pose::ShipPose;
use crate::sim_math::SimMath;
use crate::sinking::ship_opening::ShipOpening;
use crate::sinking::ship_structure::ShipStructure;
use crate::surfaces;
use crate::surfaces::Contact;
use crate::vec2::Vec2;
use std::sync::Arc;

/// The watertight doors shut at the hit, as far across as the pose says (ShipPose.DoorsShut).
#[derive(Clone, Debug, Default)]
pub struct DoorLeaves {
    /// Per door; `axes` is the axis its doorway is flat across, 0 x or 2 z.
    names: Vec<String>,
    axes: Vec<i32>,
    planes: Vec<f64>,
    jambs: Vec<f64>,
    widths: Vec<f64>,
    sills: Vec<f64>,
    heads: Vec<f64>,
    shut: Vec<f64>,
}

impl DoorLeaves {
    pub fn new(structure: Option<Arc<ShipStructure>>) -> Self {
        let mut leaves = DoorLeaves::default();
        let Some(structure) = structure else {
            return leaves;
        };

        for opening in &structure.openings {
            if !opening.shuts_at_hit {
                continue;
            }

            let axis = opening.facing() as usize;
            let along = if axis == 0 { 2 } else { 0 };
            leaves.names.push(opening.name.clone());
            leaves.axes.push(axis as i32);
            leaves.planes.push(opening.centre[axis]);
            leaves
                .jambs
                .push(opening.centre[along] - (opening.size[along] * 0.5));
            leaves.widths.push(opening.size[along]);
            leaves.sills.push(opening.centre.y - (opening.size.y * 0.5));
            leaves.heads.push(opening.centre.y + (opening.size.y * 0.5));
            leaves.shut.push(0.0);
        }

        leaves
    }

    pub fn honour(&mut self, pose: &ShipPose) {
        for door in 0..self.names.len() {
            self.shut[door] = Self::shut_in(pose, &self.names[door]);
        }
    }

    pub fn count(&self) -> i32 {
        self.names.len() as i32
    }

    /// `door` numbered among her openings that shut at the hit.
    pub fn shut_of(&self, door: i32) -> f64 {
        self.shut[door as usize]
    }

    pub fn shut_all(&self) -> &[f64] {
        &self.shut
    }

    /// The line its leaf slides along (x/z), jamb to jamb: all it reaches is a circle over it.
    pub fn doorway(&self, door: i32) -> Rect2 {
        let door = door as usize;
        if self.axes[door] == 0 {
            return Rect2::from_xywh(self.planes[door], self.jambs[door], 0.0, self.widths[door]);
        }

        Rect2::from_xywh(self.jambs[door], self.planes[door], self.widths[door], 0.0)
    }

    /// Zero where it has given way (ShipPose.Opened).
    pub fn shut_in(pose: &ShipPose, door: &str) -> f64 {
        if let Some(&failed) = pose.opened.get(door) {
            if failed >= 2 {
                return 0.0;
            }
        }

        pose.doors_shut.get(door).copied().unwrap_or(0.0)
    }

    /// From the jamb it slides from, sill to head, in ship space.
    pub fn leaf(door: &ShipOpening, shut: f64, thickness: f64) -> Aabb {
        let axis = door.facing() as usize;
        let along = if axis == 0 { 2 } else { 0 };
        let mut low = door.centre - (door.size * 0.5);
        let mut size = door.size;
        low = low.with(axis, door.centre[axis] - (thickness * 0.5));
        size = size.with(axis, thickness);
        size = size.with(along, door.size[along] * shut);
        Aabb::new(low, size)
    }

    /// Per leaf reached: out to its centre's side of the doorway, by as much as it reaches past.
    pub fn contacts(
        &self,
        point: Vec2,
        reach_up: f64,
        head: f64,
        radius: f64,
    ) -> Vec<surfaces::Contact> {
        let mut found = Vec::new();
        self.reach(point, reach_up, head, radius, Some(&mut found));
        found
    }

    /// For ObstacleContacts, gathering every contact a body meets.
    pub fn add_contacts(
        &self,
        point: Vec2,
        reach_up: f64,
        head: f64,
        radius: f64,
        into: &mut Vec<surfaces::Contact>,
    ) {
        self.reach(point, reach_up, head, radius, Some(into));
    }

    pub fn holds(&self, point: Vec2, reach_up: f64, head: f64, radius: f64) -> bool {
        self.reach(point, reach_up, head, radius, None)
    }

    /// With no `found` to fill, stops at the first leaf reaching the circle.
    fn reach(
        &self,
        point: Vec2,
        reach_up: f64,
        head: f64,
        radius: f64,
        mut found: Option<&mut Vec<Contact>>,
    ) -> bool {
        for door in 0..self.names.len() {
            if self.shut[door] <= 0.0 || reach_up >= self.heads[door] || head <= self.sills[door] {
                continue;
            }

            let across = (if self.axes[door] == 0 {
                point.x
            } else {
                point.y
            }) - self.planes[door];
            let along = if self.axes[door] == 0 {
                point.y
            } else {
                point.x
            };
            let from = self.jambs[door];
            let to = from + (self.widths[door] * self.shut[door]);
            let off = SimMath::max(SimMath::max(from - along, along - to), 0.0);
            if off >= radius {
                continue;
            }

            let reach = SimMath::sqrt((radius * radius) - (off * off));
            if SimMath::abs(across) >= reach {
                continue;
            }

            let Some(found) = found.as_deref_mut() else {
                return true;
            };

            let side = if across >= 0.0 { 1.0 } else { -1.0 };
            let normal = if self.axes[door] == 0 {
                Vec2::new(side, 0.0)
            } else {
                Vec2::new(0.0, side)
            };
            found.push(Contact::new(normal, reach - SimMath::abs(across), -1));
        }

        found.is_some_and(|found| !found.is_empty())
    }

    pub fn name_of(&self, door: i32) -> String {
        self.names[door as usize].clone()
    }

    /// `crossed` with the leaf all the way across: a line this says no to no shut ever crosses.
    pub fn may_cross(&self, door: i32, start: Vec2, end: Vec2, low: f64, high: f64) -> bool {
        let door = door as usize;
        if high <= self.sills[door] || low >= self.heads[door] {
            return false;
        }

        let axis = if self.axes[door] == 0 { 0 } else { 1 };
        let a = start[axis] - self.planes[door];
        let b = end[axis] - self.planes[door];
        if a * b > 0.0 || a == b {
            return false;
        }

        let along = start.lerp(end, a / (a - b))[1 - axis];
        along >= self.jambs[door] && along <= self.jambs[door] + self.widths[door]
    }

    pub fn crossed(&self, start: Vec2, end: Vec2, low: f64, high: f64) -> bool {
        for door in 0..self.names.len() {
            if self.shut[door] <= 0.0 || high <= self.sills[door] || low >= self.heads[door] {
                continue;
            }

            let axis = if self.axes[door] == 0 { 0 } else { 1 };
            let a = start[axis] - self.planes[door];
            let b = end[axis] - self.planes[door];
            if a * b > 0.0 || a == b {
                continue;
            }

            let along = start.lerp(end, a / (a - b))[1 - axis];
            let from = self.jambs[door];
            if along >= from && along <= from + (self.widths[door] * self.shut[door]) {
                return true;
            }
        }

        false
    }
}
