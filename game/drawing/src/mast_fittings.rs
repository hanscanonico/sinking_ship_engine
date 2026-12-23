//! Parts are made for a mast of MADE_FOR radius and scaled across; the mast is her body's.

use crate::fittings::{stand, stand_scaled, Fittings};
use crate::sail_rig::{is_mast, under_sail};
use crate::spars;
use glam::Vec3;

pub(crate) const CROSSTREE: &str = "mast_crosstree";
pub(crate) const LIGHT: &str = "masthead_light";
pub(crate) const CLEAT_PART: &str = "mast_cleat";

pub const MADE_FOR: f64 = 0.2;

/// A share of the mast's height, down from its head.
pub(crate) const CROSSTREE_DOWN: f64 = 0.22;

pub(crate) const MASTHEAD_UNDER: f64 = 0.4;
pub(crate) const LENS_UP: f64 = 0.13;

pub(crate) const CLEAT: f64 = 1.3;

pub fn dress(fittings: &mut Fittings) {
    let kit = fittings.kit();
    if !kit.has(CROSSTREE) || !kit.has(LIGHT) || !kit.has(CLEAT_PART) {
        return;
    }
    let layout = fittings.layout();

    // A ship under sail shows no steaming light (SailRig).
    let steaming = !under_sail(layout);
    if let Some(fore) = spars::masts(layout).last() {
        let light = fore.light();
        let shelf = light - Vec3::Y * LENS_UP as f32;
        let (across, bow) = (crate::axes::STARBOARD, crate::axes::BOW);
        fittings.add(LIGHT, stand(shelf, across, bow, Vec3::Y), false);
        return;
    }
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

        let tree = crate::axes::point_of(centre.x, yard, centre.y);
        fittings.add(
            CROSSTREE,
            stand_scaled(tree, starboard, bow, up, Vec3::new(across, across, 1.0)),
            false,
        );

        if steaming {
            let shelf =
                crate::axes::point_of(centre.x + radius, yard - MASTHEAD_UNDER - LENS_UP, centre.y);
            fittings.add(LIGHT, stand(shelf, starboard, bow, up), false);
        }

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
