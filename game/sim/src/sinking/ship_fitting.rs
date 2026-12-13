use crate::sim_math::SimMath;
use crate::vec3::Vec3;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Default)]
pub enum FittingKind {
    #[default]
    Lifeboat = 0,
    Funnel = 1,
    Generator = 2,
    Pump = 3,
}

impl FittingKind {
    pub const COUNT: i32 = 4;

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

/// A lifeboat (a label and a sight, never a rule), funnel, generator or pump. Ship-local metres.
#[derive(Clone, Debug)]
pub struct ShipFitting {
    pub kind: FittingKind,
    pub name: String,
    /// 1 starboard (+z), -1 port.
    pub side: i32,
    pub x: f64,
    /// Degrees. LIFEBOAT: high side's boats useless past it; FUNNEL: stays go; GENERATOR: stops.
    pub list_limit_deg: f64,
    pub trim_limit_deg: f64,
    pub base: Vec3,
    /// FUNNEL; `crushes`: platforms too light to take it, a roof it lands on giving way.
    pub height: f64,
    pub radius: f64,
    pub fall_time: f64,
    pub crushes: Vec<String>,
    /// GENERATOR: drowned for good by this depth (m) over its foot.
    pub drowns_at: f64,
    pub recovers_deg: f64,
    pub emergency_minutes: f64,
    pub emergency_cells: Vec<String>,
    /// It stops for good once none stays dry; none named: only its own limits stop it.
    pub boiler_cells: Vec<String>,
    /// GENERATOR, PUMP. `rate`: m³/s a pump lifts to the sea while the generator runs.
    pub cell: String,
    pub rate: f64,
}

impl Default for ShipFitting {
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
    /// Godot's duplicate().
    pub fn copy(&self) -> ShipFitting {
        self.clone()
    }

    pub fn problems(&self) -> Vec<String> {
        let mut found = Vec::new();
        let name = &self.name;
        if name.is_empty() || SimMath::abs_i32(self.side) != 1 {
            found.push("structure: a fitting needs a name and a side, 1 or -1".to_string());
        }

        if self.kind == FittingKind::Lifeboat
            && (self.list_limit_deg <= 0.0 || self.list_limit_deg >= 90.0)
        {
            found.push(format!(
                "structure: lifeboat {name}'s list limit must be within 0…90°"
            ));
        }

        if (self.kind == FittingKind::Funnel || self.kind == FittingKind::Generator)
            && (self.list_limit_deg <= 0.0
                || self.list_limit_deg >= 90.0
                || self.trim_limit_deg <= 0.0
                || self.trim_limit_deg >= 90.0)
        {
            found.push(format!("structure: {name}'s limits must be within 0…90°"));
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
