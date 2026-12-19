//! The crown a fall throws up, seen from a little above over its life: its far half, then its near.

use crate::maths::{lerp, smoothstep, GRAVITY};
use crate::plumes::billowed;
use glam::{Vec2, Vec3};
use std::f32::consts::TAU;

/// Tiles across the picture, and frames to each half: the far half's first, then the near's.
pub const ACROSS: u32 = 5;
pub const FRAMES: u32 = 20;
pub const DOWN: u32 = 2 * FRAMES / ACROSS;
/// Pixels to a tile, and the metres it shows across; half that up.
pub const TILE: (usize, usize) = (384, 224);
pub const WIDE: f32 = 1.6;
pub const HIGH: f32 = WIDE * TILE.1 as f32 / TILE.0 as f32;
/// Metres of a tile under the water's line at the crown's middle.
pub const UNDER: f32 = 0.215;
/// Seconds it plays over, at its own size.
pub const SECONDS: f32 = 0.66;
/// Radians the eye it is drawn for looks down by.
pub const LOOKS_DOWN: f32 = 0.35;

/// Metres from its middle the wall stands up at, and m/s its rim leaves at: up, out.
const FROM: f32 = 0.26;
const RISES: f32 = 2.0;
const OUT: f32 = 0.62;
/// Seconds the water goes on leaving the surface: its rim first, its foot last.
const LEAVES: f32 = 0.11;
/// Litres in its wall.
const WALL: f32 = 2.6;
const WALL_COVER: f32 = 0.6;
const FINGERS: usize = 17;
const ROUND: usize = 640;
const WALL_DOWN: usize = 40;
const RIM: usize = 520;
const STALK: usize = 48;
const SPATTER: i64 = 70;

const PIXEL: f32 = WIDE / TILE.0 as f32;

/// Metres round its rim at `seconds`.
pub fn rim(seconds: f32) -> f32 {
    FROM + OUT * seconds
}

/// Linear: its normal across and up, how thick it is, and its cover.
pub fn picture() -> Vec<[u8; 4]> {
    let (wide, high) = (TILE.0 * ACROSS as usize, TILE.1 * DOWN as usize);
    let mut pixels = vec![[128, 128, 0, 0]; wide * high];
    let fingers: Vec<Finger> = (0..FINGERS).map(Finger::of).collect();
    for tile in 0..2 * FRAMES as usize {
        let frame = tile % FRAMES as usize;
        let age = (frame as f32 + 0.5) / FRAMES as f32 * SECONDS;
        let drawn = Half::drawn(age, tile >= FRAMES as usize, &fingers);
        let (left, top) = (
            tile % ACROSS as usize * TILE.0,
            tile / ACROSS as usize * TILE.1,
        );
        for y in 0..TILE.1 {
            for x in 0..TILE.0 {
                pixels[(top + y) * wide + left + x] = drawn.pixel(x, y);
            }
        }
    }
    pixels
}

/// Water along each line of sight, in metres: all of it, and its wall's with the wall's lean.
struct Half {
    thick: Vec<f32>,
    wall: Vec<f32>,
    lean: Vec<Vec2>,
    one: Vec<f32>,
    near: bool,
}

struct Finger {
    round: f32,
    /// Share faster than the rim its tip leaves.
    ahead: f32,
    breaks: f32,
    /// Where along it a bead gathers, and its radius in metres.
    beads: [(f32, f32); 3],
}

impl Finger {
    fn of(index: usize) -> Finger {
        let share = |stream: u32| crate::maths::unit(stream, index as i64) as f32;
        let tall = share(81);
        Finger {
            round: (index as f32 + 0.85 * (share(80) - 0.5)) / FINGERS as f32 * TAU,
            ahead: lerp(0.04, 0.27, tall),
            breaks: lerp(0.13, 0.27, share(82)),
            beads: [
                (1.0, lerp(0.013, 0.021, share(83))),
                (lerp(0.5, 0.68, share(84)), lerp(0.008, 0.013, share(85))),
                (lerp(0.2, 0.36, share(86)), lerp(0.006, 0.01, share(87))),
            ],
        }
    }

    /// 1 at it, 0 between it and the next.
    fn near(&self, round: f32) -> f32 {
        let off = (round - self.round + TAU * 1.5).rem_euclid(TAU) - TAU * 0.5;
        (-(off * FINGERS as f32 / (TAU * 0.3)).powi(2)).exp()
    }
}

/// One side higher than the other, about -1 to 1.
fn lopsided(round: f32) -> f32 {
    0.5 * (round + 1.3).sin() + 0.3 * (2.0 * round + 4.0).sin() + 0.2 * (5.0 * round + 0.7).sin()
}

