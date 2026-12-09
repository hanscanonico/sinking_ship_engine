//! Things of her plan filed by the squares they reach into, so a question about a spot of her
//! asks only what stands near it (#298, #312): her blockers, decks, rooms, railings' ends.
//!
//! Drawn only. The sim's `SpatialIndex` answers in ascending order behind a lock and is sized
//! by the match's data; this answers square by square, x then z, in the order things were
//! filed, and allocates nothing to be asked (RoomWalls asks millions of times for a Titanic).

use sim::rect2::Rect2;
use sim::vec2::Vec2;
use std::collections::HashMap;

#[derive(Clone, Debug)]
pub struct PlanGrid<T> {
    side: f64,
    squares: HashMap<(i32, i32), Vec<T>>,
}

impl<T: Clone> PlanGrid<T> {
    /// An empty grid of squares so many metres on a side.
    pub fn new(side: f64) -> Self {
        PlanGrid {
            side,
            squares: HashMap::new(),
        }
    }

    /// The square along one axis a coordinate is in.
    pub fn key(&self, along: f64) -> i32 {
        (along / self.side).floor() as i32
    }

    /// Files a thing under every square from a low corner to a high one, edges and all.
    pub(crate) fn file_between(&mut self, low: Vec2, high: Vec2, thing: T) {
        for x in self.key(low.x)..=self.key(high.x) {
            for z in self.key(low.y)..=self.key(high.y) {
                self.squares.entry((x, z)).or_default().push(thing.clone());
            }
        }
    }

    /// Files a thing under every square an area reaches into, edges and all.
    pub fn file(&mut self, area: Rect2, thing: T) {
        self.file_between(area.position, area.end(), thing);
    }

    /// What is filed under a square, by its keys; nothing for a square none reaches.
    pub fn square(&self, x: i32, z: i32) -> &[T] {
        self.squares.get(&(x, z)).map_or(&[], Vec::as_slice)
    }

    /// The square's own list, to add to in place (a railing's end filed once).
    pub(crate) fn square_mut(&mut self, x: i32, z: i32) -> &mut Vec<T> {
        self.squares.entry((x, z)).or_default()
    }

    /// What is filed under the square a point of her plan is in.
    pub fn at(&self, x: f64, z: f64) -> &[T] {
        self.square(self.key(x), self.key(z))
    }

    /// What is filed under each square an area reaches into, edges and all, x then z: a thing
    /// reaching into more than one is met once in each.
    pub fn over(&self, area: Rect2) -> impl Iterator<Item = &[T]> {
        let end = area.end();
        let (x0, x1) = (self.key(area.position.x), self.key(end.x));
        let (z0, z1) = (self.key(area.position.y), self.key(end.y));
        (x0..=x1).flat_map(move |x| (z0..=z1).map(move |z| self.square(x, z)))
    }
}
