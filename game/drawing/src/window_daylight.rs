//! The day let in through her windows and portholes: each daylit pane is a rectangle of light
//! the size of its glass, facing in, as bright as the sky it sees (`nits`), lighting only her
//! insides, shadowless; the MOST nearest the eye within REACH, none under water.

use crate::axes;
pub use crate::fittings::Pane;
use glam::Vec3;
use sim::ship_pose::ShipPose;
use sim::sinking::cell_map::CellMap;

/// How bright the sky a pane looks out at is, in nits, with the sun high, and how much of it the
/// glass lets through.
pub const DAY_NITS: f32 = 1500.0;
pub const THROUGH: f32 = 0.8;

/// The sun's height, in degrees, at which the sky is DAY_NITS: the afternoon's (SceneAuthoring).
pub const HIGH_SUN: f32 = 38.0;

/// How many panes let the day in at once, how far from the eye one still does, and how far into
/// her room its light reaches.
pub const MOST: usize = 24;
pub const REACH: f32 = 14.0;
pub const RANGE: f32 = 6.0;

/// How bright, in nits, the day through a pane is with the sun so many degrees up: DAY_NITS
/// through the glass at HIGH_SUN, as the sine of its height falls below, none under the horizon.
pub fn nits(sun_degrees: f32) -> f32 {
    let share = (sun_degrees.to_radians().sin() / HIGH_SUN.to_radians().sin()).clamp(0.0, 1.0);
    DAY_NITS * THROUGH * share
}

/// The sun's height over the horizon, in degrees, from the way its light goes.
pub fn sun_degrees(sun_forward: Vec3) -> f32 {
    (-sun_forward.normalize().y)
        .clamp(-1.0, 1.0)
        .asin()
        .to_degrees()
}

/// Whether a pane lets the day in under a pose: over the sea, and over its room's water.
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

/// A pane's light as laid this frame: its glass's middle (ship space), the way into her room,
/// its glass's size, and how bright it is, in nits.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PaneLight {
    pub pane: usize,
    pub at: Vec3,
    pub inward: Vec3,
    pub wide: f32,
    pub high: f32,
    pub nits: f32,
}

/// Her panes that let the day in.
pub struct WindowDaylight {
    panes: Vec<Pane>,
}

impl WindowDaylight {
    pub fn new(panes: Vec<Pane>) -> WindowDaylight {
        WindowDaylight { panes }
    }

    /// How many panes let the day in.
    pub fn count(&self) -> usize {
        self.panes.len()
    }

    /// How many lights the pool holds: MOST, or as many as she has panes.
    pub fn pool(&self) -> usize {
        MOST.min(self.panes.len())
    }

    pub fn panes(&self) -> &[Pane] {
        &self.panes
    }

    /// The pool laid on the dry panes nearest the eye (a point of her ship space) within REACH,
    /// each as bright as the day is (`nits`): the lights lit this frame, at most `pool()`.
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
