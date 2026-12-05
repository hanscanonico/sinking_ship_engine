//! BoxBarge (C#'s `BoxBarge.cs`, from the Godot tests/fixtures/box_barge.gd): box barges for the
//! physics' textbook checks (§5b.4 layer 1) — a rectangle cut in sections, her weight at a
//! stated height over her keel, cells as boxes and holes to the sea. Ship-local metres: x toward
//! the bow, z to starboard, y up, her keel at -draught so the sea stands at 0 at rest. Every
//! vector she makes or is given is kept as the 32-bit floats Godot's Vector2 and Vector3 hold
//! (held), so a barge is the same numbers here as there.

#![allow(dead_code)]

use sim::sinking::ship_opening::OpeningKind;
use sim::sinking::{FloodCell, HullSection, MassItem, ShipFitting, ShipOpening, ShipStructure};
use sim::vec2::Vec2;
use sim::vec3::Vec3;
use sim::{ExactMath, SimMath};

pub struct BoxBarge {
    pub length: f64,
    pub beam: f64,
    pub depth: f64,
    pub draught: f64,
    /// Her centre of mass over her keel, and along her from amidships.
    pub centre_height: f64,
    pub centre_x: f64,
    /// Her sections, each this long at most.
    pub section_length: f64,
    /// How her mass turns (est., the steamer's).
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

    /// A cell from low to high, all of it water's to fill.
    /// C# defaults: permeability = 1.0.
    pub fn cell(&mut self, name: &str, low: Vec3, high: Vec3, permeability: f64) -> &mut FloodCell {
        self.cells.push(FloodCell {
            name: name.to_string(),
            low: held3(low),
            high: held3(high),
            permeability,
            ..Default::default()
        });
        self.cells.last_mut().expect("the cell just made")
    }

    /// A hole of area m² from a cell to the sea, in her side or her bottom at centre.
    pub fn hole(&mut self, cell: &str, centre: Vec3, area: f64, in_bottom: bool) {
        let side = area.sqrt();
        let size = if in_bottom {
            Vec3::new(side, 0.0, side)
        } else {
            Vec3::new(side, side, 0.0)
        };
        self.openings.push(ShipOpening {
            name: format!("hole_{cell}_{}", self.openings.len()),
            kind: OpeningKind::Gash,
            joins: vec![cell.to_string(), ShipOpening::SEA.to_string()],
            centre: held3(centre),
            size: held3(size),
            area,
            ..Default::default()
        });
    }

    /// A vent of area m² from a cell to the sky, a square in its ceiling at centre.
    pub fn vent(&mut self, cell: &str, centre: Vec3, area: f64) {
        let side = area.sqrt();
        self.openings.push(ShipOpening {
            name: format!("vent_{cell}_{}", self.openings.len()),
            kind: OpeningKind::Vent,
            joins: vec![cell.to_string(), ShipOpening::SKY.to_string()],
            centre: held3(centre),
            size: held3(Vec3::new(side, 0.0, side)),
            area,
            ..Default::default()
        });
    }

    /// A lifeboat on a side, useless past limit_deg of list.
    pub fn lifeboat(&mut self, side: i32, limit_deg: f64) {
        self.fittings.push(ShipFitting {
            name: format!("lifeboat_{side}"),
            side,
            list_limit_deg: limit_deg,
            ..Default::default()
        });
    }

    /// Her structure, floating level at her draught.
    pub fn structure(&self) -> ShipStructure {
        let mut made = ShipStructure::default();
        let count = SimMath::ceil_to_int((self.length / self.section_length) - 1e-9);
        let rectangle = vec![
            held2(Vec2::new(-self.beam * 0.5, self.keel())),
            held2(Vec2::new(self.beam * 0.5, self.keel())),
            held2(Vec2::new(self.beam * 0.5, self.keel() + self.depth)),
            held2(Vec2::new(-self.beam * 0.5, self.keel() + self.depth)),
        ];
        for index in 0..count {
            made.sections.push(HullSection {
                x: (-self.length * 0.5)
                    + (self.length * (f64::from(index) + 0.5) / f64::from(count)),
                length: self.length / f64::from(count),
                outline: rectangle.clone(),
            });
        }

        made.mass.push(MassItem {
            name: "barge".to_string(),
            mass: self.length * self.beam * self.draught * Self::SEA_DENSITY,
            centre: held3(Vec3::new(
                self.centre_x,
                self.keel() + self.centre_height,
                0.0,
            )),
            along: held2(Vec2::new(-self.length * 0.5, self.length * 0.5)),
        });
        made.cells = self.cells.clone();
        made.openings = self.openings.clone();
        made.fittings = self.fittings.clone();
        made.waterline_y = 0.0;
        made.keel_y = self.keel();
        made.roll_radius = self.roll_radius;
        made.pitch_radius = self.pitch_radius;
        made.added_mass = 1.0;
        made.heave_damping = 0.5;
        made.pitch_damping = 0.5;
        made.roll_damping = 0.08;
        made
    }

    /// How deep her keel stands under the sea at x in a state, square to her keel: her draught
    /// there.
    pub fn draught_at(rotation: &[f64], sea: f64, x: f64, keel_y: f64) -> f64 {
        ((sea - (rotation[3] * x)) / rotation[4]) - keel_y
    }

    /// Her list in a rotation, in degrees, starboard down: read off the rotation, as the HUD
    /// reads it.
    pub fn heel_deg(rotation: &[f64]) -> f64 {
        ExactMath::atan2(rotation[7], rotation[8]) * 180.0 / SimMath::PI
    }

    /// Her trim in a rotation, in degrees, bow down.
    pub fn trim_deg(rotation: &[f64]) -> f64 {
        ExactMath::atan2(-rotation[3], rotation[0]) * 180.0 / SimMath::PI
    }
}

/// A vector as Godot's Vector2 holds it: each component the nearest 32-bit float.
pub fn held2(value: Vec2) -> Vec2 {
    Vec2::new(
        SimMath::round_to_single(value.x),
        SimMath::round_to_single(value.y),
    )
}

/// A vector as Godot's Vector3 holds it: each component the nearest 32-bit float.
pub fn held3(value: Vec3) -> Vec3 {
    Vec3::new(
        SimMath::round_to_single(value.x),
        SimMath::round_to_single(value.y),
        SimMath::round_to_single(value.z),
    )
}
