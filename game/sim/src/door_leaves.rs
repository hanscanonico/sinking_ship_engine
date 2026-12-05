//! The watertight doors the ship shuts at the hit (§5b.2, SH26), as Surfaces meets them: each a
//! steel leaf sliding across its doorway from one jamb over its shut time, as far as the pose
//! says (ShipPose.DoorsShut); a jammed one never moves. A leaf holds a body back like a wall,
//! but pushes anyone in its path to the side of the doorway their centre is on — never along it
//! — and hides and stops a shove like a wall where it has slid across. Ship-local metres (D6).
//!
//! Ported from the C# `DoorLeaves.cs`.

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

/// The watertight doors the ship shuts at the hit (§5b.2, SH26), as Surfaces meets them: each a steel leaf sliding across its doorway from one jamb over its shut time, as far as the pose says (ShipPose.DoorsShut); a jammed one never moves. A leaf holds a body back like a wall, but pushes anyone in its path to the side of the doorway their centre is on — never along it — and hides and stops a shove like a wall where it has slid across. Ship-local metres (D6).
#[derive(Clone, Debug, Default)]
pub struct DoorLeaves {
    /// Per door: its name, the axis its doorway is flat across (0 x, 2 z) and where, the jamb it slides from and how wide it is, from its sill to its head; and how far shut the pose last honoured has it.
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

    /// Takes how far a pose has each door shut (ShutIn).
    pub fn honour(&mut self, pose: &ShipPose) {
        for door in 0..self.names.len() {
            self.shut[door] = Self::shut_in(pose, &self.names[door]);
        }
    }

    pub fn count(&self) -> i32 {
        self.names.len() as i32
    }

    /// How far a door — numbered among her openings that shut at the hit — stands shut as the pose last honoured has it.
    pub fn shut_of(&self, door: i32) -> f64 {
        self.shut[door as usize]
    }

    /// How far each door stands shut as the pose last honoured has it.
    pub fn shut_all(&self) -> &[f64] {
        &self.shut
    }

    /// A door's doorway in the ship plane (x/z): the line across it its leaf slides along, from the jamb it slides from to the other — all a leaf of it ever reaches is a circle over that line (Contacts).
    pub fn doorway(&self, door: i32) -> Rect2 {
        let door = door as usize;
        if self.axes[door] == 0 {
            return Rect2::from_xywh(self.planes[door], self.jambs[door], 0.0, self.widths[door]);
        }

        Rect2::from_xywh(self.jambs[door], self.planes[door], self.widths[door], 0.0)
    }

    /// How far a pose has the door of a name shut — none where it has given way (ShipPose.Opened).
    pub fn shut_in(pose: &ShipPose, door: &str) -> f64 {
        if let Some(&failed) = pose.opened.get(door) {
            if failed >= 2 {
                return 0.0;
            }
        }

        pose.doors_shut.get(door).copied().unwrap_or(0.0)
    }

    /// A door's leaf some share of the way across its doorway as a box so thick in ship space: from the jamb it slides from, from its sill to its head.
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

    /// What the leaves hold back a circle of a radius at a point (x/z) with its feet able to step to a height and its head at another: per leaf it reaches, out to the side of the doorway its centre is on, by as much as it reaches past the leaf's line.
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

    /// Contacts(...) added onto the end of a list of the asker's, in their order: what an asker gathering every contact a body meets hands in (ObstacleContacts).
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

    /// Whether a leaf holds that circle back at all: Contacts(...).Count != 0, with nothing made.
    pub fn holds(&self, point: Vec2, reach_up: f64, head: f64, radius: f64) -> bool {
        self.reach(point, reach_up, head, radius, None)
    }

    /// Contacts' working, into found; with none to fill, whether a leaf reaches the circle, asked no further than the first that does.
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

    /// The name of a door.
    pub fn name_of(&self, door: i32) -> String {
        self.names[door as usize].clone()
    }

    /// Whether a door's leaf could stand across the line from a start to an end (x/z) between a low and a high at any shut up to all the way: Crossed's test with the leaf across its whole doorway, so a line this says no to no shut of the door from 0 to 1 ever crosses.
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

    /// Whether a leaf stands across the line from a start to an end (x/z) anywhere between a low and a high.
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
