//! A porthole's jet hangs off the innermost lining behind it (PourPlan), seen from the room.

use sim::ship_blocker::BlockerShape;
use sim::ship_layout::ShipLayout;
use sim::sinking::ship_opening::ShipOpening;

/// The furthest in from an opening's plane a wall may stand and still line her side there.
pub const MOST: f64 = 1.6;

pub(crate) const THICKEST: f64 = 0.3;

/// Depth of the innermost lining face behind a z-facing opening, toward `inward`; 0 if none.
pub fn depth(layout: &ShipLayout, opening: &ShipOpening, inward: f64) -> f64 {
    if opening.facing() != 2 || inward == 0.0 {
        return 0.0;
    }

    let centre = opening.centre;
    let half = opening.size.x * 0.5;
    let bottom = centre.y - opening.size.y * 0.5;
    let top = centre.y + opening.size.y * 0.5;
    let plane = centre.z;
    let sign = if inward > 0.0 { 1.0 } else { -1.0 };
    let mut deepest: f64 = 0.0;
    for blocker in &layout.blockers {
        if blocker.shape != BlockerShape::Box || blocker.bottom > bottom || blocker.top < top {
            continue;
        }
        let area = blocker.area;
        if area.size.y > THICKEST
            || area.position.x > centre.x - half
            || area.end().x < centre.x + half
        {
            continue;
        }
        let near = (area.position.y - plane) * sign;
        let far = (area.end().y - plane) * sign;
        let face = near.max(far);
        if near.min(far) < -0.05 || face > MOST {
            continue;
        }
        deepest = deepest.max(face);
    }
    deepest
}
