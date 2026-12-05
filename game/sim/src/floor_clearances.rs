//! What Surfaces.Under reads to stand feet on a floor without looking at the rest of its cell
//! (SH18): per cell of a Surfaces' grid, its platforms, and for each the distance from its
//! height to the heights every other surface of the cell stands at — a ramp anywhere between
//! its ends — less a slack. Every other surface but a ramp stands at its top, so the nearest of
//! those is either side of a platform's own height among the cell's heights sorted: a ship on
//! her side (Faces) has hundreds over a cell, which all against all would take her bots most of
//! a second to set up.
//!
//! Ported from the C# `FloorClearances.cs`.

use crate::sim_math::SimMath;
use crate::spatial_index::SpatialIndex;
use std::cmp::Ordering;

/// What Surfaces.Under reads to stand feet on a floor without looking at the rest of its cell (SH18): per cell of a Surfaces' grid, its platforms, and for each the distance from its height to the heights every other surface of the cell stands at — a ramp anywhere between its ends — less a slack. Every other surface but a ramp stands at its top, so the nearest of those is either side of a platform's own height among the cell's heights sorted: a ship on her side (Faces) has hundreds over a cell, which all against all would take her bots most of a second to set up.
#[derive(Clone, Debug)]
pub struct FloorClearances {
    /// Per cell, its platforms in the order the cell lists them, and their clearances.
    pub floors: Vec<Vec<i32>>,
    pub clearances: Vec<Vec<f64>>,
}

impl FloorClearances {
    /// The clearances over a grid's cells of surfaces standing at their tops — platforms numbered below the first ramp, ramps from there to the first top, each reaching down to its bottom — less a slack.
    pub fn new(
        grid: &SpatialIndex,
        tops: &[f64],
        bottoms: &[f64],
        first_ramp: i32,
        first_top: i32,
        slack: f64,
    ) -> Self {
        let mut floors = Vec::new();
        let mut clearances = Vec::new();
        for cell in 0..grid.cell_count() {
            let near = grid.in_cell_list(cell);
            let mut levels = Vec::new();
            let mut ramps = Vec::new();
            for &surface in near {
                if surface >= first_ramp && surface < first_top {
                    ramps.push(surface);
                } else {
                    levels.push(tops[surface as usize]);
                }
            }

            levels.sort_by(cs_compare);
            let mut on = Vec::new();
            let mut clear = Vec::new();
            for &surface in near {
                if surface >= first_ramp {
                    continue;
                }

                let height = tops[surface as usize];
                let mut clearance = Self::from_the_others(&levels, height);
                for &ramp in &ramps {
                    clearance = SimMath::min(
                        clearance,
                        SimMath::max(
                            bottoms[ramp as usize] - height,
                            height - tops[ramp as usize],
                        ),
                    );
                }

                on.push(surface);
                clear.push(clearance - slack);
            }

            floors.push(on);
            clearances.push(clear);
        }

        FloorClearances { floors, clearances }
    }

    /// How far a height — one of the sorted levels, a surface's own — is from the nearest of the others: none when another stands level with it.
    fn from_the_others(levels: &[f64], height: f64) -> f64 {
        // Godot's bsearch: the first of the levels not under the height.
        let mut at = 0;
        let mut end = levels.len();
        while at < end {
            let middle = (at + end) / 2;
            if levels[middle] < height {
                at = middle + 1;
            } else {
                end = middle;
            }
        }

        if at + 1 < levels.len() && levels[at + 1] == height {
            return 0.0;
        }

        let mut nearest = f64::INFINITY;
        if at > 0 {
            nearest = height - levels[at - 1];
        }

        if at + 1 < levels.len() {
            nearest = SimMath::min(nearest, levels[at + 1] - height);
        }

        nearest
    }
}

/// C#'s `double.CompareTo`: by value, a NaN before every number.
pub(crate) fn cs_compare(a: &f64, b: &f64) -> Ordering {
    a.partial_cmp(b)
        .unwrap_or_else(|| a.is_nan().cmp(&b.is_nan()).reverse())
}
