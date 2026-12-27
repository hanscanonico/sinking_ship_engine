//! Which of her posts are masts, funnels and vents, and whether she sails.

use sim::ship_blocker::{BlockerShape, ShipBlocker};
use sim::ship_layout::ShipLayout;
use sim::sinking::ship_fitting::FittingKind;
use sim::vec2::Vec2;

/// A mast at least this many times her breadth carries sail.
pub(crate) const SAIL_TALL: f64 = 2.0;

/// A funnel, where she has no funnel fittings (Unity's `ShipDrawing.FunnelRadius`).
pub(crate) const FUNNEL_RADIUS: f64 = 0.5;

/// A cylinder no taller than this is a vent (Unity's `VentFittings.MastFrom`).
pub(crate) const MAST_FROM: f64 = 5.0;

/// A cylinder taller than this is a mast (Unity's `MastFittings.VentTallest`).
pub(crate) const VENT_TALLEST: f64 = 5.0;

/// Her masts, aft to fore (Unity's `SailRig.Masts`).
pub fn masts(layout: &ShipLayout) -> Vec<&ShipBlocker> {
    let mut masts: Vec<&ShipBlocker> = layout
        .blockers
        .iter()
        .filter(|b| is_mast(layout, b))
        .collect();
    masts.sort_by(|a, b| a.centre.x.total_cmp(&b.centre.x));
    masts
}

/// Her data has no sail plan: no funnel and a mast SAIL_TALL times her breadth means sail.
pub fn under_sail(layout: &ShipLayout) -> bool {
    let Some(structure) = &layout.structure else {
        return false;
    };
    if structure
        .fittings
        .iter()
        .any(|f| f.kind == FittingKind::Funnel)
    {
        return false;
    }
    for blocker in &layout.blockers {
        if blocker.shape == BlockerShape::Cylinder
            && blocker.name.is_empty()
            && !is_vent(layout, blocker)
            && is_funnel(layout, blocker)
        {
            return false;
        }
    }
    let breadth = 2.0 * widest_at(layout, f64::NAN);
    masts(layout)
        .iter()
        .any(|mast| mast.top - mast.bottom >= SAIL_TALL * breadth)
}

/// Unity's `VentFittings.IsVent`, but never her funnel: a tug's is as slim and low as a vent.
pub(crate) fn is_vent(layout: &ShipLayout, blocker: &ShipBlocker) -> bool {
    !is_funnel(layout, blocker)
        && blocker.shape == BlockerShape::Cylinder
        && blocker.radius < FUNNEL_RADIUS
        && blocker.top - blocker.bottom <= MAST_FROM
        && blocker.name.is_empty()
}

/// Unity's `MastFittings.IsMast`.
pub fn is_mast(layout: &ShipLayout, blocker: &ShipBlocker) -> bool {
    blocker.shape == BlockerShape::Cylinder
        && !is_funnel(layout, blocker)
        && blocker.top - blocker.bottom > VENT_TALLEST
        && blocker.name.is_empty()
}

/// By her Funnel fittings where she has any: the liner's mainmast is as stout as a small funnel.
pub(crate) fn is_funnel(layout: &ShipLayout, blocker: &ShipBlocker) -> bool {
    let mut fitted = false;
    if let Some(structure) = &layout.structure {
        for fitting in &structure.fittings {
            if fitting.kind != FittingKind::Funnel {
                continue;
            }
            fitted = true;
            let centre: Vec2 = blocker.centre;
            if (fitting.base.x - centre.x).abs() <= blocker.radius
                && (fitting.base.z - centre.y).abs() <= blocker.radius
            {
                return true;
            }
        }
    }
    !fitted && blocker.radius >= FUNNEL_RADIUS
}

pub const MADE_FOR: f64 = 0.2;

/// A share of the mast's height, down from its head.
pub(crate) const CROSSTREE_DOWN: f64 = 0.22;

/// Half of her, by her sections and her decks there; x NaN: all of her.
pub(crate) fn widest_at(layout: &ShipLayout, x: f64) -> f64 {
    let mut widest: f64 = 0.0;
    if let Some(structure) = &layout.structure {
        for section in &structure.sections {
            if !x.is_nan() && (section.x - x).abs() > section.length * 0.5 {
                continue;
            }
            for point in &section.outline {
                widest = widest.max(point.x.abs());
            }
        }
    }
    for platform in &layout.platforms {
        let area = platform.area;
        if x.is_nan() || (area.position.x <= x && area.end().x >= x) {
            widest = widest.max(area.position.y.abs()).max(area.end().y.abs());
        }
    }
    widest
}
