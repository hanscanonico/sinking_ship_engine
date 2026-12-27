//! A room's floor in cells, and whether a body still gets about on it round what is stood there.

use super::{Body, CELL};
use crate::room_walls::{self, RoomWalls};
use sim::rect2::Rect2;
use sim::ship_layout::ShipLayout;
use sim::vec2::Vec2;
use std::collections::{BTreeMap, BTreeSet};

/// So few cells of floor walled off are a sliver behind a piece, and nowhere a body walks.
const SLIVER_CELLS: usize = 10;

/// A room's floor in cells, those a body's middle could stand on as it was.
pub(super) struct Grid {
    origin: Vec2,
    pub(super) columns: usize,
    pub(super) rows: usize,
    open: Vec<bool>,
    /// Per seed its cell, and each cell's region as she was laid out.
    pub(super) cells: Vec<Option<usize>>,
    met: Vec<usize>,
}

impl Grid {
    pub(super) fn new(
        layout: &ShipLayout,
        walls: &mut RoomWalls,
        (area, floor): (Rect2, f64),
        body: Body,
        stairs: &[Rect2],
        seeds: &[Vec2],
    ) -> Grid {
        let columns = ((area.size.x / CELL).ceil() as usize).max(1);
        let rows = ((area.size.y / CELL).ceil() as usize).max(1);
        let standing: Vec<Rect2> = walls
            .near(area)
            .into_iter()
            .map(|index| &layout.blockers[index])
            .filter(|blocker| blocker.bottom < floor + body.head && blocker.top > floor + body.shin)
            .map(|blocker| room_walls::plan_of(blocker).grow(body.walker))
            .chain(stairs.iter().map(|stair| stair.grow(body.walker)))
            .collect();
        let mut grid = Grid {
            origin: area.position,
            columns,
            rows,
            open: vec![true; columns * rows],
            cells: Vec::new(),
            met: Vec::new(),
        };
        for row in 0..rows {
            for column in 0..columns {
                let at = grid.middle(column, row);
                grid.open[row * columns + column] =
                    !standing.iter().any(|blocker| blocker.has_point(at));
            }
        }
        grid.cells = seeds
            .iter()
            .map(|&seed| grid.cell(seed).filter(|&cell| grid.open[cell]))
            .collect();
        grid.met = grid.reach(&[]);
        grid
    }

    pub(super) fn middle(&self, column: usize, row: usize) -> Vec2 {
        self.origin + Vec2::new((column as f64 + 0.5) * CELL, (row as f64 + 0.5) * CELL)
    }

    pub(super) fn open_cell(&self, at: Vec2) -> Option<usize> {
        self.cell(at).filter(|&cell| self.open[cell])
    }

    pub(super) fn cell(&self, at: Vec2) -> Option<usize> {
        let off = (at - self.origin) / CELL;
        if off.x < 0.0 || off.y < 0.0 {
            return None;
        }
        let (column, row) = (off.x as usize, off.y as usize);
        (column < self.columns && row < self.rows).then_some(row * self.columns + column)
    }

    /// Round `grown` seeds that met still meet, only slivers are walled off, one gets to each `stood`.
    pub(super) fn keeps_ways(
        &self,
        grown: &[Rect2],
        moved: &[(usize, usize)],
        stood: &[Rect2],
    ) -> bool {
        let now = self.reach(grown);
        let before = &self.met;
        let mut cells = self.cells.clone();
        for &(seed, cell) in moved {
            cells[seed] = Some(cell);
        }
        for (a, &cell_a) in cells.iter().enumerate() {
            let Some(cell_a) = cell_a else {
                continue;
            };
            if now[cell_a] == usize::MAX {
                return false;
            }
            for &cell_b in cells.iter().skip(a + 1).flatten() {
                if before[cell_a] == before[cell_b] && now[cell_a] != now[cell_b] {
                    return false;
                }
            }
        }
        let seeded = |regions: &[usize]| -> BTreeSet<usize> {
            cells.iter().flatten().map(|&cell| regions[cell]).collect()
        };
        let (was, is) = (seeded(before), seeded(&now));
        let mut walled_off: BTreeMap<usize, usize> = BTreeMap::new();
        for (&region, &old) in now.iter().zip(before) {
            if region != usize::MAX && !is.contains(&region) && was.contains(&old) {
                *walled_off.entry(region).or_default() += 1;
            }
        }
        let gets_to = |stood: &Rect2| {
            is.is_empty()
                || (0..now.len()).any(|cell| {
                    is.contains(&now[cell])
                        && stood.has_point(self.middle(cell % self.columns, cell / self.columns))
                })
        };
        walled_off.values().all(|&cells| cells <= SLIVER_CELLS) && stood.iter().all(gets_to)
    }

    /// Each open cell's region, numbered; usize::MAX for a cell shut.
    pub(super) fn reach(&self, grown: &[Rect2]) -> Vec<usize> {
        let count = self.columns * self.rows;
        let mut region = vec![usize::MAX; count];
        let open: Vec<bool> = (0..count)
            .map(|cell| {
                self.open[cell] && {
                    let at = self.middle(cell % self.columns, cell / self.columns);
                    !grown.iter().any(|area| area.has_point(at))
                }
            })
            .collect();
        let mut next = 0;
        let mut queue = Vec::new();
        for start in 0..count {
            if !open[start] || region[start] != usize::MAX {
                continue;
            }
            region[start] = next;
            queue.push(start);
            while let Some(cell) = queue.pop() {
                let (column, row) = (cell % self.columns, cell / self.columns);
                let mut visit = |other: usize| {
                    if open[other] && region[other] == usize::MAX {
                        region[other] = next;
                        queue.push(other);
                    }
                };
                if column > 0 {
                    visit(cell - 1);
                }
                if column + 1 < self.columns {
                    visit(cell + 1);
                }
                if row > 0 {
                    visit(cell - self.columns);
                }
                if row + 1 < self.rows {
                    visit(cell + self.columns);
                }
            }
            next += 1;
        }
        region
    }
}
