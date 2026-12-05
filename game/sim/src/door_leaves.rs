//! The watertight doors the ship shuts at the hit (§5b.2, SH26), as Surfaces meets them: each a
//! steel leaf sliding across its doorway from one jamb over its shut time, as far as the pose
//! says (ShipPose.DoorsShut); a jammed one never moves. A leaf holds a body back like a wall,
//! but pushes anyone in its path to the side of the doorway their centre is on — never along it
//! — and hides and stops a shove like a wall where it has slid across. Ship-local metres (D6).
//!
//! Ported from the C# `DoorLeaves.cs`; bodies are `todo!()` until its work package
//! (docs/port-plan.md) fills them.

use crate::aabb::Aabb;
use crate::rect2::Rect2;
use crate::ship_pose::ShipPose;
use crate::sinking::ship_opening::ShipOpening;
use crate::sinking::ship_structure::ShipStructure;
use crate::surfaces;
use crate::vec2::Vec2;
use std::sync::Arc;

/// The watertight doors the ship shuts at the hit (§5b.2, SH26), as Surfaces meets them: each a steel leaf sliding across its doorway from one jamb over its shut time, as far as the pose says (ShipPose.DoorsShut); a jammed one never moves. A leaf holds a body back like a wall, but pushes anyone in its path to the side of the doorway their centre is on — never along it — and hides and stops a shove like a wall where it has slid across. Ship-local metres (D6).
#[derive(Clone, Debug)]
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
        todo!()
    }

    /// Takes how far a pose has each door shut (ShutIn).
    pub fn honour(&mut self, pose: &Arc<ShipPose>) {
        todo!()
    }

    pub fn count(&self) -> i32 {
        todo!()
    }

    /// How far a door — numbered among her openings that shut at the hit — stands shut as the pose last honoured has it.
    pub fn shut_of(&self, door: i32) -> f64 {
        todo!()
    }

    /// How far each door stands shut as the pose last honoured has it.
    pub fn shut_all(&self) -> &[f64] {
        todo!()
    }

    /// A door's doorway in the ship plane (x/z): the line across it its leaf slides along, from the jamb it slides from to the other — all a leaf of it ever reaches is a circle over that line (Contacts).
    pub fn doorway(&self, door: i32) -> Rect2 {
        todo!()
    }

    /// How far a pose has the door of a name shut — none where it has given way (ShipPose.Opened).
    pub fn shut_in(pose: &Arc<ShipPose>, door: &str) -> f64 {
        todo!()
    }

    /// A door's leaf some share of the way across its doorway as a box so thick in ship space: from the jamb it slides from, from its sill to its head.
    pub fn leaf(door: &ShipOpening, shut: f64, thickness: f64) -> Aabb {
        todo!()
    }

    /// What the leaves hold back a circle of a radius at a point (x/z) with its feet able to step to a height and its head at another: per leaf it reaches, out to the side of the doorway its centre is on, by as much as it reaches past the leaf's line.
    pub fn contacts(
        &self,
        point: Vec2,
        reach_up: f64,
        head: f64,
        radius: f64,
    ) -> Vec<surfaces::Contact> {
        todo!()
    }

    /// Contacts(...) added onto the end of a list of the asker's, in their order: what an asker gathering every contact a body meets hands in (ObstacleContacts).
    pub fn add_contacts(
        &self,
        point: Vec2,
        reach_up: f64,
        head: f64,
        radius: f64,
        into: &[surfaces::Contact],
    ) {
        todo!()
    }

    /// Whether a leaf holds that circle back at all: Contacts(...).Count != 0, with nothing made.
    pub fn holds(&self, point: Vec2, reach_up: f64, head: f64, radius: f64) -> bool {
        todo!()
    }

    /// The name of a door.
    pub fn name_of(&self, door: i32) -> String {
        todo!()
    }

    /// Whether a door's leaf could stand across the line from a start to an end (x/z) between a low and a high at any shut up to all the way: Crossed's test with the leaf across its whole doorway, so a line this says no to no shut of the door from 0 to 1 ever crosses.
    pub fn may_cross(&self, door: i32, start: Vec2, end: Vec2, low: f64, high: f64) -> bool {
        todo!()
    }

    /// Whether a leaf stands across the line from a start to an end (x/z) anywhere between a low and a high.
    pub fn crossed(&self, start: Vec2, end: Vec2, low: f64, high: f64) -> bool {
        todo!()
    }
}
