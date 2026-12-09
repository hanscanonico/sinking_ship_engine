//! Her boats, stowed on chocks under their davits where her data has a boat: a box of her
//! blockers at one of her structure's boat stations (its Lifeboat fittings), on the fitting's
//! side, out to the edge of the deck it stands on with the sky over it — the Godot game's
//! DeckFurniture rule, but for the sky: a room's box against her side under a deck is no boat
//! (Unity's `BoatFittings`). The boat (tools/models/boats.py) fills its box over its stems: a
//! lifeboat's box is the model's, a smaller boat's — a cutter's — is drawn smaller to it, its
//! beam all the box leaves past BOAT_OFF from the edge. A davit stands at the deck's edge
//! DAVIT_IN in from each end, its arm over the boat to its head and its fall down to the
//! boat's hook. The box is what a body is held off; the boat only dresses it (D6). A station
//! with no box has no boat drawn.

use crate::fittings::{stand, stand_scaled, Fittings};
use glam::Vec3;
use sim::rect2::Rect2;
use sim::ship_blocker::{BlockerShape, ShipBlocker};
use sim::ship_layout::ShipLayout;
use sim::sinking::ship_fitting::FittingKind;
use sim::vec2::Vec2;

pub const BOAT: &str = "stowed_boat";
pub const DAVIT: &str = "boat_davit";

/// The box the boat model is made to: long, high and across, with the BOAT_OFF it leaves at the edge.
pub(crate) const STOWED: Vec3 = Vec3::new(9.0, 1.5, 3.15);
pub(crate) const BOAT_BEAM: f32 = 2.7;
pub(crate) const BOAT_OFF: f32 = 0.45;

/// How far in from each end of the box a davit stands.
pub(crate) const DAVIT_IN: f32 = 0.7;

/// How near a deck's edge or height has to be to the box's to be its.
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
    for blocker in &layout.blockers {
        if !is_boat(layout, blocker) {
            continue;
        }
        let area = blocker.area;
        let side = sign(area.get_center().y);
        let edge = if side > 0.0 {
            area.end().y
        } else {
            area.position.y
        };
        let middle = area.get_center().x;
        let scale = scale(area, (blocker.top - blocker.bottom) as f32);

        // Along her, up, and the way in from her side: a part's -Y is its way in.
        let along = crate::axes::BOW;
        let up = Vec3::Y;
        let inward = crate::axes::point_of(0.0, 0.0, -side);
        let keel = crate::axes::point_of(
            middle,
            blocker.bottom,
            edge - side * (BOAT_OFF as f64 + BOAT_BEAM as f64 * scale.y as f64 * 0.5),
        );
        fittings.add(BOAT, stand_scaled(keel, along, inward, up, scale), false);
        for end in [-1.0, 1.0] {
            let foot = crate::axes::point_of(
                middle + end * (area.size.x * 0.5 - DAVIT_IN as f64),
                blocker.bottom,
                edge,
            );
            fittings.add(DAVIT, stand(foot, along, inward, up), false);
        }
    }
}

/// How the boat over an area, so high, is drawn against the model: along it, across it and up
/// it (a part's own X, Y and Z) each as its box is to STOWED, its beam all the box leaves past
/// BOAT_OFF; a lifeboat's box exactly the model.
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

/// Whether a blocker is a boat stowed at a station: a box at one of her Lifeboat fittings on
/// its side, whose outer side is the edge of a deck it stands on.
pub fn is_boat(layout: &ShipLayout, blocker: &ShipBlocker) -> bool {
    let Some(structure) = &layout.structure else {
        return false;
    };
    if blocker.shape != BlockerShape::Box {
        return false;
    }
    let area = blocker.area;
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
            return open(layout, middle, blocker.bottom);
        }
    }
    false
}

/// Whether the sky is over a point of a deck: no deck of hers over it. A boat is stowed on an
/// open deck, never in a room whose box lies against her side where a station is.
fn open(layout: &ShipLayout, point: Vec2, deck: f64) -> bool {
    !layout
        .platforms
        .iter()
        .any(|p| p.height > deck + SLIVER && p.contains(point.x, point.y))
}
