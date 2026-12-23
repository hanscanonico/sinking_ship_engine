//! A wall's sides that another wall holds or is flush with: drawn, the two fight for one plane.

use crate::neighbourhood::Neighbourhood;
use crate::ship_drawing;
use sim::ship_blocker::{BlockerShape, ShipBlocker};
use sim::ship_layout::ShipLayout;

/// Which of a box's upright sides are drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Sides {
    pub aft: bool,
    pub fore: bool,
    pub port: bool,
    pub starboard: bool,
}

impl Sides {
    pub const ALL: Sides = Sides {
        aft: true,
        fore: true,
        port: true,
        starboard: true,
    };

    fn hide(&mut self, side: Side) {
        let hidden = match (side.across, side.upper) {
            (0, false) => &mut self.aft,
            (0, true) => &mut self.fore,
            (_, false) => &mut self.port,
            (_, true) => &mut self.starboard,
        };
        *hidden = false;
    }
}

/// Planes this near are one, in metres.
const FLUSH: f64 = 0.002;

/// The side across this axis (0 her length, 1 her breadth), at its lower or its upper end.
#[derive(Clone, Copy)]
struct Side {
    across: usize,
    upper: bool,
}

const SIDES: [Side; 4] = [
    Side {
        across: 0,
        upper: false,
    },
    Side {
        across: 0,
        upper: true,
    },
    Side {
        across: 1,
        upper: false,
    },
    Side {
        across: 1,
        upper: true,
    },
];

/// The sides of her wall `index` left to draw, `plain` saying which others are drawn as boxes.
pub fn shown(
    layout: &ShipLayout,
    near: &Neighbourhood,
    index: usize,
    plain: &dyn Fn(usize) -> bool,
) -> Sides {
    let wall = &layout.blockers[index];
    let mut sides = Sides::ALL;
    if wall.shape != BlockerShape::Box {
        return sides;
    }
    for other in near.blockers_by(wall.area.grow(FLUSH)) {
        if other == index || layout.blockers[other].shape != BlockerShape::Box {
            continue;
        }
        let first = other < index;
        for side in SIDES {
            if hides(&layout.blockers[other], wall, side, first)
                && plain(other)
                && ship_drawing::top_of(layout, &layout.blockers[other])
                    >= ship_drawing::top_of(layout, wall) - FLUSH as f32
            {
                sides.hide(side);
            }
        }
    }
    sides
}

/// `first`: of two alike, the one that keeps its side.
fn hides(other: &ShipBlocker, wall: &ShipBlocker, side: Side, first: bool) -> bool {
    let (its, own) = (spans(other), spans(wall));
    let along = 1 - side.across;
    if other.bottom > wall.bottom + FLUSH
        || other.top < wall.top - FLUSH
        || its[along][0] > own[along][0] + FLUSH
        || its[along][1] < own[along][1] - FLUSH
    {
        return false;
    }
    let (its_across, own_across) = (its[side.across], own[side.across]);
    // Outward of the side: how far the other reaches past it, and how far behind it starts.
    let (past, behind) = match side.upper {
        true => (its_across[1] - own_across[1], own_across[1] - its_across[0]),
        false => (own_across[0] - its_across[0], its_across[1] - own_across[0]),
    };
    if past < -FLUSH || behind < -FLUSH {
        return false;
    }
    let wide = |spans: [[f64; 2]; 2]| spans[along][1] - spans[along][0];
    past > FLUSH
        || first
        || wide(its) > wide(own) + 2.0 * FLUSH
        || other.top - other.bottom > wall.top - wall.bottom + 2.0 * FLUSH
}

fn spans(wall: &ShipBlocker) -> [[f64; 2]; 2] {
    let (from, to) = (wall.area.position, wall.area.end());
    [[from.x, to.x], [from.y, to.y]]
}

#[cfg(test)]
mod tests {
    use super::*;
    use sim::rect2::Rect2;
    use std::sync::Arc;

    fn wall(x: f64, z: f64, long: f64, wide: f64) -> ShipBlocker {
        ShipBlocker {
            area: Rect2::from_xywh(x, z, long, wide),
            top: 2.75,
            ..ShipBlocker::default()
        }
    }

    fn drawn(walls: Vec<ShipBlocker>) -> Vec<Sides> {
        let layout = Arc::new(ShipLayout {
            blockers: walls,
            platforms: vec![sim::ship_platform::ShipPlatform {
                area: Rect2::from_xywh(-10.0, -10.0, 20.0, 20.0),
                ..Default::default()
            }],
            ..ShipLayout::default()
        });
        let near = Neighbourhood::new(Arc::clone(&layout));
        (0..layout.blockers.len())
            .map(|index| shown(&layout, &near, index, &|_| true))
            .collect()
    }

    #[test]
    fn a_partition_flush_with_the_wall_it_meets_leaves_it_the_plane() {
        let met = drawn(vec![wall(0.0, 0.0, 5.0, 0.06), wall(2.0, 0.0, 0.06, 3.0)]);
        assert_eq!(met[0], Sides::ALL);
        assert!(!met[1].port && met[1].starboard && met[1].aft && met[1].fore);
    }

    #[test]
    fn a_partition_proud_of_the_wall_keeps_its_end() {
        let met = drawn(vec![wall(0.0, 0.0, 5.0, 0.06), wall(2.0, -0.01, 0.06, 3.0)]);
        assert_eq!(met, vec![Sides::ALL; 2]);
    }

    #[test]
    fn two_walls_in_line_draw_neither_end_between_them() {
        let met = drawn(vec![wall(0.0, 0.0, 3.0, 0.06), wall(3.0, 0.0, 3.0, 0.06)]);
        assert!(met[0].aft && !met[0].fore && !met[1].aft && met[1].fore);
    }

    #[test]
    fn of_two_alike_in_one_place_one_is_drawn() {
        let met = drawn(vec![wall(0.0, 0.0, 3.0, 0.06), wall(0.0, 0.0, 3.0, 0.06)]);
        assert_eq!(met[0], Sides::ALL);
        assert!(!met[1].aft && !met[1].fore && !met[1].port && !met[1].starboard);
    }

    #[test]
    fn a_doors_head_leaves_the_jambs_whole() {
        let mut head = wall(3.0, 0.0, 1.0, 0.06);
        head.bottom = 2.1;
        let met = drawn(vec![wall(0.0, 0.0, 3.0, 0.06), head]);
        assert!(met[0].fore && !met[1].aft);
    }
}
