//! The C# `FloorClearancesTests`, ported from the Godot tests/unit/core/test_floor_clearances.gd,
//! test for test. FloorClearances finds each platform's clearance from the rest of its cell —
//! the nearest height of the other surfaces there, a ramp anywhere between its ends — as trying
//! every other surface of the cell finds it, to the last bit: on cells crowded with platforms
//! and blockers at shared heights, ramps between them, as a ship on her side has.

use sim::sim_rng::SimRng;
use sim::{FloorClearances, Rect2, SimMath, SpatialIndex, Vec2};

const SLACK: f64 = 0.000001;

/// A grid of cells so many metres square, in one band, never scanning (C#'s defaults).
fn grid(bounds: Rect2, side: f64) -> SpatialIndex {
    SpatialIndex::new(bounds, side, Vec2::ZERO, f64::INFINITY, f64::INFINITY)
}

/// The clearances found the long way: every platform against every other surface of its cell.
fn all_against_all(
    grid: &SpatialIndex,
    tops: &[f64],
    bottoms: &[f64],
    first_ramp: i32,
    first_top: i32,
) -> Vec<Vec<f64>> {
    let mut found = Vec::new();
    for cell in 0..grid.cell_count() {
        let near = grid.in_cell(cell);
        let mut clearances = Vec::new();
        for &surface in &near {
            if surface >= first_ramp {
                continue;
            }

            let height = tops[surface as usize];
            let mut clearance = f64::INFINITY;
            for &other in &near {
                if other == surface {
                    continue;
                }

                let ramp = other >= first_ramp && other < first_top;
                let low = if ramp {
                    bottoms[other as usize]
                } else {
                    tops[other as usize]
                };
                clearance = SimMath::min(
                    clearance,
                    SimMath::max(low - height, height - tops[other as usize]),
                );
            }

            clearances.push(clearance - SLACK);
        }

        found.push(clearances);
    }

    found
}

#[test]
fn each_platform_clears_the_rest_as_trying_them_all() {
    let mut rng = SimRng::new(0);
    rng.set_seed(2026);
    let platforms = 300;
    let ramps = 40;
    let blockers = 260;
    let mut tops = Vec::new();
    let mut bottoms = Vec::new();
    let mut areas = Vec::new();
    for _ in 0..platforms + ramps + blockers {
        // Heights on a coarse grid of a few values, so many surfaces share one, and a few off
        // it.
        let coarse = rng.randi_range(0, 12) as f64 * 0.5;
        let top = coarse + if rng.randf() < 0.8 { 0.0 } else { rng.randf() };
        let bottom = top - rng.randf_range(0.2, 3.0);
        tops.push(top);
        bottoms.push(bottom);
        let at_x = rng.randf_range(0.0, 30.0);
        let at_y = rng.randf_range(0.0, 12.0);
        let size_x = rng.randf_range(0.5, 9.0);
        let size_y = rng.randf_range(0.5, 4.0);
        areas.push(Rect2::new(Vec2::new(at_x, at_y), Vec2::new(size_x, size_y)));
    }

    let mut grid = grid(Rect2::from_xywh(0.0, 0.0, 40.0, 16.0), 2.0);
    for (surface, area) in areas.iter().enumerate() {
        grid.insert(surface as i32, *area, bottoms[surface], tops[surface]);
    }

    let first_ramp = platforms;
    let first_top = platforms + ramps;
    let index = FloorClearances::new(&grid, &tops, &bottoms, first_ramp, first_top, SLACK);
    let expected = all_against_all(&grid, &tops, &bottoms, first_ramp, first_top);
    let mut crowded = 0;
    for cell in 0..grid.cell_count() {
        let at = cell as usize;
        assert_eq!(
            index.clearances[at], expected[at],
            "cell {cell}'s clearances"
        );
        let on: Vec<i32> = grid
            .in_cell(cell)
            .into_iter()
            .filter(|&surface| surface < first_ramp)
            .collect();
        assert_eq!(
            index.floors[at], on,
            "cell {cell}'s platforms, in its order"
        );
        if grid.in_cell(cell).len() > 50 {
            crowded += 1;
        }
    }

    assert!(crowded > 10, "a good many crowded cells");
}

#[test]
fn a_platform_alone_has_its_cell_clear() {
    let mut grid = grid(Rect2::from_xywh(0.0, 0.0, 4.0, 4.0), 2.0);
    grid.insert(0, Rect2::from_xywh(0.5, 0.5, 1.0, 1.0), 0.0, 1.0);
    let index = FloorClearances::new(&grid, &[1.0], &[0.0], 1, 1, SLACK);
    assert_eq!(
        index.clearances[0],
        vec![f64::INFINITY],
        "nothing else over its cell"
    );
}
