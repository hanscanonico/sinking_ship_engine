//! Where a door's leaf lies open, and all it passes over between there and its doorway.

use sim::rect2::Rect2;
use sim::vec2::Vec2;

/// Between a leaf and what hangs beside it.
const CLEAR: f64 = 0.05;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Leaf {
    pub lies: Rect2,
    pub sill: f64,
    pub pin: Vec2,
    pub wide: f64,
    /// The plan round every place it swings through: of it, only what is `wide` off its pin.
    pub swings: Rect2,
}

impl Leaf {
    fn on(&self, floor: f64) -> bool {
        (self.sill - floor).abs() < 0.3
    }

    /// Whether it lies open over an area of a floor.
    pub fn over(&self, area: Rect2, floor: f64) -> bool {
        self.on(floor) && self.lies.grow(CLEAR).intersects(area, false)
    }

    /// Whether it lies over an area of a floor or swings through it.
    pub fn sweeps(&self, area: Rect2, floor: f64) -> bool {
        if self.over(area, floor) {
            return true;
        }
        if !self.on(floor) || !self.swings.intersects(area, false) {
            return false;
        }
        let (low, high) = (self.swings.position, self.swings.end());
        let nearest = Vec2::new(
            (self.pin.x).clamp(low.x.max(area.position.x), high.x.min(area.end().x)),
            (self.pin.y).clamp(low.y.max(area.position.y), high.y.min(area.end().y)),
        );
        nearest.distance_to(self.pin) < self.wide + CLEAR
    }

    /// Of a strip before a wall, how far along it the leaf lies or swings.
    pub fn along(&self, strip: Rect2, floor: f64, along_x: bool) -> Option<(f64, f64)> {
        if !self.sweeps(strip, floor) {
            return None;
        }
        let split = |at: Vec2| if along_x { (at.x, at.y) } else { (at.y, at.x) };
        let (pin, off) = split(self.pin);
        let near = split(strip.position).1;
        let far = split(strip.end()).1;
        let off = off - off.clamp(near, far);
        let half = ((self.wide + CLEAR).powi(2) - off * off).max(0.0).sqrt();
        let mut from = (pin - half).max(split(self.swings.position).0 - CLEAR);
        let mut to = (pin + half).min(split(self.swings.end()).0 + CLEAR);
        if self.over(strip, floor) {
            let lies = self.lies.grow(CLEAR);
            from = from.min(split(lies.position).0);
            to = to.max(split(lies.end()).0);
        }
        Some((from, to))
    }
}

/// What the leaves leave free of a stretch along a wall, `strip` before it.
pub fn unswept(
    leaves: &[Leaf],
    (from, to): (f64, f64),
    strip: Rect2,
    floor: f64,
    along_x: bool,
) -> Vec<(f64, f64)> {
    let mut taken: Vec<(f64, f64)> = leaves
        .iter()
        .filter_map(|leaf| leaf.along(strip, floor, along_x))
        .collect();
    taken.sort_by(|a, b| a.0.total_cmp(&b.0));
    taken.push((to, to));
    let mut free = Vec::new();
    let mut reached = from;
    for (low, high) in taken {
        if low.min(to) > reached {
            free.push((reached, low.min(to)));
        }
        reached = reached.max(high);
    }
    free
}
