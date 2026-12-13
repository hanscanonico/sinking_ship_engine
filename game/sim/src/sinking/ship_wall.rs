use crate::vec2::Vec2;

/// Across stands at x = At, Along at z = At.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Default)]
pub enum WallAxis {
    #[default]
    Across = 0,
    Along = 1,
}

impl WallAxis {
    pub const COUNT: i32 = 2;

    pub fn from_i32(value: i32) -> Option<WallAxis> {
        match value {
            0 => Some(WallAxis::Across),
            1 => Some(WallAxis::Along),
            _ => None,
        }
    }
}

/// A watertight wall, across her (a bulkhead) or along: water passes only over its top.
#[derive(Clone, Debug)]
pub struct ShipWall {
    pub name: String,
    pub axis: WallAxis,
    pub at: f64,
    /// Along the other horizontal axis: z when Across, x when Along.
    pub span: Vec2,
    pub bottom: f64,
    pub top: f64,
    /// Metres of head across it.
    pub collapse_head: f64,
    /// 0 for never; the area, m², a leaking panel passes.
    pub leak_head: f64,
    pub leak_area: f64,
    pub cells: Vec<String>,
}

impl Default for ShipWall {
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
    /// Godot's duplicate().
    pub fn copy(&self) -> ShipWall {
        self.clone()
    }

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
