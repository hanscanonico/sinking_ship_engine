//! Each daylit pane a shadowless rect light the size of its glass, lighting only her insides.

use crate::axes;
pub use crate::fittings::Pane;
use glam::Vec3;
use sim::ship_pose::ShipPose;
use sim::sinking::cell_map::CellMap;

/// The sky a pane sees with the sun high, in nits.
pub const DAY_NITS: f32 = 1500.0;
pub const THROUGH: f32 = 0.8;

/// Degrees: the afternoon's sun (SceneAuthoring).
pub const HIGH_SUN: f32 = 38.0;

pub const MOST: usize = 24;
/// Metres from the eye.
pub const REACH: f32 = 14.0;
/// Metres into her room.
pub const RANGE: f32 = 6.0;

/// Falls with the sine of the sun's height under HIGH_SUN, none under the horizon.
pub fn nits(sun_degrees: f32) -> f32 {
    let share = (sun_degrees.to_radians().sin() / HIGH_SUN.to_radians().sin()).clamp(0.0, 1.0);
    DAY_NITS * THROUGH * share
}

pub fn sun_degrees(sun_forward: Vec3) -> f32 {
    (-sun_forward.normalize().y)
        .clamp(-1.0, 1.0)
        .asin()
        .to_degrees()
}

/// Over the sea, and over its room's water.
pub fn dry(pose: &ShipPose, pane: &Pane) -> bool {
    let glass = axes::to_sim(pane.at);
    let height = pose.world_height(glass);
    if height <= 0.0 {
        return false;
    }

    let cell = pose.cell_at(axes::to_sim(pane.at + (pane.inward * 0.1)));
    cell == CellMap::NONE
        || cell as usize >= pose.levels.len()
        || pose.levels[cell as usize] < height
}

/// `at` in ship space, `nits` in nits.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PaneLight {
    pub pane: usize,
    pub at: Vec3,
    pub inward: Vec3,
    pub wide: f32,
    pub high: f32,
    pub nits: f32,
}

pub struct WindowDaylight {
    panes: Vec<Pane>,
}

impl WindowDaylight {
    pub fn new(panes: Vec<Pane>) -> WindowDaylight {
        WindowDaylight { panes }
    }

    pub fn count(&self) -> usize {
        self.panes.len()
    }

    pub fn pool(&self) -> usize {
        MOST.min(self.panes.len())
    }

    pub fn panes(&self) -> &[Pane] {
        &self.panes
    }

    /// The dry panes nearest the eye (ship space) within REACH, at most `pool()`.
    pub fn show(&self, pose: &ShipPose, eye: Vec3, nits: f32) -> Vec<PaneLight> {
        let mut near: Vec<(f32, usize)> = Vec::new();
        if nits > 0.0 {
            for (index, pane) in self.panes.iter().enumerate() {
                let far = (pane.at - eye).length_squared();
                if far < REACH * REACH {
                    near.push((far, index));
                }
            }

            near.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
        }

        let mut lit = Vec::new();
        for &(_, index) in &near {
            if lit.len() >= self.pool() {
                break;
            }

            let pane = &self.panes[index];
            if !dry(pose, pane) {
                continue;
            }

            lit.push(PaneLight {
                pane: index,
                at: pane.at,
                inward: pane.inward,
                wide: pane.wide,
                high: pane.high,
                nits,
            });
        }

        lit
    }
}
