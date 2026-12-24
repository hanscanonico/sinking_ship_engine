//! Foam on her water, baked once and tiling: a veil that tears, and the bubbles in it (ADR 0316).

use crate::sea_foam::{hash, noise, ranked, share, SIZE};

struct Round {
    at: [f32; 2],
    wide: f32,
}

/// Widths by a power law, the widest laid first, no two nearer than `apart` of their widths.
struct Strewn {
    count: u32,
    most: f32,
    least: f32,
    power: f32,
    apart: f32,
    seed: u32,
}

const HOLES: Strewn = Strewn {
    count: 170,
    most: 0.060,
    least: 0.011,
    power: 1.5,
    apart: 1.15,
    seed: 11,
};
const BUBBLES: Strewn = Strewn {
    count: 2600,
    most: 0.017,
    least: 0.0034,
    power: 2.0,
    apart: 1.12,
    seed: 21,
};
const TRIES: u32 = 12;

fn off(a: f32, b: f32) -> f32 {
    let d = (a - b).abs();
    d.min(1.0 - d)
}

impl Strewn {
    fn rounds(&self) -> Vec<Round> {
        let (low, high) = (self.most.powf(-self.power), self.least.powf(-self.power));
        let mut wide: Vec<f32> = (0..self.count)
            .map(|k| {
                let drawn = share(hash(k as usize, 0, self.seed));
                (low + (high - low) * drawn).powf(-1.0 / self.power)
            })
            .collect();
        wide.sort_by(|a, b| b.total_cmp(a));
        let mut laid: Vec<Round> = Vec::with_capacity(wide.len());
        for (k, wide) in wide.into_iter().enumerate() {
            let free = (1..=TRIES).find_map(|n| {
                let h = hash(k, n as usize, self.seed);
                let at = [share(h), share(h >> 16)];
                laid.iter()
                    .all(|r| {
                        off(at[0], r.at[0]).hypot(off(at[1], r.at[1]))
                            >= (r.wide + wide) * self.apart
                    })
                    .then_some(at)
            });
            if let Some(at) = free {
                laid.push(Round { at, wide });
            }
        }
        laid
    }

    /// The most any round makes of a texel, by its distance in that round's widths up to `reach`.
    fn painted(&self, reach: f32, makes: impl Fn(f32) -> f32) -> Vec<f32> {
        let side = SIZE as f32;
        let mut map = vec![0.0f32; SIZE * SIZE];
        for r in self.rounds() {
            let span = (r.wide * reach * side).ceil() as isize;
            let mid = [(r.at[0] * side) as isize, (r.at[1] * side) as isize];
            for dy in -span..=span {
                for dx in -span..=span {
                    let (x, y) = (mid[0] + dx, mid[1] + dy);
                    let far = (x as f32 / side - r.at[0]).hypot(y as f32 / side - r.at[1]) / r.wide;
                    if far < reach {
                        let wrap = |c: isize| c.rem_euclid(SIZE as isize) as usize;
                        let texel = &mut map[wrap(y) * SIZE + wrap(x)];
                        *texel = texel.max(makes(far));
                    }
                }
            }
        }
        map
    }
}

fn read(map: &[f32], u: f32, v: f32) -> f32 {
    let (x, y) = (u * SIZE as f32, v * SIZE as f32);
    let (fx, fy) = (x.fract(), y.fract());
    let at = |dx: usize, dy: usize| map[(y as usize + dy) % SIZE * SIZE + (x as usize + dx) % SIZE];
    let top = at(0, 0) + (at(1, 0) - at(0, 0)) * fx;
    let low = at(0, 1) + (at(1, 1) - at(0, 1)) * fx;
    top + (low - top) * fy
}

/// Noise over `octaves`, each twice as fine and `gain` as strong as the last.
fn clouds(u: f32, v: f32, cells: usize, seed: u32, octaves: u32, gain: f32) -> f32 {
    let (mut sum, mut whole) = (0.0, 0.0);
    for k in 0..octaves {
        let strong = gain.powi(k as i32);
        sum += strong * noise(u, v, cells << k, seed + k);
        whole += strong;
    }
    sum / whole
}

/// Texels the veil's climbs are told over, the texel in their middle.
const CLIMB: usize = 8;

