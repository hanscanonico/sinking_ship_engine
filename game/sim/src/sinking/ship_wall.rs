//! A watertight wall (§5b.2): across the hull, a bulkhead, or along it, as a hold's side. Water
//! cannot pass it below its top; a top short of the deck above lets water spill over (an
//! OverWall opening). From SH31 it is panels — where it parts two cells, one panel — each of
//! which starts to leak at one head of water across it and gives way at another, a wall the hit
//! ended beside at a share of both (§5b.1). Ship-local metres (D6).
//!
//! Ported from the C# `Sinking/ShipWall.cs`.

use crate::vec2::Vec2;

/// Across stands at x = At, Along at z = At.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Default)]
pub enum WallAxis {
    #[default]
    Across = 0,
    Along = 1,
}

impl WallAxis {
    /// How many values it has (C#'s `...Count` beside an enum).
    pub const COUNT: i32 = 2;

    /// The value of a number, as C#'s cast from `int` (a loader's `ReadEnum`, a snapshot's field).
    pub fn from_i32(value: i32) -> Option<WallAxis> {
        match value {
            0 => Some(WallAxis::Across),
            1 => Some(WallAxis::Along),
            _ => None,
        }
    }
}

/// A watertight wall (§5b.2): across the hull, a bulkhead, or along it, as a hold's side. Water cannot pass it below its top; a top short of the deck above lets water spill over (an OverWall opening). From SH31 it is panels — where it parts two cells, one panel — each of which starts to leak at one head of water across it and gives way at another, a wall the hit ended beside at a share of both (§5b.1). Ship-local metres (D6).
#[derive(Clone, Debug)]
pub struct ShipWall {
    pub name: String,
    pub axis: WallAxis,
    pub at: f64,
    /// From and to along the hull's other horizontal axis: z when Across, x when Along.
    pub span: Vec2,
    pub bottom: f64,
    pub top: f64,
    /// The head of water across it, in metres, at which it gives way.
    pub collapse_head: f64,
    /// The head at which a panel of it starts to leak, 0 for never, and the area, in m², a leaking panel passes.
    pub leak_head: f64,
    pub leak_area: f64,
    /// The cells it parts, by name, on either side.
    pub cells: Vec<String>,
}

impl Default for ShipWall {
    /// The C# field initializers; C#'s own default where there is none.
    fn default() -> Self {
        ShipWall {
            name: String::new(),
            axis: Default::default(),
            at: 0.0,
            span: Default::default(),
            bottom: 0.0,
            top: 0.0,
            collapse_head: 0.0,
            leak_head: 0.0,
            leak_area: 0.0,
            cells: Default::default(),
        }
    }
}

impl ShipWall {
    /// Godot's duplicate(): another ShipWall of the same numbers, its lists its own.
    pub fn copy(&self) -> ShipWall {
        self.clone()
    }

    /// Every reason this wall cannot be read; empty when it can.
    pub fn problems(&self) -> Vec<String> {
        let mut found = Vec::new();
        let name = &self.name;
        if name.is_empty() {
            found.push("structure: a wall has no name".to_string());
        }

        if self.span.y <= self.span.x || self.top <= self.bottom {
            found.push(format!("structure: wall {name} has no area"));
        }

        if self.collapse_head <= 0.0 {
            found.push(format!("structure: wall {name} needs a collapse head"));
        }

        if self.leak_head < 0.0 || self.leak_head > self.collapse_head || self.leak_area < 0.0 {
            found.push(format!(
                "structure: wall {name} leaks under its collapse head, by an area"
            ));
        }

        if self.cells.len() < 2 {
            found.push(format!("structure: wall {name} parts no cells"));
        }

        found
    }
}
