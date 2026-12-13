//! Only + − × ÷ and square roots on 64-bit floats, for determinism; heights along the world's up.

use crate::sim_math::SimMath;
use crate::sinking::flood_cell::FloodCell;
use crate::sinking::sea_physics::SeaPhysics;
use crate::vec3::Vec3;
use std::cmp::Ordering;

/// One cell's water at any attitude: its box cut by a level surface, exact from its corners.
#[derive(Clone, Debug)]
pub struct TiltedBox {
    low: [f64; 3],
    size: [f64; 3],
    /// m³; full_area in m² per metre of head over the ceiling.
    capacity: f64,
    full_area: f64,
    /// FloodCell.Sideways.
    sideways: f64,
    /// At the last attitude turned to; a, b, c the widths widest first.
    rising: [u8; 3],
    widths: [f64; 3],
    bottom: f64,
    top: f64,
    order: [usize; 3],
    a: f64,
    b: f64,
    c: f64,
    counted: i32,
    shift: f64,
    /// As ShareRising last found it.
    slope: f64,
    /// Caches, at this up: Height's last answer, Volume's last two.
    up: [f64; 3],
    asked: f64,
    answer: f64,
    under: f64,
    volume: f64,
    under_before: f64,
    volume_before: f64,
}

impl TiltedBox {
    /// Three spreads count while b·c² ≥ this·a³ (two while b² ≥ NARROW_TWO·a²): sums keep digits.
    pub const NARROW_THREE: f64 = 1e-9;

    pub const NARROW_TWO: f64 = 1e-8;

    /// A share of the box's height along the up.
    pub const TOLERANCE: f64 = 1e-12;

    pub const SOLVE_STEPS: i32 = 60;

    /// Turned level.
    pub fn new(low: Vec3, high: Vec3, capacity: f64, full_area: f64, sideways: f64) -> Self {
        let mut made = TiltedBox {
            low: [0.0; 3],
            size: [0.0; 3],
            capacity,
            full_area,
            sideways,
            rising: [1, 1, 1],
            widths: [0.0; 3],
            bottom: 0.0,
            top: 0.0,
            order: [1, 0, 2],
            a: 0.0,
            b: 0.0,
            c: 0.0,
            counted: 1,
            shift: 0.0,
            slope: 0.0,
            up: [f64::NAN; 3],
            asked: f64::NAN,
            answer: f64::NAN,
            under: f64::NAN,
            volume: f64::NAN,
            under_before: f64::NAN,
            volume_before: f64::NAN,
        };
        for axis in 0..3 {
            made.low[axis] = low[axis];
            made.size[axis] = high[axis] - low[axis];
        }

        made.turn(0.0, 1.0, 0.0);
        made
    }

    pub fn of(cell: &FloodCell, sea: &SeaPhysics) -> TiltedBox {
        let plan = (cell.high.x - cell.low.x) * (cell.high.z - cell.low.z);
        let area = plan * cell.permeability_in(sea) * cell.shape;
        let capacity = area * (cell.high.y - cell.low.y);
        TiltedBox::new(
            cell.low,
            cell.high,
            capacity,
            area * sea.full_surface,
            cell.sideways,
        )
    }

