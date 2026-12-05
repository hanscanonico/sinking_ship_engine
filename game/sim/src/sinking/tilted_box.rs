//! One cell's water at any attitude (§5b.1): its box cut by a surface level with the world, so
//! in a listing ship the water piles into the box's low corner. Seen along the world's up, the
//! box's points are three even spreads added up, one per axis, as wide as the box reaches up on
//! that axis; the share of the box under a surface is the share of that sum under it — exact,
//! from the box's eight corners (a corner's simplex, added or taken away) — and so are the
//! water's centre and the height that holds a given volume. A spread too narrow to divide by is
//! taken as one at its middle: the share shifts by half its width, and the water's centre
//! across it by the first term of how it leans that way. Heights are measured along the world's
//! up from her origin, as the sea's is (Hydrostatics.Sea). Only +, −, ×, ÷ and square roots on
//! 64-bit floats run here (D4, R21). Ship-local metres. The Godot game's Turning — an up many
//! boxes follow, for the extension's loops — and frame() are not here: only the extension's
//! path used them.
//!
//! Ported from the C# `Sinking/TiltedBox.cs`.

use crate::sim_math::SimMath;
use crate::sinking::flood_cell::FloodCell;
use crate::sinking::sea_physics::SeaPhysics;
use crate::vec3::Vec3;
use std::cmp::Ordering;

/// One cell's water at any attitude (§5b.1): its box cut by a surface level with the world.
#[derive(Clone, Debug)]
pub struct TiltedBox {
    /// The box's least corner and its extent, x, y, z.
    low: [f64; 3],
    size: [f64; 3],
    /// The water it holds full, in m³, and the thin surface over its ceiling once it is full
    /// (§5b.1), in m² per metre of head.
    capacity: f64,
    full_area: f64,
    /// The share of its water's shift across her, athwartships, that counts (FloodCell.Sideways).
    sideways: f64,
    /// At the attitude it was last turned to: whether each axis runs up (1) or down (0) along
    /// the world's up; the height of its lowest and highest corner; the axes widest first and
    /// their widths a ≥ b ≥ c; how many of them count (3, 2 or 1); and how far the dropped ones
    /// shift the share.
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
    /// The rate the share rises at, as ShareRising last found it.
    slope: f64,
    /// The up it was last turned to; and the water last asked its height of at it, and that
    /// height: asked again, the same (Height). And the volume under the last two heights asked
    /// at it, each with its height (Volume).
    up: [f64; 3],
    asked: f64,
    answer: f64,
    under: f64,
    volume: f64,
    under_before: f64,
    volume_before: f64,
}

impl TiltedBox {
    /// All three spreads are counted while the middle one times the narrowest's square is at least NarrowThree of the widest's cube; else two while the middle one's square is at least NarrowTwo of the widest's; else one — so each sum below keeps its digits.
    pub const NARROW_THREE: f64 = 1e-9;

    /// See NARROW_THREE.
    pub const NARROW_TWO: f64 = 1e-8;

    /// How near the solved height comes, as a share of the box's height along the up, and the most steps it takes.
    pub const TOLERANCE: f64 = 1e-12;

    /// See TOLERANCE.
    pub const SOLVE_STEPS: i32 = 60;

    /// The box from low to high holding capacity m³ of water, with fullArea of surface over its ceiling once full, its water's shift across her counted at sideways of itself; turned level.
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

    /// A cell's box under the sea's constants: the water its permeability and shape leave room for, the thin surface over its ceiling once full, and its sideways share.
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

    /// Turns the box to the attitude where the world's up is (upX, upY, upZ) in the ship's axes, a unit vector.
    pub fn turn(&mut self, up_x: f64, up_y: f64, up_z: f64) {
        // Turned there already: as it stands, to the last bit — a 0 to the same side of 0.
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

    /// The height of its lowest corner.
    pub fn bottom(&self) -> f64 {
        self.bottom
    }

    /// The height of its highest corner.
    pub fn top(&self) -> f64 {
        self.top
    }

    /// The water it holds full, in m³.
    pub fn capacity(&self) -> f64 {
        self.capacity
    }

    /// The surface over its ceiling once full, in m² per metre of head.
    pub fn full_area(&self) -> f64 {
        self.full_area
    }

    /// The share of its water's shift across her that counts (FloodCell.Sideways).
    pub fn sideways(&self) -> f64 {
        self.sideways
    }

    /// The water under a surface at a height, in m³: over its ceiling, its capacity and the thin surface's.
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

    /// The height its surface stands at holding water m³: worked out again only for other water, or once it has turned.
    pub fn height(&mut self, water: f64) -> f64 {
        if water != self.asked {
            self.asked = water;
            self.answer = self.height_worked(water);
        }

        self.answer
    }

    /// The height its surface stands at holding water m³, worked out.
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
            // Two spreads: a square rise over the first b, straight up to a, a square fill to
            // a + b — each solved back with one root.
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

    /// Where the water under a height has its centre, x, y, z: along a spread that counts, where its share of the sum's mean lies; across one that does not, its middle less its width times the rate the share rises at over twelve times the share — how the water leans across it, to first order. A full box's is its middle. Athwartships, its way from the box's middle counts at the box's sideways share.
    pub fn centre(&self, height: f64) -> Vec<f64> {
        let mut found = vec![0.0; 3];
        self.centre_into(height, &mut found);
        found
    }

    /// Centre() written into found, x, y, z: what her motion asks of every cell's water three times a step (ShipMotion.Loaded).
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

    /// The share of the box under t over its lowest corner, less the shift.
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

    /// How fast the share rises with t, two spreads counted.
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

    /// How fast the share rises with t, three spreads counted, kept in slope, and the share under it (Share): both worked from the same corners, each to the last bit as its own would be — a term that is not there taken away as 0 is none, as neither sum is ever -0.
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

    /// Into along, where the water's centre lies along the two counted spreads under t: each corner's triangle, added or taken away, by its area and its moment.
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

    /// Into along, where the water's centre lies along the three spreads under t: each corner's simplex, added or taken away, by its volume and moment.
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

    /// The one level at which boxes a and b together hold total m³, breaks their floors and ceilings: bracketed between the two breaks either side of it, then found between them by false position, its stale end halved; level, the volumes rise straight between the breaks and the first guess is the level. The breaks are sorted where they stand, as the Godot game sorts them.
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

    /// The level between low holding lowHeld and high holding highHeld at which boxes a and b hold total.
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

/// C#'s `Array.Sort` of a few doubles: an insertion sort (what it does under 16 items), so
/// stable, with NaN first and -0 as 0.
pub(crate) fn sort_doubles(values: &mut [f64]) {
    values.sort_by(|a, b| match a.partial_cmp(b) {
        Some(order) => order,
        None if a.is_nan() && b.is_nan() => Ordering::Equal,
        None if a.is_nan() => Ordering::Less,
        None => Ordering::Greater,
    });
}
