//! What stands on a box of hers or lies over it, and so how high it is drawn.

use crate::her_measures::{BLOCKER_SHORT, DECK_OVER, GEAR_HEIGHT};
use crate::her_walls;
use sim::ship_blocker::{BlockerShape, ShipBlocker};
use sim::ship_layout::ShipLayout;
use sim::sinking::ship_opening::OpeningKind;
use sim::sinking::ship_structure::ShipStructure;
use sim::vec2::Vec2;

pub const SLIVER: f64 = 0.01;

/// How near the deck a box stands on a hatch opening lies, to be its hatch.
pub(crate) const HATCH_AT: f64 = 0.1;

/// Its top or underside level with the box's, as the Titanic's raised roofs on their casings.
pub fn deck_on(layout: &ShipLayout, blocker: &ShipBlocker) -> bool {
    layout.platforms.iter().any(|platform| {
        let rests = (platform.height - blocker.top).abs() < 1e-4
            || (platform.height - layout.deck_thickness - blocker.top).abs() < 1e-4;
        rests && platform.area.grow(-SLIVER).intersects(blocker.area, false)
    })
}

pub(crate) fn over_a_hatch(structure: &ShipStructure, blocker: &ShipBlocker) -> bool {
    let area = blocker.area.grow(SLIVER);
    structure.openings.iter().any(|opening| {
        opening.kind == OpeningKind::Hatch
            && (opening.centre.y - blocker.bottom).abs() <= HATCH_AT
            && area.has_point(Vec2::new(opening.centre.x, opening.centre.z))
    })
}

pub const BRIDGE_ROOF: &str = "bridge roof";

/// Whether her bridge's roof lies over a wall up to its planks, which the wall's top would show in.
pub fn roofs_over(layout: &ShipLayout, wall: &ShipBlocker) -> bool {
    layout.blockers.iter().any(|roof| {
        roof.name == BRIDGE_ROOF
            && !std::ptr::eq(roof, wall)
            && (roof.top - wall.top).abs() < 0.01
            && roof.area.grow(0.01).encloses(wall.area)
    })
}

/// A deck on its top would fight it for the plane; a roof with no deck on it keeps its top.
pub fn decked(layout: &ShipLayout, blocker: &ShipBlocker) -> bool {
    let area = blocker.area;
    layout.platforms.iter().any(|platform| {
        (platform.height - blocker.top).abs() < 0.01 && platform.area.intersects(area, false)
    })
}

/// Within a larger roof's rim at its own top (a doorway's head): the two rims would fight.
pub fn roofed(layout: &ShipLayout, blocker: &ShipBlocker) -> bool {
    if blocker.shape != BlockerShape::Box {
        return false;
    }

    let area = blocker.area;
    layout.blockers.iter().any(|roof| {
        (roof.top - blocker.top).abs() < 0.01
            && !std::ptr::eq(roof, blocker)
            && roof.shape == BlockerShape::Box
            && roof.top - roof.bottom <= her_walls::WALL_MAX
            && roof.area.get_area() > area.get_area()
            && roof.area.grow(0.01).encloses(area)
            && rim(layout, roof)
    })
}

/// How far a roof's rim stands proud of its walls, in metres, so the two never share a plane.
pub(crate) const RIM_PROUD: f32 = 0.005;

pub(crate) fn bears(rim: &ShipBlocker, wall: &ShipBlocker) -> bool {
    !std::ptr::eq(wall, rim)
        && wall.shape == BlockerShape::Box
        && wall.bottom < rim.bottom - 0.01
        && wall.top > rim.bottom + 0.01
        && wall.area.intersects(rim.area, false)
}

/// A slab on no deck but on walls rising to it, flush with its sides: drawn RIM_PROUD proud.
pub fn rim(layout: &ShipLayout, blocker: &ShipBlocker) -> bool {
    if blocker.shape != BlockerShape::Box || blocker.top - blocker.bottom > her_walls::WALL_MAX {
        return false;
    }

    let area = blocker.area;
    if layout.platforms.iter().any(|platform| {
        (platform.height - blocker.bottom).abs() < 0.01 && platform.area.intersects(area, false)
    }) {
        return false;
    }

    layout.blockers.iter().any(|wall| bears(blocker, wall))
}

/// Low and on a deck; one that hangs or bears a deck is a wall, white and lined.
pub fn gear(layout: &ShipLayout, blocker: &ShipBlocker, bottom: f32, top: f32) -> bool {
    if top - bottom >= GEAR_HEIGHT || bottom <= -0.01 {
        return false;
    }

    for platform in &layout.platforms {
        if (platform.height - bottom as f64).abs() < DECK_OVER
            && platform.area.intersects(blocker.area, false)
        {
            return !deck_on(layout, blocker);
        }
    }

    false
}

/// Where it is drawn up to: short of a deck or a roof on it.
pub(crate) fn top_of(layout: &ShipLayout, blocker: &ShipBlocker) -> f32 {
    let under = decked(layout, blocker) || roofed(layout, blocker) || roofs_over(layout, blocker);
    let short = if under { BLOCKER_SHORT } else { 0.0 };
    blocker.top as f32 - short
}
