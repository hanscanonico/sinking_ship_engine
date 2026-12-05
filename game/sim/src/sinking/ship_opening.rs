//! A way water or air gets from one cell to another, or to the sea or the sky (§5b.1): a
//! doorway, a watertight door, a porthole, a window, a stairwell, a hatch, the gap over a low
//! wall, the gaps in a floor, a small leak. A rectangle in ship space, flat across one axis.
//! Ship-local metres (D6).
//!
//! Ported from the C# `Sinking/ShipOpening.cs`.

use crate::vec3::Vec3;

/// Open joins two cells of one space with nothing between them: the hold and the space under the forecastle over it. Gash is the iceberg's, to the sea: never in a ship's data, made by HitMapper for the cells a hit crosses. Panel is a watertight wall's where it parts two cells: never in a ship's data either, made by SinkFailures from her walls, shut until it leaks or gives way (SH31). Torn is a broken hull's cut face, to the sea: made by PieceStructure for each cell the cut opens (SH33).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Default)]
pub enum OpeningKind {
    #[default]
    Door = 0,
    WatertightDoor = 1,
    Porthole = 2,
    Window = 3,
    Stairwell = 4,
    Hatch = 5,
    OverWall = 6,
    FloorGaps = 7,
    Leak = 8,
    Vent = 9,
    FreeingPort = 10,
    Open = 11,
    Gash = 12,
    Panel = 13,
    Torn = 14,
}

impl OpeningKind {
    /// How many values it has (C#'s `...Count` beside an enum).
    pub const COUNT: i32 = 15;

    /// The value of a number, as C#'s cast from `int` (a loader's `ReadEnum`, a snapshot's field).
    pub fn from_i32(value: i32) -> Option<OpeningKind> {
        match value {
            0 => Some(OpeningKind::Door),
            1 => Some(OpeningKind::WatertightDoor),
            2 => Some(OpeningKind::Porthole),
            3 => Some(OpeningKind::Window),
            4 => Some(OpeningKind::Stairwell),
            5 => Some(OpeningKind::Hatch),
            6 => Some(OpeningKind::OverWall),
            7 => Some(OpeningKind::FloorGaps),
            8 => Some(OpeningKind::Leak),
            9 => Some(OpeningKind::Vent),
            10 => Some(OpeningKind::FreeingPort),
            11 => Some(OpeningKind::Open),
            12 => Some(OpeningKind::Gash),
            13 => Some(OpeningKind::Panel),
            14 => Some(OpeningKind::Torn),
            _ => None,
        }
    }
}

/// C# `ShipOpening.OpeningStart`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Default)]
pub enum OpeningStart {
    #[default]
    Open = 0,
    Shut = 1,
}

impl OpeningStart {
    /// How many values it has (C#'s `...Count` beside an enum).
    pub const COUNT: i32 = 2;

    /// The value of a number, as C#'s cast from `int` (a loader's `ReadEnum`, a snapshot's field).
    pub fn from_i32(value: i32) -> Option<OpeningStart> {
        match value {
            0 => Some(OpeningStart::Open),
            1 => Some(OpeningStart::Shut),
            _ => None,
        }
    }
}

/// A way water or air gets from one cell to another, or to the sea or the sky (§5b.1): a doorway, a watertight door, a porthole, a window, a stairwell, a hatch, the gap over a low wall, the gaps in a floor, a small leak. A rectangle in ship space, flat across one axis. Ship-local metres (D6).
#[derive(Clone, Debug)]
pub struct ShipOpening {
    pub name: String,
    pub kind: OpeningKind,
    /// The two cells it joins, or a cell and Sea or Sky.
    pub joins: Vec<String>,
    pub centre: Vec3,
    /// Its extent along x, y and z: zero along the one axis it is flat across.
    pub size: Vec3,
    /// The area water passes through, in m², where the rectangle only says where it is — the gaps in a floor, a leak; 0 takes the rectangle's own.
    pub area: f64,
    pub starts: OpeningStart,
    /// The chance the hit finds it the other way: a porthole left open, a watertight door jammed open.
    pub flip_chance: f64,
    /// Whether the ship shuts it at the hit, and the seconds that takes.
    pub shuts_at_hit: bool,
    pub shut_time: f64,
    /// Heads of water across it, in metres, at which, shut, it starts to leak and gives way; 0 for never (SinkFailures, SH31).
    pub leak_head: f64,
    pub collapse_head: f64,
    /// What it passes, in m², once it leaks.
    pub leak_area: f64,
    /// A hinged door's: the cell it swings open into; empty for none. Water pushing it that way opens it at its leak head; against it, it holds to its collapse head.
    pub opens_toward: String,
}

