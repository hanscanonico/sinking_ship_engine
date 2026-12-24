//! The floor a body stands on about a room, and whether goods set down leave it whole (ADR 0486).

use sim::rect2::Rect2;
use sim::vec2::Vec2;

/// Metres between the places asked of.
const PITCH: f64 = 0.1;
/// Places cut off that count for nothing: a corner no wider than a foot.
const POCKET: usize = 12;
/// Places a room keeps: half a square metre to stand on.
const LEAST: usize = 50;
const NONE: u32 = u32::MAX;

pub struct WayLeft {
    low: Vec2,
    wide: usize,
    /// Each place's part of the floor, NONE where nobody stands.
    parts: Vec<u32>,
    next: u32,
}

impl WayLeft {
    pub fn over(region: Rect2, stands: impl Fn(Vec2) -> bool) -> WayLeft {
        let count = |long: f64| (long / PITCH).ceil().max(0.0) as usize + 1;
        let (wide, deep) = (count(region.size.x), count(region.size.y));
        let mut way = WayLeft {
            low: region.position,
            wide,
            parts: vec![NONE; wide * deep],
            next: 1,
        };
        for index in 0..way.parts.len() {
            if stands(way.place(index)) {
                way.parts[index] = 0;
            }
        }
        way.part(0);
        way
    }

    fn place(&self, index: usize) -> Vec2 {
        let (x, z) = (index % self.wide, index / self.wide);
        self.low + Vec2::new(x as f64, z as f64) * PITCH
    }

    /// Splits what is marked `old` into the parts it hangs together in; their sizes.
    fn part(&mut self, old: u32) -> Vec<usize> {
        let mut sizes = Vec::new();
        let mut open = Vec::new();
        for start in 0..self.parts.len() {
            if self.parts[start] != old {
                continue;
            }
            let new = self.next;
            self.next += 1;
            let mut size = 0;
            self.parts[start] = new;
            open.push(start);
            while let Some(at) = open.pop() {
                size += 1;
                let x = at % self.wide;
                let beside = [
                    (x > 0).then(|| at - 1),
                    (x + 1 < self.wide).then(|| at + 1),
                    at.checked_sub(self.wide),
                    (at + self.wide < self.parts.len()).then(|| at + self.wide),
                ];
                for near in beside.into_iter().flatten() {
                    if self.parts[near] == old {
                        self.parts[near] = new;
                        open.push(near);
                    }
                }
            }
            sizes.push(size);
        }
        sizes
    }

    /// Nobody stands within `clear` of `area` now; undone where that parts the floor or fills `room`.
    pub fn take(&mut self, area: Rect2, clear: f64, room: Rect2) -> bool {
        let before = (self.parts.clone(), self.next);
        if self.leaves_whole(area, clear) && self.stood_on(room) >= LEAST {
            return true;
        }
        (self.parts, self.next) = before;
        false
    }

    fn stood_on(&self, room: Rect2) -> usize {
        let places = (0..self.parts.len()).filter(|&index| self.parts[index] != NONE);
        places
            .filter(|&index| room.has_point(self.place(index)))
            .count()
    }

    fn leaves_whole(&mut self, area: Rect2, clear: f64) -> bool {
        let mut cut = Vec::new();
        for index in 0..self.parts.len() {
            let part = self.parts[index];
            if part != NONE && away(area, self.place(index)) < clear {
                self.parts[index] = NONE;
                if !cut.contains(&part) {
                    cut.push(part);
                }
            }
        }
        for old in cut {
            let sizes = self.part(old);
            if sizes.iter().filter(|&&size| size > POCKET).count() > 1 {
                return false;
            }
        }
        true
    }
}

pub fn away(area: Rect2, at: Vec2) -> f64 {
    let (low, high) = (area.position, area.end());
    let dx = (low.x - at.x).max(at.x - high.x).max(0.0);
    let dz = (low.y - at.y).max(at.y - high.y).max(0.0);
    dx.hypot(dz)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn floor() -> Rect2 {
        Rect2::from_xywh(0.0, 0.0, 6.0, 3.0)
    }

    fn room() -> WayLeft {
        WayLeft::over(floor(), |at| floor().grow(-0.4).has_point(at))
    }

    fn stow(way: &mut WayLeft, x: f64, z: f64, long: f64, deep: f64) -> bool {
        way.take(Rect2::from_xywh(x, z, long, deep), 0.5, floor())
    }

    #[test]
    fn goods_along_a_wall_leave_the_way_past() {
        assert!(stow(&mut room(), 2.0, 0.0, 1.5, 0.8));
    }

    #[test]
    fn goods_across_the_room_part_it() {
        assert!(!stow(&mut room(), 2.0, 0.0, 1.5, 2.4));
    }

    #[test]
    fn two_stacks_across_from_each_other_part_it_and_the_first_stays() {
        let mut way = room();
        assert!(stow(&mut way, 2.0, 0.0, 1.5, 1.1));
        assert!(!stow(&mut way, 2.0, 1.9, 1.5, 1.1));
        assert!(stow(&mut way, 4.8, 2.2, 1.2, 0.8));
    }

    #[test]
    fn a_corner_cut_off_is_no_loss() {
        assert!(stow(&mut room(), 0.95, 0.0, 0.8, 0.8));
    }

    #[test]
    fn a_room_keeps_floor_to_stand_on() {
        assert!(!stow(&mut room(), 0.0, 0.0, 5.3, 3.0));
    }
}
