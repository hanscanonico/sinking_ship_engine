//! The cell overlay's shapes, worked out pure so the tests hold them. Axes: x her bow, z starboard.

use glam::{Vec2, Vec3};
use sim::sinking::flood_cell::FloodCell;
use sim::vec3::Vec3 as SimVec3;
use std::collections::HashMap;

/// Narrow cells side by side on a deck stagger their names by STAGGER of their height.
pub const NARROW: f64 = 4.0;
pub const STAGGER: f64 = 0.25;
pub const TOUCH: f64 = 0.01;

/// By the bits of the index: 1 high along x, 2 along y, 4 along z.
pub fn corners(low: Vec3, high: Vec3) -> [Vec3; 8] {
    std::array::from_fn(|index| {
        Vec3::new(
            if index & 1 != 0 { high.x } else { low.x },
            if index & 2 != 0 { high.y } else { low.y },
            if index & 4 != 0 { high.z } else { low.z },
        )
    })
}

pub const FACES: [[usize; 4]; 6] = [
    [0, 2, 6, 4],
    [1, 3, 7, 5],
    [0, 1, 5, 4],
    [2, 3, 7, 6],
    [0, 1, 3, 2],
    [4, 5, 7, 6],
];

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

pub fn face(corners: &[Vec3; 8], face: usize) -> Vec<Vec3> {
    FACES[face].iter().map(|&c| corners[c]).collect()
}

/// A convex polygon cut to where `distance` is nought or more.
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

pub fn under(polygon: &[Vec3], level: f32) -> Vec<Vec3> {
    clip(polygon, |point| level - point.y)
}

pub fn over(polygon: &[Vec3], level: f32) -> Vec<Vec3> {
    clip(polygon, |point| point.y - level)
}

/// Where a world height crosses a box's edges however it leans, round its middle.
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

pub fn reach(corners: &[Vec3; 8]) -> Vec2 {
    let mut low = f32::INFINITY;
    let mut high = f32::NEG_INFINITY;
    for corner in corners {
        low = low.min(corner.y);
        high = high.max(corner.y);
    }
    Vec2::new(low, high)
}

/// A dash at each end; each dash's ends as shares of the way along.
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

/// Names over one stretch spread so none stands over another; narrow neighbours take turns.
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

/// None unless the cell itself is narrow too.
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
