//! The shapes the cell overlay draws (Unity's `CellShapes`, for `CellOverlay`), worked out in
//! the world before they are seen: a box's corners, faces and edges, a face cut to what lies
//! under a water level, the level's own sheet across a box, a polygon cut at the camera's near
//! plane, an edge cut into dashes; and where each cell's name stands (the Godot game's
//! CellOverlay._name_spots). Pure, so the tests hold them.
//!
//! In the drawing's axes (x her bow, z starboard): `sheet` orders its points round its middle
//! by the angle from starboard toward her bow, as Unity's did in its own axes, so the same
//! points come in the same order.

use glam::{Vec2, Vec3};
use sim::sinking::flood_cell::FloodCell;
use sim::vec3::Vec3 as SimVec3;
use std::collections::HashMap;

/// Cells narrower than this along her, side by side on one deck, stand their names above and
/// below their middles in turn, by this share of their height; two faces nearer than Touch meet.
pub const NARROW: f64 = 4.0;
pub const STAGGER: f64 = 0.25;
pub const TOUCH: f64 = 0.01;

/// The corners of a box, by the bits of their index: 1 high along the first axis, 2 the
/// second, 4 the third.
pub fn corners(low: Vec3, high: Vec3) -> [Vec3; 8] {
    std::array::from_fn(|index| {
        Vec3::new(
            if index & 1 != 0 { high.x } else { low.x },
            if index & 2 != 0 { high.y } else { low.y },
            if index & 4 != 0 { high.z } else { low.z },
        )
    })
}

/// The six faces of a box, each its four corners round, by Corners' indices.
pub const FACES: [[usize; 4]; 6] = [
    [0, 2, 6, 4],
    [1, 3, 7, 5],
    [0, 1, 5, 4],
    [2, 3, 7, 6],
    [0, 1, 3, 2],
    [4, 5, 7, 6],
];

/// The twelve edges of a box, end to end, by Corners' indices.
pub const EDGES: [[usize; 2]; 12] = [
    [0, 1],
    [2, 3],
    [4, 5],
    [6, 7],
    [0, 2],
    [1, 3],
    [4, 6],
    [5, 7],
    [0, 4],
    [1, 5],
    [2, 6],
    [3, 7],
];

/// A face's corners as points.
pub fn face(corners: &[Vec3; 8], face: usize) -> Vec<Vec3> {
    FACES[face].iter().map(|&c| corners[c]).collect()
}

/// A convex polygon cut to the side of a plane its points' distances say are kept — a
/// distance of nought or more kept —, in order; empty where none of it is.
pub fn clip(polygon: &[Vec3], distance: impl Fn(Vec3) -> f32) -> Vec<Vec3> {
    let mut kept = Vec::with_capacity(polygon.len() + 2);
    for index in 0..polygon.len() {
        let from = polygon[index];
        let to = polygon[(index + 1) % polygon.len()];
        let a = distance(from);
        let b = distance(to);
        if a >= 0.0 {
            kept.push(from);
        }
        if (a >= 0.0) != (b >= 0.0) {
            kept.push(from.lerp(to, a / (a - b)));
        }
    }
    kept
}

/// A polygon cut to what lies at or under a world height.
pub fn under(polygon: &[Vec3], level: f32) -> Vec<Vec3> {
    clip(polygon, |point| level - point.y)
}

/// A polygon cut to what lies at or over a world height.
pub fn over(polygon: &[Vec3], level: f32) -> Vec<Vec3> {
    clip(polygon, |point| point.y - level)
}

/// The sheet a world height makes across a box however it leans: where the level crosses
/// its edges, round its middle; empty where it misses the box.
pub fn sheet(corners: &[Vec3; 8], level: f32) -> Vec<Vec3> {
    let mut points = Vec::new();
    for edge in EDGES {
        let from = corners[edge[0]];
        let to = corners[edge[1]];
        let a = from.y - level;
        let b = to.y - level;
        if (a < 0.0) != (b < 0.0) {
            points.push(from.lerp(to, a / (a - b)));
        }
    }
    if points.len() < 3 {
        return Vec::new();
    }
    let middle = points.iter().copied().sum::<Vec3>() / points.len() as f32;
    // Unity's atan2(z, x) in its axes: the sim's x is its z, the sim's z its x.
    let angle = |p: &Vec3| (p.x - middle.x).atan2(p.z - middle.z);
    points.sort_by(|p, q| angle(p).total_cmp(&angle(q)));
    points
}

