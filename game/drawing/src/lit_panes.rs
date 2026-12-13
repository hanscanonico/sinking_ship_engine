//! Her panes from outside: glowing as their cell is lit, dark once water is over the lowest.

use crate::ship_lamps::{EMERGENCY_LUMENS, LUMENS};
use crate::window_daylight::{DAY_NITS, THROUGH};
use glam::Vec3 as GVec3;
use sim::ship_pose::ShipPose;
use sim::sinking::ship_power::Power;
use sim::vec3::Vec3;

pub use crate::port_fittings::{lit_key as key, LIT_PROUD as PROUD};

/// An apart name's start, the cell's number after it.
pub const PREFIX: &str = "lit panes of cell ";

/// Nits, once the day has gone.
pub const NITS: f32 = 35.0;

/// Her lamps' light off the cream and timber a room is lined with.
pub const LINING: GVec3 = GVec3::new(0.95, 0.88, 0.76);

/// A room's walls by day, as a share of the day through its panes.
pub(crate) const DAY_SHARE: f32 = 0.015;

/// Nits: a smaller change of the glow lights no pane again.
const SETTLED: f32 = 0.1;

/// Not a pane's broken look.
pub fn is_lit(name: &str) -> bool {
    name.starts_with(PREFIX)
}

pub fn cell_of(name: &str) -> Option<i32> {
    name.strip_prefix(PREFIX)?.parse().ok()
}

/// Nits: NITS once the sun is down, none in the afternoon's full day.
pub fn glow(day_nits: f32) -> f32 {
    let day = (day_nits / (DAY_NITS * THROUGH)).clamp(0.0, 1.0);
    NITS * (1.0 - day)
}

pub fn day_glow(day_nits: f32) -> f32 {
    DAY_SHARE * day_nits.max(0.0)
}

/// `filament` is Shoal's `kelvin(KELVIN)`.
pub fn light(power: Power, flooded: bool, glow: f32, day: f32, filament: GVec3) -> GVec3 {
    if flooded {
        return GVec3::ZERO;
    }

    let share = match power {
        Power::Main => 1.0,
        Power::Emergency => EMERGENCY_LUMENS / LUMENS,
        Power::Dark => 0.0,
    };
    let lamps = filament * LINING * (glow * share);
    lamps + (LINING * day)
}

pub fn power_of(pose: &ShipPose, cell: i32, lowest: Vec3) -> Power {
    if flooded(pose, cell, lowest) {
        return Power::Dark;
    }

    if (cell as usize) < pose.lit.len() {
        Power::from_i32(pose.lit[cell as usize] as i32).unwrap_or(Power::Dark)
    } else {
        Power::Main
    }
}

pub fn flooded(pose: &ShipPose, cell: i32, lowest: Vec3) -> bool {
    let height = pose.world_height(lowest);
    height <= 0.0 || ((cell as usize) < pose.levels.len() && pose.levels[cell as usize] >= height)
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shown {
    pub group: usize,
    pub shown: bool,
    pub light: GVec3,
}

pub struct LitPanes {
    cells: Vec<i32>,
    lowest: Vec<Vec3>,
    shown: Vec<i32>,
    glow: f32,
    day: f32,
}

impl LitPanes {
    /// Each group a cell and its lowest pane (ship space), hidden till shown.
    pub fn new(groups: Vec<(i32, Vec3)>) -> LitPanes {
        let count = groups.len();
        let (cells, lowest) = groups.into_iter().unzip();
        LitPanes {
            cells,
            lowest,
            shown: vec![-1; count],
            glow: -1.0,
            day: -1.0,
        }
    }

    pub fn count(&self) -> usize {
        self.cells.len()
    }

    pub fn lit(&self) -> usize {
        self.shown
            .iter()
            .filter(|&&power| power > Power::Dark as i32)
            .count()
    }

    /// Only the groups changed since last shown.
    pub fn show(&mut self, pose: &ShipPose, day_nits: f32, filament: GVec3) -> Vec<Shown> {
        let glow = glow(day_nits);
        let day = day_glow(day_nits);
        let again = (glow - self.glow).abs() > SETTLED || (day - self.day).abs() > SETTLED;
        if again {
            self.glow = glow;
            self.day = day;
        }

        let mut changed = Vec::new();
        for index in 0..self.cells.len() {
            let (cell, lowest) = (self.cells[index], self.lowest[index]);
            let mut power = power_of(pose, cell, lowest);
            let flooded = power == Power::Dark && flooded(pose, cell, lowest);
            if self.glow <= SETTLED {
                power = Power::Dark;
            }

            // Its power, or -2 where it is flooded.
            let state = if flooded { -2 } else { power as i32 };
            if state == self.shown[index] && !again {
                continue;
            }

            self.shown[index] = state;
            let light = light(power, flooded, self.glow, self.day, filament);
            changed.push(Shown {
                group: index,
                shown: light.max_element() > 0.0,
                light,
            });
        }

        changed
    }
}
