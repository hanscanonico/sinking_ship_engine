//! A box with its own water and air; each room lies in exactly one cell. Ship-local metres.

use crate::sinking::sea_physics::SeaPhysics;
use crate::sinking::ship_opening::ShipOpening;
use crate::vec3::Vec3;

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
    pub const COUNT: i32 = 7;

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

#[derive(Clone, Debug)]
pub struct FloodCell {
    pub name: String,
    pub low: Vec3,
    pub high: Vec3,
    pub kind: CellKind,
    /// Below 0, its kind's (SeaPhysics.Permeability).
    pub permeability: f64,
    /// The share of the box inside the hull's curve.
    pub shape: f64,
    /// Share of the heel's water shift that counts: less where cabins break it up (TiltedBox).
    pub sideways: f64,
    /// ShipRoom names.
    pub rooms: Vec<String>,
    /// m² its air leaks out through: rivets, seams, vents.
    pub leak_area: f64,
    /// An open well's edges the sea comes over (ShippedWater), in pairs of ends.
    pub shipping_edges: Vec<Vec3>,
}

impl FloodCell {
    pub fn middle_of_floor(&self) -> Vec3 {
        Vec3::new(
            (self.low.x + self.high.x) * 0.5,
            self.low.y,
            (self.low.z + self.high.z) * 0.5,
        )
    }
}

impl Default for FloodCell {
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
    pub const KIND_COUNT: i32 = 7;

    /// m³ inside the hull.
    pub fn volume(&self) -> f64 {
        (self.high.x - self.low.x)
            * (self.high.y - self.low.y)
            * (self.high.z - self.low.z)
            * self.shape
    }

    pub fn permeability_in(&self, sea: &SeaPhysics) -> f64 {
        if self.permeability >= 0.0 {
            self.permeability
        } else {
            sea.permeability(self.kind)
        }
    }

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
