//! Her portholes and windows seen from the open air with a room of hers behind them (Unity's
//! `LitPanes`, #195): each pane glows warm as the cell behind it is lit, so at dusk a liner
//! reads by her lit ports. `port_fittings` sets each such pane down apart again, a hair proud of
//! its dark glass (LIT_PROUD), gathered by the cell behind it (`lit_key`); this shows a cell's
//! while the pose has that cell lit — dimmed on her emergency power — and its water and the sea
//! under its lowest pane, and hides it otherwise. By day a room's lamps are lost in the daylight
//! that fills it (#217): the lamps' glow comes up as the day goes (`glow`), and by day the pane
//! shows the room as the day lights it, dim behind the sky the glass mirrors (`day_glow`, #275).
//! Presentation only (D5).
//!
//! **Client glue.** At load, for each of `Fittings::aparts` whose name `is_lit` (its cell by
//! `cell_of`), find the lowest point of its meshes' bounds in her ship space and hand
//! `LitPanes::new` the (cell, lowest point) pairs. Each frame `show(pose, day_nits, filament)`
//! (`filament` = Shoal's `kelvin(ship_lamps::KELVIN)`; `day_nits` = `window_daylight::nits` of
//! the sun's height); for each group it hands back, draw it while `shown` and set its lit-pane
//! material's glow (`_Glow`, the light of the walls of the room behind it, in nits) to `light`.

use crate::ship_lamps::{EMERGENCY_LUMENS, LUMENS};
use crate::window_daylight::{DAY_NITS, THROUGH};
use glam::Vec3 as GVec3;
use sim::ship_pose::ShipPose;
use sim::sinking::ship_power::Power;
use sim::vec3::Vec3;

pub use crate::port_fittings::{lit_key as key, LIT_PROUD as PROUD};

/// What a lit pane's apart name begins with, the cell's number after it.
pub const PREFIX: &str = "lit panes of cell ";

/// How bright a pane with a lit room behind it is, in nits, once the day has gone.
pub const NITS: f32 = 35.0;

/// What the eye outside sees of a lit room through its glass: her lamps' light off the cream
/// and timber it is lined with.
pub const LINING: GVec3 = GVec3::new(0.95, 0.88, 0.76);

/// How bright the walls of a room are by day against the day through its panes.
pub(crate) const DAY_SHARE: f32 = 0.015;

/// A change of the glow, in nits, small enough not to light the panes again for.
const SETTLED: f32 = 0.1;

/// Whether an apart name is a cell's lit panes, not a pane's broken look.
pub fn is_lit(name: &str) -> bool {
    name.starts_with(PREFIX)
}

/// The cell of a lit panes' apart name.
pub fn cell_of(name: &str) -> Option<i32> {
    name.strip_prefix(PREFIX)?.parse().ok()
}

/// How bright a lit room's panes glow, in nits, with the day through a pane so bright: NITS once
/// the sun is down, none in the afternoon's full day.
pub fn glow(day_nits: f32) -> f32 {
    let day = (day_nits / (DAY_NITS * THROUGH)).clamp(0.0, 1.0);
    NITS * (1.0 - day)
}

/// How bright the walls of a room behind a pane are by the day alone, in nits.
pub fn day_glow(day_nits: f32) -> f32 {
    DAY_SHARE * day_nits.max(0.0)
}

/// The light of the walls of a room behind a pane, in nits and its colour: its lamps' glow in
/// their colour (`filament`, Shoal's `kelvin(KELVIN)`) off its lining, dimmed on her emergency
/// power and none without power, over the day's off its lining; none where flooded.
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

/// The power a cell's panes glow on under a pose: its lamps', and none once its water or the
/// sea stands at its lowest pane.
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

/// Whether a cell's lowest pane is under the sea or under the cell's water.
pub fn flooded(pose: &ShipPose, cell: i32, lowest: Vec3) -> bool {
    let height = pose.world_height(lowest);
    height <= 0.0 || ((cell as usize) < pose.levels.len() && pose.levels[cell as usize] >= height)
}

/// A group of lit panes as shown: whether it is drawn, and its glow.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shown {
    pub group: usize,
    pub shown: bool,
    pub light: GVec3,
}

/// Her lit panes, cell by cell.
pub struct LitPanes {
    cells: Vec<i32>,
    lowest: Vec<Vec3>,
    shown: Vec<i32>,
    glow: f32,
    day: f32,
}

impl LitPanes {
    /// Over the lit panes' groups, each a cell and its lowest pane (ship space), hidden till shown.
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

    /// How many are shown lit now.
    pub fn lit(&self) -> usize {
        self.shown
            .iter()
            .filter(|&&power| power > Power::Dark as i32)
            .count()
    }

    /// Shows each cell's panes as the pose has the cell lit, as bright as the day lets them show,
    /// over the day's own light in the room: the groups changed since last shown.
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

            // Shown as: its power, or -2 where it is flooded.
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
