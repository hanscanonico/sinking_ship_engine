//! Her boats under davits, dressing the blocker box at a station; the box is what holds bodies off.

use crate::fittings::{stand, stand_scaled, Fittings, Kit};
use crate::quadrant_davits::{self, Stowed};
use glam::Vec3;
use sim::rect2::Rect2;
use sim::ship_blocker::{BlockerShape, ShipBlocker};
use sim::ship_layout::ShipLayout;
use sim::sinking::ship_fitting::FittingKind;

pub const BOAT: &str = "stowed_boat";
pub const DAVIT: &str = "boat_davit";
pub(crate) const CASTING: &[&str] = &[BOAT, DAVIT, quadrant_davits::DAVIT];

pub fn has(kit: &dyn Kit) -> bool {
    kit.has(BOAT) && kit.has(DAVIT)
}

/// The box the boat model is made to (long, high, across), BOAT_OFF left at the edge.
pub(crate) const STOWED: Vec3 = Vec3::new(9.0, 1.5, 3.15);
pub(crate) const BOAT_BEAM: f32 = 2.7;
pub(crate) const BOAT_OFF: f32 = 0.45;

pub(crate) const DAVIT_IN: f32 = 0.7;

pub const SLIVER: f64 = 1e-6;

/// C#'s `Math.Sign`: 0 for 0.
pub(crate) fn sign(value: f64) -> f64 {
    if value > 0.0 {
        1.0
    } else if value < 0.0 {
        -1.0
    } else {
        0.0
    }
}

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
            let side = sign(area.get_center().y);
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

/// A box at a Lifeboat fitting on its side, its outer side a deck's edge, under the sky.
pub fn is_boat(layout: &ShipLayout, blocker: &ShipBlocker) -> bool {
    let Some(structure) = &layout.structure else {
        return false;
    };
    if blocker.shape != BlockerShape::Box {
        return false;
    }
    let area = blocker.area;
    // A wall's box at a station would squash her into a flat, mirrored boat.
    if area.size.y < BOAT_OFF as f64 + BOAT_BEAM as f64 * 0.5 {
        return false;
    }
    let side = sign(area.get_center().y) as i32;
    let mut station = false;
    for fitting in &structure.fittings {
        if fitting.kind == FittingKind::Lifeboat && fitting.side == side {
            station = station || (area.position.x <= fitting.x && fitting.x <= area.end().x);
        }
    }
    if !station {
        return false;
    }
    let edge = if side > 0 {
        area.end().y
    } else {
        area.position.y
    };
    let middle = area.get_center();
    for platform in &layout.platforms {
        if (platform.height - blocker.bottom).abs() > SLIVER
            || !platform.contains(middle.x, middle.y)
        {
            continue;
        }
        let deck_edge = if side > 0 {
            platform.area.end().y
        } else {
            platform.area.position.y
        };
        if (deck_edge - edge).abs() <= SLIVER {
            return open(layout, area, blocker.bottom);
        }
    }
    false
}

/// A room's box against her side at a station is no boat, nor one a deck overhangs.
fn open(layout: &ShipLayout, area: Rect2, deck: f64) -> bool {
    !layout
        .platforms
        .iter()
        .any(|p| p.height > deck + SLIVER && p.area.intersects(area, false))
}
