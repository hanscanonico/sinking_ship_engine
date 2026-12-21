use crate::vec3::Vec3;

/// Gash (HitMapper), Panel (SinkFailures) and Torn (PieceStructure) are made, never in data.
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
    /// Where a room gives way under pressure, one way only: into `opens_toward` (ADR 0311).
    Burst = 15,
}

impl OpeningKind {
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
            15 => Some(OpeningKind::Burst),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Default)]
pub enum OpeningStart {
    #[default]
    Open = 0,
    Shut = 1,
}

impl OpeningStart {
    pub fn from_i32(value: i32) -> Option<OpeningStart> {
        match value {
            0 => Some(OpeningStart::Open),
            1 => Some(OpeningStart::Shut),
            _ => None,
        }
    }
}

/// Where water or air passes between cells, sea or sky: a rectangle flat across one axis. Metres.
#[derive(Clone, Debug)]
pub struct ShipOpening {
    pub name: String,
    pub kind: OpeningKind,
    /// Two cells, or a cell and Sea or Sky.
    pub joins: Vec<String>,
    pub centre: Vec3,
    /// Zero along the one axis it is flat across.
    pub size: Vec3,
    /// m², where the rectangle only says where it is (floor gaps, a leak); 0 takes the rectangle's.
    pub area: f64,
    pub starts: OpeningStart,
    /// The hit finds it the other way: a porthole left open, a watertight door jammed open.
    pub flip_chance: f64,
    pub shuts_at_hit: bool,
    pub shut_time: f64,
    /// Metres of head at which, shut, it leaks (and collapses); 0 for never (SinkFailures).
    pub leak_head: f64,
    pub collapse_head: f64,
    /// m².
    pub leak_area: f64,
    /// A hinged door's: pushed that way it opens at its leak head, against it holds to collapse.
    pub opens_toward: String,
}

impl Default for ShipOpening {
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
    pub const KIND_COUNT: i32 = 16;

    /// Sea or sky, the outside is whichever its height says at the moment.
    pub const SEA: &str = "sea";

    pub const SKY: &str = "sky";

    /// Godot's duplicate().
    pub fn copy(&self) -> ShipOpening {
        self.clone()
    }

    /// The axis (0 x, 1 y, 2 z) it is flat across; -1 for none.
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

        if self.kind == OpeningKind::Burst
            && (self.starts != OpeningStart::Shut
                || self.collapse_head <= 0.0
                || self.opens_toward.is_empty())
        {
            found.push(format!(
                "structure: burst {name} must start shut, with a head it gives way at and a way"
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

    /// Stove in by the sea or her water, rather than blown out by the room's own air.
    pub fn bursts_in(&self) -> bool {
        self.kind == OpeningKind::Burst && self.joins.first() == Some(&self.opens_toward)
    }

    pub fn can_fail(&self) -> bool {
        self.leak_head > 0.0 || self.collapse_head > 0.0
    }
}

fn is_outside(place: &str) -> bool {
    place == ShipOpening::SEA || place == ShipOpening::SKY
}
