//! Which of a ship's cells a ship point lies in (§5b.1, D6): inside the cell's box — from its
//! low corner up to, not including, its high one, so a deck's top belongs to the space over it
//! — and inside her hull there, where the box pokes outside its curve. The helper behind
//! ShipPose's water and so behind Surfaces.wet (D13): a point in no cell is outside her, in the
//! sea's water. Ship-local metres — or, framed along another of her axes as up (Faces), that
//! face's: each box turned with the frame, so its floor and ceiling are along that up.
//!
//! Ported from the C# `Sinking/CellMap.cs`; bodies are `todo!()` until its work package
//! (docs/port-plan.md) fills them.

use crate::aabb::Aabb;
use crate::basis::Basis;
use crate::sinking::hull_section::HullSection;
use crate::sinking::ship_structure::ShipStructure;
use crate::vec3::Vec3;
use std::sync::Arc;

/// Which of a ship's cells a ship point lies in (§5b.1, D6): inside the cell's box — from its low corner up to, not including, its high one, so a deck's top belongs to the space over it — and inside her hull there, where the box pokes outside its curve. The helper behind ShipPose's water and so behind Surfaces.wet (D13): a point in no cell is outside her, in the sea's water. Ship-local metres — or, framed along another of her axes as up (Faces), that face's: each box turned with the frame, so its floor and ceiling are along that up.
pub struct CellMap {
    low: Vec<Vec3>,
    high: Vec<Vec3>,
    bounds: Aabb,
    slots: Vec<Vec<i32>>,
    /// Each slot's cells again by the band of Slot up her the point stands in: those of the slot whose boxes reach into the band, a hair over, in the same order — what CellAt tries, so a point is tried against the cells of its deck, not of every deck.
    bands: Vec<Vec<Vec<i32>>>,
    /// Per cell, 1 where its box pokes outside her hull, so a point in it is checked against her shell — but for one no further out to port or starboard than her shell stands anywhere along the box, which is inside it for sure.
    poking: Vec<u8>,
    inside_port: Vec<f64>,
    inside_starboard: Vec<f64>,
    structure: Arc<ShipStructure>,
    /// From the frame's points to ship-local ones, and whether it is any other than hers.
    to_ship: Basis,
    framed: bool,
    /// Her sections as they stood when these were made (ShipStructure.SectionsAsTheyStand), for cells read while nothing changes her structure; null to find them as ShipStructure.SectionAt() does, held to her sections at every call.
    sections: Option<Arc<dyn Fn(f64) -> Option<HullSection> + Send + Sync>>,
}

impl CellMap {
    pub const NONE: i32 = -1;

    /// Water this shallow over a cell's floor, in metres, is none: the cell is dry.
    pub const DRY: f64 = 0.01;

    /// How long a slot along her is, in metres: a point is tried only against the cells whose boxes reach into its slot, in her cells' order, past a box round them all.
    pub const SLOT: f64 = 1.0;

    /// How far past a band a box is counted into it: more than a subtraction rounds by.
    const BAND_SLACK: f64 = 0.01;

    /// The structure whose cells these are.
    pub fn structure(&self) -> Arc<ShipStructure> {
        todo!()
    }

    /// A structure's cells, read in her own frame.
    pub fn new(structure: Arc<ShipStructure>) -> Self {
        todo!()
    }

    /// A structure's cells, read in her own frame, her sections found as they stand now when standing (ShipStructure.SectionsAsTheyStand): the same answers for as long as nothing changes her sections, without walking every one of them each time a point is in a cell that pokes out of her hull — most of what finding a point's cell cost her drawing, which asks it of millions of points (#312).
    pub fn new_standing(structure: Arc<ShipStructure>, standing: bool) -> Self {
        todo!()
    }

    /// A structure's cells, read in the frame a basis takes to ship space.
    pub fn new_to_ship(structure: Arc<ShipStructure>, to_ship: Basis) -> Self {
        todo!()
    }

    /// How many cells there are.
    pub fn count(&self) -> i32 {
        todo!()
    }

    /// The index of the cell a ship point lies in, or None outside every one.
    pub fn cell_at(&self, ship_point: Vec3) -> i32 {
        todo!()
    }

    /// The cells ShipPose.above_water looks down through from a ship point, in order: the one it lies in, the one under that one's floor, and so on down to the sea outside her. Geometry alone, whatever water they hold: a point that never moves in her has them found once (ShipPose.above_water_through). Each is the one CellAt finds there: only the height changes on the way down, so the cells whose boxes the point's column runs through are picked out once, in CellAt's order, and — in her own frame, where the column's x is the ship's — its hull section looked up once.
    pub fn cells_under(&self, ship_point: Vec3) -> Vec<i32> {
        todo!()
    }

    /// The height of a cell's floor, and of its ceiling.
    pub fn floor_of(&self, cell: i32) -> f64 {
        todo!()
    }

    pub fn ceiling_of(&self, cell: i32) -> f64 {
        todo!()
    }

    /// These cells framed with a basis taking the frame's points to ship space.
    pub fn framed(&self, to_ship: Basis) -> Arc<CellMap> {
        todo!()
    }

    /// A cell's box.
    pub fn box_of(&self, cell: i32) -> Aabb {
        todo!()
    }
}