/// Where the wall's water is now: `down` 0 its rim, 1 its foot; none still in the rest.
fn flown(round: f32, down: f32, age: f32, faster: f32) -> Option<Vec3> {
    let flown = age - down * LEAVES;
    if flown <= 0.0 {
        return None;
    }
    let lift = 1.0 + 0.2 * lopsided(round);
    let up = RISES * lerp(1.0, 0.25, down) * lift * faster;
    let out = OUT * lerp(1.0, 0.4, down) * (0.6 + 0.4 * lift) * (0.5 + 0.5 * faster);
    let far = FROM + out * flown;
    let high = up * flown - 0.5 * GRAVITY * flown * flown;
    Some(Vec3::new(far * round.cos(), high, far * round.sin()))
}

/// 1 in the air, 0 once sunk back into the rest.
fn standing(high: f32) -> f32 {
    ((high + 0.012) / 0.024).clamp(0.0, 1.0)
}

impl Half {
    fn drawn(age: f32, near: bool, fingers: &[Finger]) -> Half {
        let size = TILE.0 * TILE.1;
        let mut half = Half {
            thick: vec![0.0; size],
            wall: vec![0.0; size],
            lean: vec![Vec2::ZERO; size],
            one: vec![0.0; size],
            near,
        };
        half.wall(age, fingers);
        half.cord(age, fingers);
        for finger in fingers {
            half.finger(age, finger);
        }
        for drop in 0..SPATTER {
            half.spatter(age, drop);
        }
        half
    }

    /// Its share of what stands at `at`: the two halves fade into each other at its sides.
    fn mine(&self, at: Vec3) -> f32 {
        let far = smoothstep(-0.12, 0.12, at.z / Vec2::new(at.x, at.z).length().max(1e-3));
        if self.near {
            1.0 - far
        } else {
            far
        }
    }

    /// In pixels, from a tile's top left.
    fn seen(at: Vec3) -> Vec2 {
        let (sin, cos) = LOOKS_DOWN.sin_cos();
        let up = at.y * cos + at.z * sin;
        Vec2::new(
            (at.x + WIDE * 0.5) / PIXEL,
            TILE.1 as f32 - (UNDER + up) / PIXEL,
        )
    }

    fn wall(&mut self, age: f32, fingers: &[Finger]) {
        let (sin, cos) = LOOKS_DOWN.sin_cos();
        let to_eye = Vec3::new(0.0, sin, -cos);
        let eye_up = Vec3::new(0.0, cos, sin);
        let each = WALL * 1e-3 / (ROUND * WALL_DOWN) as f32;
        for k in 0..ROUND {
            let round = (k as f32 + 0.5) / ROUND as f32 * TAU;
            let web = fingers.iter().map(|f| f.near(round)).fold(0.0, f32::max);
            let grain = Vec2::new(round.cos(), round.sin());
            for d in 0..WALL_DOWN {
                let down = (d as f32 + 0.5) / WALL_DOWN as f32;
                // Drawn up towards each finger's root: its rim is scalloped.
                let faster = 1.0 + 0.07 * web * (1.0 - down).powi(2);
                let Some(at) = flown(round, down, age, faster) else {
                    continue;
                };
                let mine = self.mine(at) * standing(at.y);
                if mine <= 0.0 {
                    continue;
                }
                let step = 0.5 / WALL_DOWN as f32;
                let above = flown(round, (down - step).max(0.0), age, faster).unwrap_or(at);
                let below = flown(round, down + step, age, faster)
                    .unwrap_or_else(|| at.with_y(0.0) * (FROM / rim(age - down * LEAVES)));
                let along = Vec3::new(-round.sin(), 0.0, round.cos());
                let normal = along.cross(below - above).normalize_or(Vec3::Y);
                let normal = normal * normal.dot(to_eye).signum();
                let lean = Vec2::new(normal.x, normal.dot(eye_up)) / normal.dot(to_eye).max(0.22);
                // Streaked down its fall, and torn open as it ages.
                let streaked = 0.5 + 1.4 * (0.5 + billowed(grain * 9.0 + down * 0.6, 91)).powi(2);
                let torn = billowed(grain * (3.4 + 1.3 * down), 93);
                let whole = 1.0 - smoothstep(0.0, 0.1, torn - lerp(0.9, -0.12, age / 0.42));
                let water = each * lerp(0.7, 1.5, down) * streaked * whole * mine;
                let spaced = (above.distance(below) / PIXEL).max(1.2);
                self.splat(Self::seen(at), 0.62 * spaced, water, lean);
            }
        }
    }

