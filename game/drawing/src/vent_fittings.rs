//! Her ventilators (tools/models/vents.py), scaled to the cylinder a body is held off.

use crate::fittings::{stand_scaled, Fittings, Kit};
use crate::sail_rig::is_vent;
use glam::Vec3;

pub const COWL: &str = "cowl_vent";
pub const MUSHROOM: &str = "mushroom_vent";
pub(crate) const CASTING: &[&str] = &[COWL, MUSHROOM];

pub const MAST_FROM: f64 = crate::sail_rig::MAST_FROM;

/// A trunk this round or more takes a cowl, a thinner one a mushroom.
pub(crate) const COWL_FROM: f64 = 0.28;

/// The sizes the models are made at (m).
pub(crate) const COWL_RADIUS: f32 = 0.3;
pub const COWL_TALL: f32 = 2.5;
pub(crate) const MUSHROOM_RADIUS: f32 = 0.25;
pub const MUSHROOM_TALL: f32 = 0.8;

pub fn has(kit: &dyn Kit) -> bool {
    kit.has(COWL) && kit.has(MUSHROOM)
}

pub fn dress(fittings: &mut Fittings) {
    if !has(fittings.kit()) {
        return;
    }
    let bow = crate::axes::BOW;
    let starboard = crate::axes::STARBOARD;
    let layout = fittings.layout();
    for blocker in &layout.blockers {
        if !is_vent(blocker) {
            continue;
        }
        let cowl = blocker.radius >= COWL_FROM;
        let across = blocker.radius as f32 / if cowl { COWL_RADIUS } else { MUSHROOM_RADIUS };
        let up =
            (blocker.top - blocker.bottom) as f32 / if cowl { COWL_TALL } else { MUSHROOM_TALL };
        let foot = crate::axes::point_of(blocker.centre.x, blocker.bottom, blocker.centre.y);
        fittings.add(
            if cowl { COWL } else { MUSHROOM },
            stand_scaled(foot, starboard, bow, Vec3::Y, Vec3::new(across, across, up)),
            false,
        );
    }
}