/// The lowest and highest world height of a box's corners.
pub fn reach(corners: &[Vec3; 8]) -> Vec2 {
    let mut low = f32::INFINITY;
    let mut high = f32::NEG_INFINITY;
    for corner in corners {
        low = low.min(corner.y);
        high = high.max(corner.y);
    }
    Vec2::new(low, high)
}

/// An edge cut into dashes so long, so far apart, a dash at each end: each dash's two ends as
/// shares of the way along.
pub fn dashes(length: f32, dash: f32, gap: f32) -> Vec<Vec2> {
    // C#'s Mathf.RoundToInt rounds a half to even.
    let count = (((length + gap) / (dash + gap)).round_ties_even() as i32).max(1);
    let each = (length - gap * (count - 1) as f32) / count as f32;
    (0..count)
        .map(|index| {
            let start = (each + gap) * index as f32;
            Vec2::new(start / length, (start + each) / length)
        })
        .collect()
}

/// Per cell, where its name stands in her ship space: its middle, but that the names of
/// cells over one stretch of her — a compartment's room, its bilge, its side voids — are
/// spread along it, port to starboard and top to bottom, so none stands over another;
/// and narrow cells side by side on one deck — the deckhouse's rooms — take turns
/// standing theirs low and high, aft to fore.
pub fn name_spots(cells: &[FloodCell]) -> Vec<SimVec3> {
    let mut stretches: HashMap<(u64, u64), Vec<usize>> = HashMap::new();
    for (index, cell) in cells.iter().enumerate() {
        stretches
            .entry((cell.low.x.to_bits(), cell.high.x.to_bits()))
            .or_default()
            .push(index);
    }

    let mut spots = Vec::with_capacity(cells.len());
    for (index, cell) in cells.iter().enumerate() {
        let mut along = stretches[&(cell.low.x.to_bits(), cell.high.x.to_bits())].clone();
        along.sort_by(|&a, &b| {
            if cells[a].low.z != cells[b].low.z {
                cells[a].low.z.total_cmp(&cells[b].low.z)
            } else {
                cells[b].high.y.total_cmp(&cells[a].high.y)
            }
        });
        let spot = (cell.low + cell.high) * 0.5;
        let place = along.iter().position(|&a| a == index).unwrap();
        let share = (place + 1) as f64 / (along.len() + 1) as f64;
        spots.push(spot.with_x(cell.low.x + (cell.high.x - cell.low.x) * share));
    }

    let mut order: Vec<usize> = (0..cells.len()).collect();
    order.sort_by(|&a, &b| {
        if cells[a].low.x != cells[b].low.x {
            cells[a].low.x.total_cmp(&cells[b].low.x)
        } else {
            a.cmp(&b)
        }
    });
    let mut raised: HashMap<usize, bool> = HashMap::new();
    for index in order {
        let cell = &cells[index];
        let aft = narrow_beside(cells, cell, true);
        if aft.is_none() && narrow_beside(cells, cell, false).is_none() {
            continue;
        }
        let up = aft.is_some_and(|aft| !raised.get(&aft).copied().unwrap_or(false));
        raised.insert(index, up);
        let height = 0.5 + if up { STAGGER } else { -STAGGER };
        spots[index] = spots[index].with_y(cell.low.y + (cell.high.y - cell.low.y) * height);
    }
    spots
}

/// The cell narrower than Narrow beside one on its deck — aft of it, or fore —, when it is
/// narrow too; None for none.
fn narrow_beside(cells: &[FloodCell], cell: &FloodCell, aft: bool) -> Option<usize> {
    if cell.high.x - cell.low.x >= NARROW {
        return None;
    }
    cells.iter().position(|other| {
        let meets = if aft {
            (other.high.x - cell.low.x).abs() < TOUCH
        } else {
            (other.low.x - cell.high.x).abs() < TOUCH
        };
        meets
            && other.high.x - other.low.x < NARROW
            && (other.low.y - cell.low.y).abs() < TOUCH
            && (other.high.y - cell.high.y).abs() < TOUCH
    })
}
