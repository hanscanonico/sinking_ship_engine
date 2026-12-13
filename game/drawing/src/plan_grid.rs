//! Unlike the sim's `SpatialIndex`, answers square by square in filing order, allocating nothing.

use sim::rect2::Rect2;
use sim::vec2::Vec2;
use std::collections::HashMap;

#[derive(Clone, Debug)]
pub struct PlanGrid<T> {
    side: f64,
    squares: HashMap<(i32, i32), Vec<T>>,
}

impl<T: Clone> PlanGrid<T> {
    /// `side` in metres.
    pub fn new(side: f64) -> Self {
        PlanGrid {
            side,
            squares: HashMap::new(),
        }
    }

    pub fn key(&self, along: f64) -> i32 {
        (along / self.side).floor() as i32
    }

    pub(crate) fn file_between(&mut self, low: Vec2, high: Vec2, thing: T) {
        for x in self.key(low.x)..=self.key(high.x) {
            for z in self.key(low.y)..=self.key(high.y) {
                self.squares.entry((x, z)).or_default().push(thing.clone());
            }
        }
    }

    pub fn file(&mut self, area: Rect2, thing: T) {
        self.file_between(area.position, area.end(), thing);
    }

    pub fn square(&self, x: i32, z: i32) -> &[T] {
        self.squares.get(&(x, z)).map_or(&[], Vec::as_slice)
    }

    pub(crate) fn square_mut(&mut self, x: i32, z: i32) -> &mut Vec<T> {
        self.squares.entry((x, z)).or_default()
    }

    pub fn at(&self, x: f64, z: f64) -> &[T] {
        self.square(self.key(x), self.key(z))
    }

    /// A thing reaching into more than one square is met once in each.
    pub fn over(&self, area: Rect2) -> impl Iterator<Item = &[T]> {
        let end = area.end();
        let (x0, x1) = (self.key(area.position.x), self.key(end.x));
        let (z0, z1) = (self.key(area.position.y), self.key(end.y));
        (x0..=x1).flat_map(move |x| (z0..=z1).map(move |z| self.square(x, z)))
    }
}
