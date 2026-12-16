//! Each daylit pane a shadowless rect light the size of its glass, lighting only her insides.

use crate::axes;
pub use crate::fittings::Pane;
use sim::ship_pose::ShipPose;
use sim::sinking::cell_map::CellMap;

/// The sky a pane sees with the sun high, in nits.
pub const DAY_NITS: f32 = 1500.0;
pub const THROUGH: f32 = 0.8;

/// Degrees: the afternoon's sun (SceneAuthoring).
pub const HIGH_SUN: f32 = 38.0;

/// Falls with the sine of the sun's height under HIGH_SUN, none under the horizon.
pub fn nits(sun_degrees: f32) -> f32 {
    let share = (sun_degrees.to_radians().sin() / HIGH_SUN.to_radians().sin()).clamp(0.0, 1.0);
    DAY_NITS * THROUGH * share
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
