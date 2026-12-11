//! Per column of a Surfaces' grid, its level surfaces (decks, blockers' tops) highest first: a
//! point falling straight down finds what it lands on by a search from its height, where a
//! liner on end has hundreds over one. A column is read the first time it is asked (ADR 0087).

use std::cmp::Ordering;
use std::sync::OnceLock;

/// A level surface of a column: how high it stands wherever the point, and the lowest band
/// of the grid it is in (SpatialIndex::first_band).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Level {
    pub top: f64,
    pub surface: i32,
    pub band: i32,
}

/// A surface of a column whose height is asked point by point: a stair, and a blocker a
/// funnel stands on, whose top comes down with it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sloped {
    pub surface: i32,
    pub band: i32,
}

/// A column's surfaces: the level ones highest first, ties to the lower number, and the
/// others in number order.
#[derive(Debug, Default)]
pub struct Column {
    levels: Box<[Level]>,
    pub others: Box<[Sloped]>,
}

impl Column {
    /// A column of level surfaces in any order, none standing at no height (NaN: nothing ever
    /// lands on it), and of the others in number order.
    pub fn new(mut levels: Vec<Level>, others: Vec<Sloped>) -> Self {
        levels.retain(|level| !level.top.is_nan());
        levels.sort_by(|a, b| {
            let higher = b.top.partial_cmp(&a.top).unwrap_or(Ordering::Equal);
            higher.then(a.surface.cmp(&b.surface))
        });
        Column {
            levels: levels.into_boxed_slice(),
            others: others.into_boxed_slice(),
        }
    }

    /// The level surfaces standing no higher than a height, highest first: all of them for a
    /// height that is no number, which the asker's own test of each then turns down.
    pub fn at_or_below(&self, height: f64) -> &[Level] {
        let from = self.levels.partition_point(|level| level.top > height);
        &self.levels[from..]
    }

    /// Every level surface, highest first.
    pub fn levels(&self) -> &[Level] {
        &self.levels
    }
}

/// The columns of a grid, each read the first time it is asked and kept: a Surfaces and its
/// copies share one, and what a column holds is her layout's alone, whoever reads it.
#[derive(Debug)]
pub struct LevelColumns {
    columns: Vec<OnceLock<Column>>,
}

impl LevelColumns {
    /// Columns for a grid of so many cells in its plane, none read yet.
    pub fn new(cells: i32) -> Self {
        LevelColumns {
            columns: (0..cells).map(|_| OnceLock::new()).collect(),
        }
    }

    /// A cell's column, read by `read` if it has not been.
    pub fn column(&self, cell: i32, read: impl FnOnce() -> Column) -> &Column {
        self.columns[cell as usize].get_or_init(read)
    }

    /// How many columns have been read: what a test counts.
    pub fn read(&self) -> usize {
        self.columns
            .iter()
            .filter(|column| column.get().is_some())
            .count()
    }
}

#[cfg(test)]
mod tests {
    use super::{Column, Level, LevelColumns, Sloped};

    fn level(top: f64, surface: i32) -> Level {
        Level {
            top,
            surface,
            band: 0,
        }
    }

    /// Highest first, a height shared going to the lower number — a deck at 0 and one at -0
    /// stand at one height — and nothing kept that stands at no height.
    #[test]
    fn a_column_is_ordered_highest_first_ties_to_the_lower_number() {
        let column = Column::new(
            vec![
                level(1.0, 7),
                level(-0.0, 2),
                level(3.5, 4),
                level(0.0, 5),
                level(f64::NAN, 0),
                level(3.5, 1),
                level(f64::NEG_INFINITY, 3),
            ],
            vec![Sloped {
                surface: 9,
                band: 2,
            }],
        );
        let order: Vec<i32> = column.levels().iter().map(|level| level.surface).collect();
        assert_eq!(order, [1, 4, 7, 2, 5, 3]);
        assert_eq!(column.others.len(), 1);
    }

    /// The search from a height starts at the first surface standing no higher than it.
    #[test]
    fn a_height_finds_where_its_levels_start() {
        let column = Column::new(
            vec![level(1.0, 0), level(2.0, 1), level(2.0, 2), level(4.0, 3)],
            Vec::new(),
        );
        let from = |height: f64| -> Vec<i32> {
            column
                .at_or_below(height)
                .iter()
                .map(|level| level.surface)
                .collect()
        };
        assert_eq!(from(5.0), [3, 1, 2, 0]);
        assert_eq!(from(4.0), [3, 1, 2, 0]);
        assert_eq!(from(3.9), [1, 2, 0]);
        assert_eq!(from(2.0), [1, 2, 0]);
        assert_eq!(from(1.5), [0]);
        assert_eq!(from(0.5), [] as [i32; 0]);
        assert_eq!(from(f64::NAN), [3, 1, 2, 0]);
    }

    /// A column is read once, by its first asker.
    #[test]
    fn a_column_is_read_once() {
        let columns = LevelColumns::new(3);
        assert_eq!(columns.read(), 0);
        let mut reads = 0;
        for _ in 0..4 {
            columns.column(1, || {
                reads += 1;
                Column::default()
            });
        }

        assert_eq!(reads, 1);
        assert_eq!(columns.read(), 1);
    }
}