    /// Soft: the wall's water spread over where it stands.
    fn splat(&mut self, at: Vec2, sigma: f32, water: f32, lean: Vec2) {
        let reach = (2.6 * sigma).ceil() as i32;
        let peak = water / (TAU * sigma * sigma * PIXEL * PIXEL);
        let (x0, y0) = (at.x.floor() as i32, at.y.floor() as i32);
        for y in (y0 - reach).max(0)..(y0 + reach + 1).min(TILE.1 as i32) {
            for x in (x0 - reach).max(0)..(x0 + reach + 1).min(TILE.0 as i32) {
                let off = Vec2::new(x as f32 + 0.5, y as f32 + 0.5) - at;
                let here = peak * (-off.length_squared() / (2.0 * sigma * sigma)).exp();
                let index = y as usize * TILE.0 + x as usize;
                self.thick[index] += here;
                self.wall[index] += here;
                self.lean[index] += lean * here;
            }
        }
    }

    /// A ball of water, into `one`: balls of one cord or finger join, they do not pile up.
    fn ball(&mut self, at: Vec3, radius: f32, bounds: &mut [i32; 4]) {
        let radius = radius * self.mine(at).sqrt() * standing(at.y);
        if radius < 0.0005 {
            return;
        }
        let at = Self::seen(at);
        // Under a pixel and a half it would flicker from tile to tile: drawn wider and thinner.
        let drawn = (radius / PIXEL).max(1.5);
        let deep = 2.0 * radius * (radius / PIXEL / drawn).powi(2);
        let reach = drawn.ceil() as i32;
        let (x0, y0) = (at.x.floor() as i32, at.y.floor() as i32);
        let from = [(x0 - reach).max(0), (y0 - reach).max(0)];
        let to = [
            (x0 + reach + 1).min(TILE.0 as i32),
            (y0 + reach + 1).min(TILE.1 as i32),
        ];
        if from[0] >= to[0] || from[1] >= to[1] {
            return;
        }
        *bounds = [
            bounds[0].min(from[0]),
            bounds[1].min(from[1]),
            bounds[2].max(to[0]),
            bounds[3].max(to[1]),
        ];
        for y in from[1]..to[1] {
            for x in from[0]..to[0] {
                let off = (Vec2::new(x as f32 + 0.5, y as f32 + 0.5) - at).length() / drawn;
                let here = deep * (1.0 - off * off).max(0.0).sqrt();
                let index = y as usize * TILE.0 + x as usize;
                self.one[index] = self.one[index].max(here);
            }
        }
    }

    fn joined(&mut self, bounds: [i32; 4]) {
        for y in bounds[1]..bounds[3] {
            for x in bounds[0]..bounds[2] {
                let index = y as usize * TILE.0 + x as usize;
                self.thick[index] += std::mem::take(&mut self.one[index]);
            }
        }
    }

    /// The cord along its rim: the wall's edge draws itself in, thick at each finger's root.
    fn cord(&mut self, age: f32, fingers: &[Finger]) {
        let mut bounds = [i32::MAX, i32::MAX, 0, 0];
        let grown = lerp(0.006, 0.012, smoothstep(0.0, 0.2, age));
        for k in 0..RIM {
            let round = (k as f32 + 0.5) / RIM as f32 * TAU;
            let web = fingers.iter().map(|f| f.near(round)).fold(0.0, f32::max);
            let Some(at) = flown(round, 0.0, age, 1.0 + 0.07 * web) else {
                continue;
            };
            // Between two fingers it thins till it parts.
            let parted = smoothstep(0.2, 0.42, age) * (1.0 - web);
            self.ball(
                at,
                grown * lerp(0.55, 1.15, web) * (1.0 - parted),
                &mut bounds,
            );
        }
        self.joined(bounds);
    }

    /// A stalk run ahead of the rim, drawing itself into beads that fly on alone.
    fn finger(&mut self, age: f32, finger: &Finger) {
        let mut bounds = [i32::MAX, i32::MAX, 0, 0];
        let faster = |along: f32| 1.07 + finger.ahead * along;
        let broken = smoothstep(finger.breaks - 0.1, finger.breaks + 0.05, age);
        for k in 0..STALK {
            let along = (k as f32 + 0.5) / STALK as f32;
            let Some(at) = flown(finger.round, 0.0, age, faster(along)) else {
                continue;
            };
            // It necks first midway between two beads.
            let necks = finger
                .beads
                .iter()
                .map(|bead| (along - bead.0).abs())
                .fold(1.0, f32::min);
            let held = 1.0 - smoothstep(0.0, 1.0, broken * (1.0 + 2.5 * necks));
            self.ball(at, lerp(0.0125, 0.007, along) * held, &mut bounds);
        }
        for (along, radius) in finger.beads {
            if let Some(at) = flown(finger.round, 0.0, age, faster(along)) {
                let from = lerp(0.0125, 0.007, along);
                self.ball(at, lerp(from, radius, broken), &mut bounds);
            }
        }
        self.joined(bounds);
    }