    /// The world's up as a unit vector in the ship's axes.
    pub fn turn(&mut self, up_x: f64, up_y: f64, up_z: f64) {
        // Turned there already, to the last bit: a 0 on the same side of 0.
        if up_x == self.up[0]
            && up_y == self.up[1]
            && up_z == self.up[2]
            && (up_x != 0.0 || 1.0 / up_x == 1.0 / self.up[0])
            && (up_y != 0.0 || 1.0 / up_y == 1.0 / self.up[1])
            && (up_z != 0.0 || 1.0 / up_z == 1.0 / self.up[2])
        {
            return;
        }

        self.up = [up_x, up_y, up_z];
        self.asked = f64::NAN;
        self.under = f64::NAN;
        self.under_before = f64::NAN;
        let reach_x = up_x * self.size[0];
        let reach_y = up_y * self.size[1];
        let reach_z = up_z * self.size[2];
        self.rising[0] = u8::from(reach_x >= 0.0);
        self.rising[1] = u8::from(reach_y >= 0.0);
        self.rising[2] = u8::from(reach_z >= 0.0);
        self.widths[0] = SimMath::abs(reach_x);
        self.widths[1] = SimMath::abs(reach_y);
        self.widths[2] = SimMath::abs(reach_z);
        self.bottom = (up_x * self.low[0])
            + (up_y * self.low[1])
            + (up_z * self.low[2])
            + SimMath::min(reach_x, 0.0)
            + SimMath::min(reach_y, 0.0)
            + SimMath::min(reach_z, 0.0);
        let widths = self.widths;
        self.top = self.bottom + widths[0] + widths[1] + widths[2];

        // The axes widest first, in a fixed order where two are as wide.
        let mut a = 0;
        let mut b = 1;
        let mut c = 2;
        if widths[b] > widths[a] {
            a = 1;
            b = 0;
        }

        if widths[c] > widths[b] {
            std::mem::swap(&mut b, &mut c);
            if widths[b] > widths[a] {
                std::mem::swap(&mut a, &mut b);
            }
        }

        self.order = [a, b, c];
        self.a = widths[a];
        self.b = widths[b];
        self.c = widths[c];
        if self.b * self.c * self.c >= Self::NARROW_THREE * self.a * self.a * self.a {
            self.counted = 3;
            self.shift = 0.0;
        } else if self.b * self.b >= Self::NARROW_TWO * self.a * self.a {
            self.counted = 2;
            self.shift = self.c * 0.5;
        } else {
            self.counted = 1;
            self.shift = (self.b + self.c) * 0.5;
        }
    }

    pub fn bottom(&self) -> f64 {
        self.bottom
    }

    pub fn top(&self) -> f64 {
        self.top
    }

    pub fn capacity(&self) -> f64 {
        self.capacity
    }

    pub fn full_area(&self) -> f64 {
        self.full_area
    }

    pub fn sideways(&self) -> f64 {
        self.sideways
    }

    /// m³; over the ceiling, the capacity and the thin surface's.
    pub fn volume(&mut self, height: f64) -> f64 {
        if height <= self.bottom {
            return 0.0;
        }

        if height >= self.top {
            return self.capacity + (self.full_area * (height - self.top));
        }

        if height != self.under {
            if height == self.under_before {
                self.under_before = self.under;
                self.under = height;
                std::mem::swap(&mut self.volume, &mut self.volume_before);
            } else {
                self.under_before = self.under;
                self.volume_before = self.volume;
                self.under = height;
                self.volume = self.capacity * self.share(height - self.bottom - self.shift);
            }
        }

        self.volume
    }

    /// Worked out again only for other water, or once it has turned.
    pub fn height(&mut self, water: f64) -> f64 {
        if water != self.asked {
            self.asked = water;
            self.answer = self.height_worked(water);
        }

        self.answer
    }

    fn height_worked(&mut self, water: f64) -> f64 {
        if water <= 0.0 {
            return self.bottom;
        }

        if water >= self.capacity {
            return self.top + ((water - self.capacity) / self.full_area);
        }

        let share = water / self.capacity;
        let (a, b, c) = (self.a, self.b, self.c);
        if self.counted == 1 {
            return self.bottom + self.shift + (share * a);
        }

        if self.counted == 2 {
            // Square rise over b, straight to a, square fill to a + b: each solved by one root.
            let t = if share * 2.0 * a <= b {
                SimMath::sqrt(2.0 * a * b * share)
            } else if share <= 1.0 - (b / (2.0 * a)) {
                (share * a) + (b * 0.5)
            } else {
                a + b - SimMath::sqrt(2.0 * a * b * (1.0 - share))
            };

            return self.bottom + self.shift + t;
        }

        let spread = b + c;
        if a >= spread && share * 2.0 * a >= spread && (1.0 - share) * 2.0 * a >= spread {
            // Its surface across every edge up the widest: the share rises straight.
            return self.bottom + (share * a) + (spread * 0.5);
        }

        // Three: Newton on the cubic pieces, kept within its bracket.
        let mut low = 0.0;
        let mut high = self.top - self.bottom;
        let close = Self::TOLERANCE * high;
        let mut at = share * high;
        for _ in 0..Self::SOLVE_STEPS {
            let off = self.share_rising(at) - share;
            if off < 0.0 {
                low = at;
            } else {
                high = at;
            }

            let slope = self.slope;
            let next = if slope > 0.0 {
                at - (off / slope)
            } else {
                f64::NAN
            };
            let next = if next > low && next < high {
                next
            } else {
                (low + high) * 0.5
            };
            let moved = next - at;
            at = next;
            if (moved < close && moved > -close) || high - low < close {
                break;
            }
        }

        self.bottom + at
    }

