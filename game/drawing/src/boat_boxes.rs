//! Which of her boxes are boats at their stations.

use sim::rect2::Rect2;
use sim::ship_blocker::{BlockerShape, ShipBlocker};
use sim::ship_layout::ShipLayout;
use sim::sim_math::SimMath;
use sim::sinking::ship_fitting::FittingKind;

pub(crate) const BOAT_BEAM: f32 = 2.7;
pub(crate) const BOAT_OFF: f32 = 0.45;
pub const SLIVER: f64 = 1e-6;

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
    let side = SimMath::sign(area.get_center().y) as i32;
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
pub(crate) fn open(layout: &ShipLayout, area: Rect2, deck: f64) -> bool {
    !layout
        .platforms
        .iter()
        .any(|p| p.height > deck + SLIVER && p.area.intersects(area, false))
}
