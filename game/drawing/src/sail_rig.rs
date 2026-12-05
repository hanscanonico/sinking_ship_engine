//! Whether she goes under sail (Unity's `SailRig.UnderSail`), and the few helpers of
//! `SailRig`, `MastFittings` and `VentFittings` it reads. The rest of `SailRig` (her yards,
//! sails and rigging) is package C2's, which grows this file.

use crate::hull_shape::HullShape;
use sim::ship_blocker::{BlockerShape, ShipBlocker};
use sim::ship_layout::ShipLayout;
use sim::sinking::ship_fitting::FittingKind;
use sim::vec2::Vec2;

/// A mast at least this many times her breadth carries sail.
pub const SAIL_TALL: f64 = 2.0;

/// A cylinder this round or more is a funnel, where her structure has no funnel fittings
/// (Unity's `ShipDrawing.FunnelRadius`).
pub const FUNNEL_RADIUS: f64 = 0.5;

/// A cylinder no taller than this is a vent (Unity's `VentFittings.MastFrom`).
pub const MAST_FROM: f64 = 5.0;

/// A cylinder taller than this is a mast (Unity's `MastFittings.VentTallest`).
pub const VENT_TALLEST: f64 = 5.0;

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

/// Whether she goes under sail: no funnel in her structure's fittings nor among her
/// spars, and a mast SailTall times her breadth — a steamer's masts carry signals and
/// derricks, and are not so tall. Her data says nothing of a sail plan, so it is read
/// from her form; the same answer for a piece of her that keeps a mast.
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
            && !is_vent(blocker)
            && is_funnel(layout, blocker)
        {
            return false;
        }
    }
    let breadth = 2.0 * half_breadth(layout, None, f64::NAN, f64::NAN);
    masts(layout)
        .iter()
        .any(|mast| mast.top - mast.bottom >= SAIL_TALL * breadth)
}

/// Her half-breadth at x: her drawn shell's at a height (just under her sheer if NaN) where
/// it is given and stands there; else the widest her sections about x and her platforms over
/// it reach; all of her for an x of NaN.
pub fn half_breadth(layout: &ShipLayout, shell: Option<&HullShape>, x: f64, height: f64) -> f64 {
    if let Some(shell) = shell {
        if !x.is_nan() {
            let y = if height.is_nan() {
                shell.sheer(x) - 0.05
            } else {
                height
            };
            let at = shell.breadth(x, y, 1);
            if !at.is_nan() {
                return at.abs();
            }
        }
    }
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

/// Whether a blocker is a vent: a cylinder narrower than a funnel, no taller than MastFrom
/// and no named piece of her gear (Unity's `VentFittings.IsVent`).
pub fn is_vent(blocker: &ShipBlocker) -> bool {
    blocker.shape == BlockerShape::Cylinder
        && blocker.radius < FUNNEL_RADIUS
        && blocker.top - blocker.bottom <= MAST_FROM
        && blocker.name.is_empty()
}

/// Whether a blocker is a mast: a tall cylinder that is no funnel (IsFunnel) and no piece of
/// her gear (Unity's `MastFittings.IsMast`).
pub fn is_mast(layout: &ShipLayout, blocker: &ShipBlocker) -> bool {
    blocker.shape == BlockerShape::Cylinder
        && !is_funnel(layout, blocker)
        && blocker.top - blocker.bottom > VENT_TALLEST
        && blocker.name.is_empty()
}

/// Whether a cylinder of hers is a funnel, as the Godot game's ShipArt.is_funnel: one a
/// Funnel fitting of her structure stands on, where her structure has any — the liner's
/// mainmast is as stout as a small ship's funnel —, else one FunnelRadius round or more
/// (Unity's `MastFittings.IsFunnel`).
pub fn is_funnel(layout: &ShipLayout, blocker: &ShipBlocker) -> bool {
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