    /// To first order across a spread too narrow to count; athwartships at its sideways share.
    pub fn centre(&self, height: f64) -> Vec<f64> {
        let mut found = vec![0.0; 3];
        self.centre_into(height, &mut found);
        found
    }

    /// Asked of every cell three times a step (ShipMotion.Loaded): no allocation.
    pub fn centre_into(&self, height: f64, found: &mut [f64]) {
        let mut along = [0.5, 0.5, 0.5];
        let t = height - self.bottom - self.shift;
        if height > self.bottom && height < self.top && t > 0.0 {
            if self.counted == 3 {
                self.spreads(&mut along, t);
            } else {
                let share = self.share(t);
                let rate = if self.counted == 1 {
                    along[self.order[0]] = SimMath::min(t, self.a) / (2.0 * self.a);
                    if t < self.a {
                        1.0 / self.a
                    } else {
                        0.0
                    }
                } else {
                    self.spread(&mut along, t);
                    self.rise(t)
                };

                for narrow in self.counted as usize..3 {
                    let width = if narrow == 1 { self.b } else { self.c };
                    along[self.order[narrow]] =
                        SimMath::clamp(0.5 - (width * rate / (12.0 * share)), 0.0, 1.0);
                }
            }
        }

        for axis in 0..3 {
            let mut share = if self.rising[axis] == 1 {
                along[axis]
            } else {
                1.0 - along[axis]
            };
            if axis == 2 && self.sideways != 1.0 {
                share = 0.5 + ((share - 0.5) * self.sideways);
            }

            found[axis] = self.low[axis] + (self.size[axis] * share);
        }
    }

    /// `t` over the lowest corner, less the shift.
    fn share(&self, t: f64) -> f64 {
        if t <= 0.0 {
            return 0.0;
        }

        if self.counted == 1 {
            return SimMath::min(t / self.a, 1.0);
        }

        let a = self.a;
        let b = self.b;
        let mut past;
        if self.counted == 2 {
            let mut square = t * t;
            past = t - a;
            square -= if past > 0.0 { past * past } else { 0.0 };
            past = t - b;
            square -= if past > 0.0 { past * past } else { 0.0 };
            past = t - a - b;
            square += if past > 0.0 { past * past } else { 0.0 };
            return square / (2.0 * a * b);
        }

        let c = self.c;
        let cube3 = |past: f64| if past > 0.0 { past * past * past } else { 0.0 };
        let mut cube = t * t * t;
        cube -= cube3(t - a);
        cube -= cube3(t - b);
        cube -= cube3(t - c);
        cube += cube3(t - a - b);
        cube += cube3(t - a - c);
        cube += cube3(t - b - c);
        cube -= cube3(t - a - b - c);
        cube / (6.0 * a * b * c)
    }

    /// d share / dt, two spreads counted.
    fn rise(&self, t: f64) -> f64 {
        let mut flat = if t > 0.0 { t } else { 0.0 };
        let mut past = t - self.a;
        flat -= if past > 0.0 { past } else { 0.0 };
        past = t - self.b;
        flat -= if past > 0.0 { past } else { 0.0 };
        past = t - self.a - self.b;
        flat += if past > 0.0 { past } else { 0.0 };
        flat / (self.a * self.b)
    }

    /// Share and slope from the same corners, each bit-equal to its own (neither sum is ever -0).
    fn share_rising(&mut self, t: f64) -> f64 {
        let a = self.a;
        let b = self.b;
        let c = self.c;
        let mut square = if t > 0.0 { t * t } else { 0.0 };
        let mut cube = t * t * t;
        for (past, sign) in [
            (t - a, -1.0),
            (t - b, -1.0),
            (t - c, -1.0),
            (t - a - b, 1.0),
            (t - a - c, 1.0),
            (t - b - c, 1.0),
            (t - a - b - c, -1.0),
        ] {
            if past > 0.0 {
                if sign < 0.0 {
                    square -= past * past;
                    cube -= past * past * past;
                } else {
                    square += past * past;
                    cube += past * past * past;
                }
            }
        }

        self.slope = square / (2.0 * a * b * c);
        if t > 0.0 {
            cube / (6.0 * a * b * c)
        } else {
            0.0
        }
    }

