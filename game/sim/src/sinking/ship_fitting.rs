//! Something the ship carries that the sinking acts on (§5b.2): from SH27 her lifeboats — which
//! side they hang on, where along her, and the list past which those on the high side cannot be
//! swung out and lowered (15° on old davits, 20° under modern rules). That is a label and a
//! sight, never a rule (§5b.1). From SH31 the fittings the physics can fail (§5b.1, "Things
//! that give way"): a funnel, whose stays hold it until she lists or trims past what they take
//! or the sea reaches its foot; her generator, which lights her while its foot is dry enough
//! and she stands within what machinery tolerates, then her emergency power for its minutes;
//! and her pumps, which lift water out of their cell while the generator runs. Ship-local
//! metres (D6).
//!
//! Ported from the C# `Sinking/ShipFitting.cs`.

use crate::vec3::Vec3;

/// C# `ShipFitting.FittingKind`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Default)]
pub enum FittingKind {
    #[default]
    Lifeboat = 0,
    Funnel = 1,
    Generator = 2,
    Pump = 3,
}

impl FittingKind {
    /// How many values it has (C#'s `...Count` beside an enum).
    pub const COUNT: i32 = 4;

    /// The value of a number, as C#'s cast from `int` (a loader's `ReadEnum`, a snapshot's field).
    pub fn from_i32(value: i32) -> Option<FittingKind> {
        match value {
            0 => Some(FittingKind::Lifeboat),
            1 => Some(FittingKind::Funnel),
            2 => Some(FittingKind::Generator),
            3 => Some(FittingKind::Pump),
            _ => None,
        }
    }
}

/// Something the ship carries that the sinking acts on (§5b.2): from SH27 her lifeboats — which side they hang on, where along her, and the list past which those on the high side cannot be swung out and lowered (15° on old davits, 20° under modern rules). That is a label and a sight, never a rule (§5b.1). From SH31 the fittings the physics can fail (§5b.1, "Things that give way"): a funnel, whose stays hold it until she lists or trims past what they take or the sea reaches its foot; her generator, which lights her while its foot is dry enough and she stands within what machinery tolerates, then her emergency power for its minutes; and her pumps, which lift water out of their cell while the generator runs. Ship-local metres (D6).
#[derive(Clone, Debug)]
pub struct ShipFitting {
    pub kind: FittingKind,
    pub name: String,
    /// 1 for her starboard side (+z), -1 for her port side.
    pub side: i32,
    pub x: f64,
    /// LIFEBOAT: the list, in degrees, past which the high side's boats are useless. FUNNEL: the list past which its stays let it go; GENERATOR: past which it stops.
    pub list_limit_deg: f64,
    /// FUNNEL, GENERATOR: the trim, in degrees, past which the same.
    pub trim_limit_deg: f64,
    /// FUNNEL, GENERATOR: where its foot stands.
    pub base: Vec3,
    /// FUNNEL: how tall it stands over its foot and how wide round it is, its radius, in metres; the seconds it takes to come down once its stays let it go; and the platforms, by name, too light to take it — a roof it lands on gives way under it.
    pub height: f64,
    pub radius: f64,
    pub fall_time: f64,
    pub crushes: Vec<String>,
    /// GENERATOR: the water this deep over its foot drowns it, in metres, for good; the degrees under its limits she must come back to before it runs again; the minutes its emergency power lasts once it stops; and the cells, by name, that power lights.
    pub drowns_at: f64,
    pub recovers_deg: f64,
    pub emergency_minutes: f64,
    pub emergency_cells: Vec<String>,
    /// GENERATOR: the cells, by name, whose boilers raise its steam: it stops for good once none of them aboard stays dry — DrownsAt of water over its floor's middle — and runs as its own limits say when none is named.
    pub boiler_cells: Vec<String>,
    /// GENERATOR, PUMP: the cell it stands in, by name. PUMP: the water it lifts out of it to the sea, in m³ a second, while the generator runs.
    pub cell: String,
    pub rate: f64,
}

impl Default for ShipFitting {
    /// The C# field initializers; C#'s own default where there is none.
    fn default() -> Self {
        ShipFitting {
            kind: Default::default(),
            name: String::new(),
            side: 1,
            x: 0.0,
            list_limit_deg: 0.0,
            trim_limit_deg: 0.0,
            base: Default::default(),
            height: 0.0,
            radius: 0.0,
            fall_time: 0.0,
            crushes: Default::default(),
            drowns_at: 0.0,
            recovers_deg: 0.0,
            emergency_minutes: 0.0,
            emergency_cells: Default::default(),
            boiler_cells: Default::default(),
            cell: String::new(),
            rate: 0.0,
        }
    }
}

impl ShipFitting {
    /// Godot's duplicate(): another ShipFitting of the same numbers, its lists its own.
    pub fn copy(&self) -> ShipFitting {
        self.clone()
    }

    /// Every reason this fitting cannot be read; empty when it can.
    #[allow(clippy::if_same_then_else)] // the C# asks the trim limit apart, with the same answer
    pub fn problems(&self) -> Vec<String> {
        let mut found = Vec::new();
        let name = &self.name;
        if name.is_empty() || self.side.abs() != 1 {
            found.push("structure: a fitting needs a name and a side, 1 or -1".to_string());
        }

        if self.kind == FittingKind::Lifeboat
            && (self.list_limit_deg <= 0.0 || self.list_limit_deg >= 90.0)
        {
            found.push(format!(
                "structure: lifeboat {name}'s list limit must be within 0…90°"
            ));
        }

        if self.kind == FittingKind::Funnel || self.kind == FittingKind::Generator {
            if self.list_limit_deg <= 0.0
                || self.list_limit_deg >= 90.0
                || self.trim_limit_deg <= 0.0
            {
                found.push(format!("structure: {name}'s limits must be within 0…90°"));
            } else if self.trim_limit_deg >= 90.0 {
                found.push(format!("structure: {name}'s limits must be within 0…90°"));
            }
        }

        if self.kind == FittingKind::Funnel
            && (self.height <= 0.0 || self.radius <= 0.0 || self.fall_time <= 0.0)
        {
            found.push(format!(
                "structure: funnel {name} needs a height, a radius and a fall"
            ));
        }

        if self.kind == FittingKind::Generator {
            if self.drowns_at <= 0.0 || self.recovers_deg < 0.0 || self.emergency_minutes < 0.0 {
                found.push(format!(
                    "structure: generator {name} needs a depth, a margin and minutes"
                ));
            }

            if self.cell.is_empty() {
                found.push(format!("structure: generator {name} stands in no cell"));
            }
        }

        if self.kind == FittingKind::Pump && (self.cell.is_empty() || self.rate <= 0.0) {
            found.push(format!("structure: pump {name} needs a cell and a rate"));
        }

        found
    }
}
