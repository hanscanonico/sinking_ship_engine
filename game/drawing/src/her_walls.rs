//! Which of her boxes are walls.

use sim::ship_blocker::{BlockerShape, ShipBlocker};

/// ShipSpace.WALL_MAX; FULL_WALL tall is a full wall whatever its deckhead.
pub const WALL_MAX: f64 = 0.3;

pub fn is_wall(blocker: &ShipBlocker) -> bool {
    blocker.shape == BlockerShape::Box && blocker.area.size.x.min(blocker.area.size.y) <= WALL_MAX
}
