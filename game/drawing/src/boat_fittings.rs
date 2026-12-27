//! Her boats under davits, dressing the blocker box at a station; the box is what holds bodies off.

use crate::boat_boxes::{is_boat, BOAT_BEAM, BOAT_OFF};
use crate::fittings::Fittings;
use crate::part_kit::Kit;
use crate::quadrant_davits::{self, Stowed};
use crate::stands::{stand, stand_scaled};
use glam::Vec3;
use sim::rect2::Rect2;
use sim::ship_layout::ShipLayout;
use sim::sim_math::SimMath;

pub const BOAT: &str = "stowed_boat";
pub const DAVIT: &str = "boat_davit";
pub(crate) const CASTING: &[&str] = &[BOAT, DAVIT, quadrant_davits::DAVIT];

pub fn has(kit: &dyn Kit) -> bool {
    kit.has(BOAT) && kit.has(DAVIT)
}

/// The box the boat model is made to (long, high, across), BOAT_OFF left at the edge.
pub(crate) const STOWED: Vec3 = Vec3::new(9.0, 1.5, 3.15);

pub(crate) const DAVIT_IN: f32 = 0.7;

pub fn dress(fittings: &mut Fittings) {
    let layout = fittings.layout();
    if !fittings.kit().has(BOAT) || !fittings.kit().has(DAVIT) {
        return;
    }
    let quadrants = quadrant_davits::has(fittings.kit()) && quadrant_davits::hers(layout);
    for (boat, scale) in stowed(layout) {
        // A part's -Y is its way in.
        let along = crate::axes::BOW;
        let up = Vec3::Y;
        let inward = crate::axes::point_of(0.0, 0.0, -boat.side);
        let across = boat.edge - boat.side * boat.keel_in;
        let keel = crate::axes::point_of(boat.middle, boat.deck, across);
        fittings.add(BOAT, stand_scaled(keel, along, inward, up, scale), false);
        if quadrants {
            quadrant_davits::dress(fittings, &boat);
            continue;
        }
        for end in [-1.0, 1.0] {
            let x = boat.middle + end * (boat.half - DAVIT_IN as f64);
            let foot = crate::axes::point_of(x, boat.deck, boat.edge);
            fittings.add(DAVIT, stand(foot, along, inward, up), false);
        }
    }
}

/// Her boats on their chocks, each with its model's scale.
pub fn stowed(layout: &ShipLayout) -> Vec<(Stowed, Vec3)> {
    let boats = layout.blockers.iter().filter(|box_| is_boat(layout, box_));
    boats
        .map(|blocker| {
            let area = blocker.area;
            let side = SimMath::sign(area.get_center().y);
            let tall = blocker.top - blocker.bottom;
            let scale = scale(area, tall as f32);
            let boat = Stowed {
                middle: area.get_center().x,
                half: area.size.x * 0.5,
                deck: blocker.bottom,
                edge: if side > 0.0 {
                    area.end().y
                } else {
                    area.position.y
                },
                side,
                keel_in: BOAT_OFF as f64 + BOAT_BEAM as f64 * scale.y as f64 * 0.5,
                tall,
            };
            (boat, scale)
        })
        .collect()
}

/// In the part's own X, Y, Z: its box against STOWED, the beam what is left past BOAT_OFF.
pub fn scale(area: Rect2, height: f32) -> Vec3 {
    let boxed = Vec3::new(area.size.x as f32, height, area.size.y as f32);
    if (boxed - STOWED).length_squared() < 1e-6 {
        return Vec3::ONE;
    }
    Vec3::new(
        boxed.x / STOWED.x,
        (boxed.z - BOAT_OFF) / BOAT_BEAM,
        boxed.y / STOWED.y,
    )
}
