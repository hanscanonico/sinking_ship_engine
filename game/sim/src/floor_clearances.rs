//! What Surfaces.Under reads to stand feet on a floor without looking at the rest of its cell
//! (SH18): per cell of a Surfaces' grid, its platforms, and for each the distance from its
//! height to the heights every other surface of the cell stands at — a ramp anywhere between
//! its ends — less a slack. Every other surface but a ramp stands at its top, so the nearest of
//! those is either side of a platform's own height among the cell's heights sorted: a ship on
//! her side (Faces) has hundreds over a cell, which all against all would take her bots most of
//! a second to set up.
//!
//! Ported from the C# `FloorClearances.cs`; bodies are `todo!()` until its work package
//! (docs/port-plan.md) fills them.

use crate::spatial_index::SpatialIndex;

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
        tops: Vec<f64>,
        bottoms: Vec<f64>,
        first_ramp: i32,
        first_top: i32,
        slack: f64,
    ) -> Self {
        todo!()
    }
}