impl Default for ShipOpening {
    /// The C# field initializers; C#'s own default where there is none.
    fn default() -> Self {
        ShipOpening {
            name: String::new(),
            kind: Default::default(),
            joins: Default::default(),
            centre: Default::default(),
            size: Default::default(),
            area: 0.0,
            starts: Default::default(),
            flip_chance: 0.0,
            shuts_at_hit: false,
            shut_time: 0.0,
            leak_head: 0.0,
            collapse_head: 0.0,
            leak_area: 0.0,
            opens_toward: String::new(),
        }
    }
}

impl ShipOpening {
    /// How many kinds of opening there are.
    pub const KIND_COUNT: i32 = 15;

    /// What Joins names for the outside of the hull: the sea against its shell, the sky over its decks. Which the outside is at any moment is its height's to say.
    pub const SEA: &str = "sea";

    pub const SKY: &str = "sky";

    /// Godot's duplicate(): another ShipOpening of the same numbers, its lists its own.
    pub fn copy(&self) -> ShipOpening {
        self.clone()
    }

    /// The axis (0 x, 1 y, 2 z) it is flat across; -1 when it is not flat across one.
    pub fn facing(&self) -> i32 {
        let mut flat = -1;
        for axis in 0..3 {
            if self.size[axis] == 0.0 {
                if flat != -1 {
                    return -1;
                }

                flat = axis as i32;
            }
        }

        flat
    }

    /// The area water passes through, in m².
    pub fn flow_area(&self) -> f64 {
        if self.area > 0.0 {
            return self.area;
        }

        let across = self.facing();
        if across == -1 {
            return 0.0;
        }

        self.size[((across + 1) % 3) as usize] * self.size[((across + 2) % 3) as usize]
    }

    /// Every reason this opening cannot be read; empty when it can.
    pub fn problems(&self) -> Vec<String> {
        let mut found = Vec::new();
        let name = &self.name;
        if name.is_empty() {
            found.push("structure: an opening has no name".to_string());
        }

        if self.joins.len() != 2 || self.joins[0] == self.joins[1] {
            found.push(format!("structure: opening {name} must join two places"));
        } else if is_outside(&self.joins[0]) && is_outside(&self.joins[1]) {
            found.push(format!("structure: opening {name} joins no cell"));
        }

        if self.facing() == -1 || self.flow_area() <= 0.0 {
            found.push(format!(
                "structure: opening {name} must be a rectangle flat across one axis"
            ));
        }

        if self.flip_chance < 0.0 || self.flip_chance > 1.0 {
            found.push(format!(
                "structure: opening {name}'s flip chance must be within 0…1"
            ));
        }

        if self.shut_time < 0.0
            || self.leak_head < 0.0
            || self.collapse_head < 0.0
            || self.leak_area < 0.0
        {
            found.push(format!(
                "structure: opening {name}'s times, heads and areas must not be negative"
            ));
        }

        if self.collapse_head > 0.0 && self.leak_head > self.collapse_head {
            found.push(format!(
                "structure: opening {name} must leak before it gives way"
            ));
        }

        if !self.opens_toward.is_empty() && !self.joins.contains(&self.opens_toward) {
            found.push(format!(
                "structure: opening {name} opens into {}, which it does not join",
                self.opens_toward
            ));
        }

        found
    }

    /// Whether, shut, it can leak or give way.
    pub fn can_fail(&self) -> bool {
        self.leak_head > 0.0 || self.collapse_head > 0.0
    }
}

fn is_outside(place: &str) -> bool {
    place == ShipOpening::SEA || place == ShipOpening::SKY
}
