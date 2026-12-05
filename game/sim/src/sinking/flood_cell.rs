//! A box of the ship that holds its own water and its own air (§5b.1): part of a compartment,
//! an enclosed room above, or a void nobody walks in. Each room lies in exactly one cell.
//! Ship-local metres (D6).
//!
//! Ported from the C# `Sinking/FloodCell.cs`; bodies are `todo!()` until its work package
//! (docs/port-plan.md) fills them.

use crate::sinking::sea_physics::SeaPhysics;
use crate::sinking::ship_opening::ShipOpening;
use crate::vec3::Vec3;
use std::sync::Arc;

/// C# `FloodCell.CellKind`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Default)]
pub enum CellKind {
    #[default]
    Accommodation = 0,
    Machinery = 1,
    Cargo = 2,
    Stores = 3,
    Void = 4,
    Bunker = 5,
    OpenWell = 6,
}

impl CellKind {
    /// How many values it has (C#'s `...Count` beside an enum).
    pub const COUNT: i32 = 7;

    /// The value of a number, as C#'s cast from `int` (a loader's `ReadEnum`, a snapshot's field).
    pub fn from_i32(value: i32) -> Option<CellKind> {
        match value {
            0 => Some(CellKind::Accommodation),
            1 => Some(CellKind::Machinery),
            2 => Some(CellKind::Cargo),
            3 => Some(CellKind::Stores),
            4 => Some(CellKind::Void),
            5 => Some(CellKind::Bunker),
            6 => Some(CellKind::OpenWell),
            _ => None,
        }
    }
}

/// A box of the ship that holds its own water and its own air (§5b.1): part of a compartment, an enclosed room above, or a void nobody walks in. Each room lies in exactly one cell. Ship-local metres (D6).
#[derive(Clone, Debug)]
pub struct FloodCell {
    pub name: String,
    /// The box's least and greatest corners.
    pub low: Vec3,
    pub high: Vec3,
    pub kind: CellKind,
    /// The share of the box water can fill once furniture, machinery or cargo take their part; below 0, its kind's (SeaPhysics.Permeability).
    pub permeability: f64,
    /// The share of the box inside the hull, where the box pokes outside its curve.
    pub shape: f64,
    /// The share of the shift across her its water makes as she heels that counts — its centre's way from the box's middle athwartships: 1 for a box water crosses freely, less where cabins, corridors, casings or machinery break it up across (TiltedBox).
    pub sideways: f64,
    /// The ShipRooms inside it, by name.
    pub rooms: Vec<String>,
    /// The area its air leaks out through — rivets, seams, vents — in m².
    pub leak_area: f64,
    /// An open well's edges the sea can come over (ShippedWater) — a bulwark's top, a cut in it — each a straight stretch given by its two ends, in pairs; none for a cell the sea comes into only through its openings.
    pub shipping_edges: Vec<Vec3>,
}

impl Default for FloodCell {
    /// The C# field initializers; C#'s own default where there is none.
    fn default() -> Self {
        FloodCell {
            name: String::new(),
            low: Default::default(),
            high: Default::default(),
            kind: Default::default(),
            permeability: -1.0,
            shape: 1.0,
            sideways: 1.0,
            rooms: Default::default(),
            leak_area: 0.0,
            shipping_edges: Default::default(),
        }
    }
}

impl FloodCell {
    /// How many kinds of cell there are.
    pub const KIND_COUNT: i32 = 7;

    /// The space inside the hull it holds, in m³: its box less what pokes outside.
    pub fn volume(&self) -> f64 {
        (self.high.x - self.low.x)
            * (self.high.y - self.low.y)
            * (self.high.z - self.low.z)
            * self.shape
    }

    /// Its permeability, its kind's from the sea's constants when it states none.
    pub fn permeability_in(&self, sea: &SeaPhysics) -> f64 {
        if self.permeability >= 0.0 {
            self.permeability
        } else {
            sea.permeability(self.kind)
        }
    }

    /// Godot's duplicate(): another FloodCell of the same numbers, its lists its own.
    pub fn copy(&self) -> FloodCell {
        self.clone()
    }

    /// Every reason this cell cannot be read; empty when it can.
    pub fn problems(&self) -> Vec<String> {
        let mut found = Vec::new();
        let name = &self.name;
        if name.is_empty() || name == ShipOpening::SEA || name == ShipOpening::SKY {
            found.push(format!(
                "structure: a cell needs a name of its own, not {name}"
            ));
        }

        if self.high.x <= self.low.x || self.high.y <= self.low.y || self.high.z <= self.low.z {
            found.push(format!("structure: cell {name} has no volume"));
        }

        if self.permeability == 0.0 || self.permeability > 1.0 {
            found.push(format!(
                "structure: cell {name}'s permeability must be within 0…1"
            ));
        }

        if self.shape <= 0.0 || self.shape > 1.0 {
            found.push(format!("structure: cell {name}'s shape must be within 0…1"));
        }

        if self.sideways < 0.0 || self.sideways > 1.0 {
            found.push(format!(
                "structure: cell {name}'s sideways share must be within 0…1"
            ));
        }

        if self.leak_area < 0.0 {
            found.push(format!(
                "structure: cell {name}'s leak area must not be negative"
            ));
        }

        if self.shipping_edges.len() % 2 == 1 {
            found.push(format!(
                "structure: cell {name}'s shipping edges must come in pairs of ends"
            ));
        }

        if !self.shipping_edges.is_empty() && self.kind != CellKind::OpenWell {
            found.push(format!(
                "structure: only an open well has edges the sea comes over, not {name}"
            ));
        }

        found
    }
}
