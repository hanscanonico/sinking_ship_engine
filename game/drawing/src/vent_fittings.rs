//! Her ventilators, one on each her data has: a cylinder of her blockers narrower than a
//! funnel (ShipDrawing.FunnelRadius), no taller than MastFrom and no named piece of her gear —
//! the Godot game's DeckFurniture.is_vent (Unity's `VentFittings`). A trunk narrower than
//! COWL_FROM is a mushroom vent, a wider one a cowl vent with its mouth to her bow; each is
//! the model made for one trunk (tools/models/vents.py), set down scaled across to the
//! trunk's radius and up to the blocker's height, so it fills the cylinder a body is held off
//! and no more (D6). `is_vent` is `sail_rig::is_vent`.

use crate::fittings::{stand_scaled, Fittings, Kit};
use crate::sail_rig::is_vent;
use glam::Vec3;

pub const COWL: &str = "cowl_vent";
pub const MUSHROOM: &str = "mushroom_vent";

/// A cylinder this tall or taller is a mast, not a ventilator.
pub const MAST_FROM: f64 = crate::sail_rig::MAST_FROM;

/// A trunk this round or more takes a cowl.
pub(crate) const COWL_FROM: f64 = 0.28;

/// The trunks and heights the models are made for.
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
