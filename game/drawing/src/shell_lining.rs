//! How far inside an opening in her side the room behind it begins (Unity's `ShellLining`):
//! the face toward the room of the innermost wall of her data that stands behind the whole of
//! the opening, across her within Most of it — the steamer's engine room is lined 1.1 m in
//! from her plating, with a bunker's space between. A porthole's jet hangs off that face
//! (PourPlan), so it is seen from the room and not poured into the space behind its lining.
//! Engine-free: her layout's boxes, ship space.

use sim::ship_blocker::BlockerShape;
use sim::ship_layout::ShipLayout;
use sim::sinking::ship_opening::ShipOpening;

/// The furthest in from an opening's plane a wall may stand and still line her side there.
pub const MOST: f64 = 1.6;

/// The thickest a wall may be.
pub(crate) const THICKEST: f64 = 0.3;

/// How far in from the plane of an opening in a wall across her (facing along z), toward
/// a point of hers inside, the innermost lining's face toward that point stands: 0 where
/// no wall lines her there.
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
        // Its two faces, in from the plane toward the inside: the one further in is toward
        // the room.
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