    /// A small drop shed from the rim as it rises, on a way of its own.
    fn spatter(&mut self, age: f32, index: i64) {
        let share = |stream: u32| crate::maths::unit(stream, index) as f32;
        let shed = 0.2 * share(101);
        let faster = lerp(0.9, 1.38, share(102));
        let Some(at) = flown(share(100) * TAU, 0.0, age, faster) else {
            return;
        };
        let mut bounds = [i32::MAX, i32::MAX, 0, 0];
        let radius = lerp(0.003, 0.0085, share(103).powi(2));
        self.ball(at, radius * smoothstep(shed, shed + 0.06, age), &mut bounds);
        if bounds[0] < bounds[2] {
            self.joined(bounds);
        }
    }

    fn pixel(&self, x: usize, y: usize) -> [u8; 4] {
        let at = |x: usize, y: usize| self.thick[y.min(TILE.1 - 1) * TILE.0 + x.min(TILE.0 - 1)];
        let index = y * TILE.0 + x;
        let here = at(x, y);
        // Half its thickness is its face's height: a ball's own normal, a cord's.
        let rise = Vec2::new(
            at(x + 1, y) - at(x.saturating_sub(1), y),
            at(x, y + 1) - at(x, y.saturating_sub(1)),
        ) / (4.0 * PIXEL);
        let wall = self.wall[index];
        let leant = self.lean[index] / wall.max(1e-6) * (wall / here.max(1e-6));
        let slope = Vec2::new(-rise.x, rise.y) + leant;
        let lean = slope / (1.0 + slope.length_squared()).sqrt();
        let edge = [x, y, TILE.0 - 1 - x, TILE.1 - 1 - y]
            .into_iter()
            .fold(usize::MAX, usize::min);
        // Its wall alone is a film: seen by its lights and its edges, not as a pane of grey.
        let film = WALL_COVER * smoothstep(0.0, 0.005, wall);
        let cover = smoothstep(0.0, 0.005, here - wall).max(film) * (edge as f32 / 4.0).min(1.0);
        [
            lean.x * 0.5 + 0.5,
            lean.y * 0.5 + 0.5,
            smoothstep(0.0, 0.036, here),
            cover,
        ]
        .map(|of| (255.0 * of.clamp(0.0, 1.0)).round() as u8)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn covered(pixels: &[[u8; 4]], tile: usize) -> (f32, bool) {
        let wide = TILE.0 * ACROSS as usize;
        let (left, top) = (
            tile % ACROSS as usize * TILE.0,
            tile / ACROSS as usize * TILE.1,
        );
        let alpha = |x: usize, y: usize| pixels[(top + y) * wide + left + x][3];
        let clear = (0..TILE.0).all(|x| alpha(x, 0) == 0 && alpha(x, TILE.1 - 1) == 0)
            && (0..TILE.1).all(|y| alpha(0, y) == 0 && alpha(TILE.0 - 1, y) == 0);
        let wet = (0..TILE.0 * TILE.1).filter(|k| alpha(k % TILE.0, k / TILE.0) > 40);
        (wet.count() as f32 / (TILE.0 * TILE.1) as f32, clear)
    }

    #[test]
    fn a_crown_stands_up_falls_back_to_nothing_and_never_touches_its_tiles_edge() {
        let pixels = picture();
        let frames = FRAMES as usize;
        for half in 0..2 {
            let shares: Vec<(f32, bool)> = (0..frames)
                .map(|frame| covered(&pixels, half * frames + frame))
                .collect();
            assert!(shares.iter().all(|share| share.1), "an edge touched");
            let most = shares.iter().map(|share| share.0).fold(0.0, f32::max);
            assert!(most > 0.03, "{most}");
            assert!(shares[0].0 < 0.5 * most && shares[frames - 1].0 < 0.1 * most);
        }
    }

    #[test]
    #[ignore = "writes the picture out to look at"]
    fn dump() {
        let bytes: Vec<u8> = picture().concat();
        std::fs::write("../../playtest-out/crown.rgba", bytes).expect("written");
    }
}