    /// Each corner's triangle, added or taken away, by its area and moment.
    fn spread(&self, along: &mut [f64; 3], t: f64) {
        let mut area = 0.0;
        let mut moment_a = 0.0;
        let mut moment_b = 0.0;
        for corner in 0..4 {
            let on_a = corner & 1;
            let on_b = corner >> 1;
            let past = t - (f64::from(on_a) * self.a) - (f64::from(on_b) * self.b);
            if past <= 0.0 {
                continue;
            }

            let sign = if (on_a + on_b) % 2 == 0 { 1.0 } else { -1.0 };
            let square = past * past * 0.5;
            let tip = square * past / 3.0;
            area += sign * square;
            moment_a += sign * ((f64::from(on_a) * self.a * square) + tip);
            moment_b += sign * ((f64::from(on_b) * self.b * square) + tip);
        }

        along[self.order[0]] = moment_a / (area * self.a);
        along[self.order[1]] = moment_b / (area * self.b);
    }

    /// Each corner's simplex, added or taken away, by its volume and moment.
    fn spreads(&self, along: &mut [f64; 3], t: f64) {
        let mut volume = 0.0;
        let mut moment_a = 0.0;
        let mut moment_b = 0.0;
        let mut moment_c = 0.0;
        for corner in 0..8 {
            let on_a = corner & 1;
            let on_b = (corner >> 1) & 1;
            let on_c = corner >> 2;
            let past = t
                - (f64::from(on_a) * self.a)
                - (f64::from(on_b) * self.b)
                - (f64::from(on_c) * self.c);
            if past <= 0.0 {
                continue;
            }

            let sign = if (on_a + on_b + on_c) % 2 == 0 {
                1.0
            } else {
                -1.0
            };
            let cube = past * past * past / 6.0;
            let tip = cube * past * 0.25;
            volume += sign * cube;
            moment_a += sign * ((f64::from(on_a) * self.a * cube) + tip);
            moment_b += sign * ((f64::from(on_b) * self.b * cube) + tip);
            moment_c += sign * ((f64::from(on_c) * self.c * cube) + tip);
        }

        along[self.order[0]] = moment_a / (volume * self.a);
        along[self.order[1]] = moment_b / (volume * self.b);
        along[self.order[2]] = moment_c / (volume * self.c);
    }

    /// Bracketed by the floor/ceiling breaks, then false position with its stale end halved.
    pub fn common_level(
        a: &mut TiltedBox,
        b: &mut TiltedBox,
        breaks: &mut [f64],
        total: f64,
    ) -> f64 {
        sort_doubles(breaks);
        let mut below = breaks[0];
        let mut held = 0.0;
        for &at in breaks.iter() {
            let holds = a.volume(at) + b.volume(at);
            if holds >= total {
                if holds <= held {
                    return at;
                }

                return Self::between(a, b, total, below, held, at, holds);
            }

            below = at;
            held = holds;
        }

        below + ((total - held) / (a.full_area() + b.full_area()))
    }

    fn between(
        a: &mut TiltedBox,
        b: &mut TiltedBox,
        total: f64,
        mut low: f64,
        low_held: f64,
        mut high: f64,
        high_held: f64,
    ) -> f64 {
        let mut low_off = low_held - total;
        let mut high_off = high_held - total;
        let mut at = low;
        let mut stale = 0;
        for _ in 0..Self::SOLVE_STEPS {
            at = low + ((high - low) * low_off / (low_off - high_off));
            let off = a.volume(at) + b.volume(at) - total;
            if SimMath::abs(off) <= Self::TOLERANCE * total {
                return at;
            }

            if off < 0.0 {
                low = at;
                low_off = off;
                if stale == -1 {
                    high_off *= 0.5;
                }

                stale = -1;
            } else {
                high = at;
                high_off = off;
                if stale == 1 {
                    low_off *= 0.5;
                }

                stale = 1;
            }
        }

        at
    }
}

/// As C#'s `Array.Sort` of under 16 doubles (insertion, so stable): NaN first, -0 as 0.
pub(crate) fn sort_doubles(values: &mut [f64]) {
    values.sort_by(|a, b| match a.partial_cmp(b) {
        Some(order) => order,
        None if a.is_nan() && b.is_nan() => Ordering::Equal,
        None if a.is_nan() => Ordering::Less,
        None => Ordering::Greater,
    });
}
