//! Per grid column, its level surfaces highest first, searched from a height (ADR 0087).

use std::cmp::Ordering;
use std::sync::OnceLock;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Level {
    pub top: f64,
    pub surface: i32,
    /// SpatialIndex::first_band.
    pub band: i32,
}

/// Asked point by point: a stair, or a blocker whose top comes down with its funnel.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sloped {
    pub surface: i32,
    pub band: i32,
}

#[derive(Debug, Default)]
pub struct Column {
    /// Highest first, ties to the lower number.
    levels: Box<[Level]>,
    /// In number order.
    pub others: Box<[Sloped]>,
}

impl Column {
    /// Levels in any order; a NaN top is dropped, as nothing ever lands on it.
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

    /// All of them for a NaN height, which the asker's own test then turns down.
    pub fn at_or_below(&self, height: f64) -> &[Level] {
        let from = self.levels.partition_point(|level| level.top > height);
        &self.levels[from..]
    }

    pub fn levels(&self) -> &[Level] {
        &self.levels
    }
}

/// Shared by a Surfaces and its copies: a column holds her layout's alone, whoever reads it.
#[derive(Debug)]
pub struct LevelColumns {
    columns: Vec<OnceLock<Column>>,
}

impl LevelColumns {
    pub fn new(cells: i32) -> Self {
        LevelColumns {
            columns: (0..cells).map(|_| OnceLock::new()).collect(),
        }
    }

    pub fn column(&self, cell: i32, read: impl FnOnce() -> Column) -> &Column {
        self.columns[cell as usize].get_or_init(read)
    }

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

    /// A deck at 0 and one at -0 stand at one height.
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
