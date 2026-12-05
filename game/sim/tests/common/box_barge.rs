//! C#'s test `BoxBarge`: a box-shaped barge of known hydrostatics, with cells, holes, vents
//! and fittings to flood her by. Her vectors are held as Godot holds them, as 32-bit floats.

use sim::sinking::flood_cell::FloodCell;
use sim::sinking::ship_opening::{OpeningKind, ShipOpening};
use sim::sinking::{Attitude, HullSection, MassItem, ShipFitting, ShipStructure};
use sim::{SimMath, Vec2, Vec3};

pub struct BoxBarge {
    pub length: f64,
    pub beam: f64,
    pub depth: f64,
    pub draught: f64,
    pub centre_height: f64,
    pub centre_x: f64,
    pub section_length: f64,
    pub roll_radius: f64,
    pub pitch_radius: f64,
    pub cells: Vec<FloodCell>,
    pub openings: Vec<ShipOpening>,
    pub fittings: Vec<ShipFitting>,
}

impl BoxBarge {
    pub const SEA_DENSITY: f64 = 1025.0;

    pub fn new(length: f64, beam: f64, depth: f64, draught: f64, height: f64) -> Self {
        BoxBarge {
            length,
            beam,
            depth,
            draught,
            centre_height: height,
            centre_x: 0.0,
            section_length: 1.0,
            roll_radius: 0.4 * beam,
            pitch_radius: 0.25 * length,
            cells: Vec::new(),
            openings: Vec::new(),
            fittings: Vec::new(),
        }
    }

    pub fn keel(&self) -> f64 {
        -self.draught
    }

    /// Adds a cell, permeability 1 unless given, and hands it back to be changed.
    pub fn cell(&mut self, name: &str, low: Vec3, high: Vec3) -> &mut FloodCell {
        self.cell_of(name, low, high, 1.0)
    }

    pub fn cell_of(
        &mut self,
        name: &str,
        low: Vec3,
        high: Vec3,
        permeability: f64,
    ) -> &mut FloodCell {
        self.cells.push(FloodCell {
            name: name.to_string(),
            low: held3(low),
            high: held3(high),
            permeability,
            ..FloodCell::default()
        });
        self.cells.last_mut().expect("the cell just added")
    }

    pub fn hole(&mut self, name: &str, centre: Vec3, area: f64, in_bottom: bool) {
        let side = SimMath::sqrt(area);
        let size = if in_bottom {
            Vec3::new(side, 0.0, side)
        } else {
            Vec3::new(side, side, 0.0)
        };
        self.openings.push(ShipOpening {
            name: format!("hole_{}_{}", name, self.openings.len()),
            kind: OpeningKind::Gash,
            joins: vec![name.to_string(), ShipOpening::SEA.to_string()],
            centre: held3(centre),
            size: held3(size),
            area,
            ..ShipOpening::default()
        });
    }

    pub fn vent(&mut self, name: &str, centre: Vec3, area: f64) {
        let side = SimMath::sqrt(area);
        self.openings.push(ShipOpening {
            name: format!("vent_{}_{}", name, self.openings.len()),
            kind: OpeningKind::Vent,
            joins: vec![name.to_string(), ShipOpening::SKY.to_string()],
            centre: held3(centre),
            size: held3(Vec3::new(side, 0.0, side)),
            area,
            ..ShipOpening::default()
        });
    }

    pub fn lifeboat(&mut self, side: i32, limit_deg: f64) {
        self.fittings.push(ShipFitting {
            name: format!("lifeboat_{side}"),
            side,
            list_limit_deg: limit_deg,
            ..ShipFitting::default()
        });
    }

    pub fn structure(&self) -> ShipStructure {
        let mut made = ShipStructure::default();
        let count = SimMath::ceil_to_int((self.length / self.section_length) - 1e-9);
        let keel = self.keel();
        let rectangle = vec![
            held2(Vec2::new(-self.beam * 0.5, keel)),
            held2(Vec2::new(self.beam * 0.5, keel)),
            held2(Vec2::new(self.beam * 0.5, keel + self.depth)),
            held2(Vec2::new(-self.beam * 0.5, keel + self.depth)),
        ];
        for index in 0..count {
            made.sections.push(HullSection {
                x: (-self.length * 0.5)
                    + (self.length * (f64::from(index) + 0.5) / f64::from(count)),
                length: self.length / f64::from(count),
                outline: rectangle.clone(),
                ..HullSection::default()
            });
        }

        made.mass.push(MassItem {
            name: "barge".to_string(),
            mass: self.length * self.beam * self.draught * Self::SEA_DENSITY,
            centre: held3(Vec3::new(self.centre_x, keel + self.centre_height, 0.0)),
            along: held2(Vec2::new(-self.length * 0.5, self.length * 0.5)),
            ..MassItem::default()
        });
        made.cells = self.cells.clone();
        made.openings = self.openings.clone();
        made.fittings = self.fittings.clone();
        made.waterline_y = 0.0;
        made.keel_y = keel;
        made.roll_radius = self.roll_radius;
        made.pitch_radius = self.pitch_radius;
        made.added_mass = 1.0;
        made.heave_damping = 0.5;
        made.pitch_damping = 0.5;
        made.roll_damping = 0.08;
        made
    }

    pub fn draught_at(rotation: &[f64], sea: f64, x: f64, keel_y: f64) -> f64 {
        let up = Attitude::up(rotation);
        ((sea - (up[0] * x)) / up[1]) - keel_y
    }
}

pub fn held2(value: Vec2) -> Vec2 {
    Vec2::new(
        SimMath::round_to_single(value.x),
        SimMath::round_to_single(value.y),
    )
}

pub fn held3(value: Vec3) -> Vec3 {
    Vec3::new(
        SimMath::round_to_single(value.x),
        SimMath::round_to_single(value.y),
        SimMath::round_to_single(value.z),
    )
}
