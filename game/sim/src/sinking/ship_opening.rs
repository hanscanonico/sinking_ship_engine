//! A way water or air gets from one cell to another, or to the sea or the sky (§5b.1): a
//! doorway, a watertight door, a porthole, a window, a stairwell, a hatch, the gap over a low
//! wall, the gaps in a floor, a small leak. A rectangle in ship space, flat across one axis.
//! Ship-local metres (D6).
//!
//! Ported from the C# `Sinking/ShipOpening.cs`; bodies are `todo!()` until its work package
//! (docs/port-plan.md) fills them.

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

/// C# `ShipOpening.OpeningStart`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Default)]
pub enum OpeningStart {
    #[default]
    Open = 0,
    Shut = 1,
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

impl ShipOpening {
    /// How many kinds of opening there are.
    pub const KIND_COUNT: i32 = 15;

    /// What Joins names for the outside of the hull: the sea against its shell, the sky over its decks. Which the outside is at any moment is its height's to say.
    pub const SEA: &str = "sea";

    pub const SKY: &str = "sky";

    /// Godot's duplicate(): another ShipOpening of the same numbers, its lists its own.
    pub fn copy(&self) -> ShipOpening {
        todo!()
    }

    /// The axis (0 x, 1 y, 2 z) it is flat across; -1 when it is not flat across one.
    pub fn facing(&self) -> i32 {
        todo!()
    }

    /// The area water passes through, in m².
    pub fn flow_area(&self) -> f64 {
        todo!()
    }

    /// Every reason this opening cannot be read; empty when it can.
    pub fn problems(&self) -> Vec<String> {
        todo!()
    }

    /// Whether, shut, it can leak or give way.
    pub fn can_fail(&self) -> bool {
        todo!()
    }
}
