//! What her masts carry, set down on each mast her data has: a cylinder of her blockers
//! narrower than a funnel (ShipDrawing.FunnelRadius), taller than any ventilator
//! (VENT_TALLEST) and no named piece of her gear — the Godot game's DeckWorks.mast (Unity's
//! `MastFittings`). A crosstree CROSSTREE_DOWN of the mast's height under its head, the
//! steaming light on its fore face MASTHEAD_UNDER under the crosstree (but on a ship under
//! sail, SailRig), and a belaying cleat either side CLEAT over its foot. Each part is made for
//! a mast of the models' radius (tools/models/masts.py) and set down for any other scaled
//! across to its own. The mast itself is her data's cylinder, drawn with her body
//! (ShipDrawing). `is_mast` and `is_funnel` are `sail_rig`'s.

use crate::fittings::{stand, stand_scaled, Fittings};
use crate::sail_rig::{is_mast, under_sail};
use glam::Vec3;

pub(crate) const CROSSTREE: &str = "mast_crosstree";
pub(crate) const LIGHT: &str = "masthead_light";
pub(crate) const CLEAT_PART: &str = "mast_cleat";

/// The radius the parts are made for.
pub const MADE_FOR: f64 = 0.2;

/// A cylinder no taller than this is a ventilator, not a mast.
pub const VENT_TALLEST: f64 = crate::sail_rig::VENT_TALLEST;

/// The crosstree's foot under the mast's head, as a share of its height.
pub(crate) const CROSSTREE_DOWN: f64 = 0.22;

/// How far under the crosstree's foot the steaming light's lens is, and its shelf under that.
pub(crate) const MASTHEAD_UNDER: f64 = 0.4;
pub(crate) const LENS_UP: f64 = 0.13;

/// How high over the mast's foot its cleats are.
pub(crate) const CLEAT: f64 = 1.3;

pub fn dress(fittings: &mut Fittings) {
    let kit = fittings.kit();
    if !kit.has(CROSSTREE) || !kit.has(LIGHT) || !kit.has(CLEAT_PART) {
        return;
    }
    let layout = fittings.layout();

    // A ship under sail shows no steaming light (SailRig).
    let steaming = !under_sail(layout);
    for blocker in &layout.blockers {
        if !is_mast(layout, blocker) {
            continue;
        }
        let radius = blocker.radius;
        let across = (radius / MADE_FOR) as f32;
        let centre = blocker.centre;
        let yard = blocker.top - (blocker.top - blocker.bottom) * CROSSTREE_DOWN;
        let bow = crate::axes::BOW;
        let starboard = crate::axes::STARBOARD;
        let up = Vec3::Y;

        // The crosstree's arms athwart her (a part's X), its trestle trees fore and aft.
        let tree = crate::axes::point_of(centre.x, yard, centre.y);
        fittings.add(
            CROSSTREE,
            stand_scaled(tree, starboard, bow, up, Vec3::new(across, across, 1.0)),
            false,
        );

        // The steaming light out of the mast's fore face, under the crosstree.
        if steaming {
            let shelf =
                crate::axes::point_of(centre.x + radius, yard - MASTHEAD_UNDER - LENS_UP, centre.y);
            fittings.add(LIGHT, stand(shelf, starboard, bow, up), false);
        }

        // A cleat on each side of it, standing out athwart.
        for side in [-1.0, 1.0] {
            let face =
                crate::axes::point_of(centre.x, blocker.bottom + CLEAT, centre.y + side * radius);
            let outward = crate::axes::point_of(0.0, 0.0, side);
            fittings.add(
                CLEAT_PART,
                stand(face, bow * side as f32, outward, up),
                false,
            );
        }
    }
}