/// How late the veil tears there, how deep in a bubble it is, and how it climbs across and down.
pub(crate) fn picture() -> Vec<[u8; 4]> {
    let holes = HOLES.painted(2.2, |far| (-1.3 * far * far).exp());
    let bubbles = BUBBLES.painted(1.05, |far| {
        let t = ((1.05 - far) / 0.5).clamp(0.0, 1.0);
        t * t * (3.0 - 2.0 * t)
    });
    let mut veil = Vec::with_capacity(SIZE * SIZE);
    for y in 0..SIZE {
        for x in 0..SIZE {
            let (u, v) = (x as f32 / SIZE as f32, y as f32 / SIZE as f32);
            // Folded as stirred foam is: round holes and lumps are drawn out and bent.
            let push = |seed: u32| {
                0.13 * (noise(u, v, 4, seed) - 0.5)
                    + 0.07 * (noise(u, v, 9, seed + 1) - 0.5)
                    + 0.028 * (noise(u, v, 21, seed + 2) - 0.5)
                    + 0.010 * (noise(u, v, 45, seed + 3) - 0.5)
            };
            let (s, t) = ((u + push(1)).rem_euclid(1.0), (v + push(5)).rem_euclid(1.0));
            veil.push(
                0.55 * clouds(u, v, 4, 50, 2, 0.5) + 0.75 * clouds(s, t, 11, 40, 3, 0.6)
                    - 0.50 * read(&holes, s, t),
            );
        }
    }
    let veil = ranked(&veil);
    let at = |x: usize, y: usize| i32::from(veil[y % SIZE * SIZE + x % SIZE]);
    let climbs = |from: i32, to: i32| (128 + (to - from)).clamp(0, 255) as u8;
    let (on, back) = (CLIMB / 2, SIZE - CLIMB / 2);
    (0..SIZE * SIZE)
        .map(|k| {
            let (x, y) = (k % SIZE, k / SIZE);
            [
                veil[k],
                (bubbles[k] * 255.0).round() as u8,
                climbs(at(x + back, y), at(x + on, y)),
                climbs(at(x, y + back), at(x, y + on)),
            ]
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rounds_keep_apart_and_most_find_room() {
        for strewn in [HOLES, BUBBLES] {
            let laid = strewn.rounds();
            assert!(
                laid.len() as f32 > 0.8 * strewn.count as f32,
                "{}",
                laid.len()
            );
            for (k, a) in laid.iter().enumerate() {
                for b in &laid[..k] {
                    let far = off(a.at[0], b.at[0]).hypot(off(a.at[1], b.at[1]));
                    assert!(far >= (a.wide + b.wide) * strewn.apart);
                }
            }
        }
    }

    #[test]
    fn its_climbs_are_told_over_what_the_shader_takes_them_for() {
        let src = include_str!("shaders/clear.wgsl");
        let told = format!("const VEIL_CLIMB: f32 = {};", CLIMB as f32 / SIZE as f32);
        assert!(src.contains(&told), "{told}");
        let mean = |c: usize| {
            let sum: u64 = picture().iter().map(|texel| u64::from(texel[c])).sum();
            sum as f32 / (SIZE * SIZE) as f32
        };
        assert!((mean(2) - 128.0).abs() < 0.5 && (mean(3) - 128.0).abs() < 0.5);
    }

    #[test]
    fn it_tiles() {
        let picture = picture();
        for c in 0..2 {
            let step = |a: usize, b: usize| picture[a][c].abs_diff(picture[b][c]) as f32;
            let mean = |pairs: &dyn Fn(usize) -> (usize, usize)| {
                let sum: f32 = (0..SIZE).map(pairs).map(|(a, b)| step(a, b)).sum();
                sum / SIZE as f32
            };
            let inside: f32 = (1..8)
                .map(|k| mean(&|y| (y * SIZE + 60 * k, y * SIZE + 60 * k + 1)))
                .sum::<f32>()
                / 7.0;
            let seam = mean(&|y| (y * SIZE + SIZE - 1, y * SIZE));
            let below = mean(&|x| ((SIZE - 1) * SIZE + x, x));
            assert!(
                seam < inside * 2.0 && below < inside * 2.0,
                "{c}: {inside} {seam} {below}"
            );
        }
    }
}
