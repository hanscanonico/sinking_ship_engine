//! The sea's foam near the eye, baked once and tiling: bubbles packed wall to wall (ADR 0616).

use crate::sea_foam::{hash, noise, share, SIZE};

/// Tries at the bubbles, widest first; those that find no room are left out.
const COUNT: usize = 9000;
const TRIES: usize = 12;
/// A bubble's half-width, in shares of the tile, by a power law.
const MOST: f32 = 0.040;
const LEAST: f32 = 0.0055;
const POWER: f32 = 1.8;
/// Under 1 they press on each other, and the wall between them is flat.
const APART: f32 = 0.86;
/// Over what the wall between two bubbles thins to nothing.
const WALL: f32 = 0.0045;
/// Past its own width, how far a bubble may be the second nearest.
const REACH: f32 = 0.04;
/// Bins a side, each wider than the two widest bubbles stand apart.
const BINS: usize = 14;
/// The steepest a dome is told, its byte's ends.
pub(crate) const STEEPEST: f32 = 2.0;

struct Bubble {
    at: [f32; 2],
    wide: f32,
}

fn off(a: f32, b: f32) -> f32 {
    let d = (a - b).abs();
    d.min(1.0 - d)
}

fn widths() -> Vec<f32> {
    let (low, high) = (MOST.powf(-POWER), LEAST.powf(-POWER));
    let mut wide: Vec<f32> = (0..COUNT)
        .map(|k| (low + (high - low) * share(hash(k, 0, 61))).powf(-1.0 / POWER))
        .collect();
    wide.sort_by(|a, b| b.total_cmp(a));
    wide
}

/// Wide ones keep to patches of their own: strewn evenly, foam is a honeycomb.
fn has_room(wide: f32, at: [f32; 2]) -> bool {
    let coarse = noise(at[0], at[1], 5, 71);
    wide < 2.2 * LEAST || coarse > 0.44 + 0.2 * (wide - LEAST) / (MOST - LEAST)
}

fn packed() -> Vec<Bubble> {
    let bin = |c: f32| ((c * BINS as f32) as usize).min(BINS - 1);
    let mut bins: Vec<Vec<Bubble>> = (0..BINS * BINS).map(|_| Vec::new()).collect();
    for (k, wide) in widths().into_iter().enumerate() {
        let free = (1..=TRIES).find_map(|n| {
            let h = hash(k, n, 67);
            let at = [share(h), share(h >> 16)];
            let clear = |b: &Bubble| {
                off(at[0], b.at[0]).hypot(off(at[1], b.at[1])) >= (b.wide + wide) * APART
            };
            let around = (0..9).all(|k| {
                let x = (bin(at[0]) + BINS + k % 3 - 1) % BINS;
                let y = (bin(at[1]) + BINS + k / 3 - 1) % BINS;
                bins[y * BINS + x].iter().all(clear)
            });
            (has_room(wide, at) && around).then_some(at)
        });
        if let Some(at) = free {
            bins[bin(at[1]) * BINS + bin(at[0])].push(Bubble { at, wide });
        }
    }
    bins.into_iter().flatten().collect()
}

/// By texel: how near the nearest bubble is, the second nearest, and how wide the nearest is.
fn nearest() -> Vec<[f32; 3]> {
    let side = SIZE as f32;
    let mut map = vec![[f32::MAX, f32::MAX, LEAST]; SIZE * SIZE];
    for b in packed() {
        let span = ((b.wide + REACH) * side).ceil() as isize;
        let mid = [(b.at[0] * side) as isize, (b.at[1] * side) as isize];
        for dy in -span..=span {
            for dx in -span..=span {
                let (x, y) = (mid[0] + dx, mid[1] + dy);
                let far = (x as f32 / side - b.at[0]).hypot(y as f32 / side - b.at[1]) - b.wide;
                let wrap = |c: isize| c.rem_euclid(SIZE as isize) as usize;
                let [first, second, wide] = &mut map[wrap(y) * SIZE + wrap(x)];
                if far < *first {
                    (*first, *second, *wide) = (far, *first, b.wide);
                } else {
                    *second = second.min(far);
                }
            }
        }
    }
    map
}

/// 1 on a wall, how its dome climbs across and down about a half, and how wide it is.
pub(crate) fn picture() -> Vec<[u8; 4]> {
    let map = nearest();
    let high: Vec<f32> = map
        .iter()
        .map(|[first, second, wide]| {
            let in_by = ((second - first) / (1.7 * wide)).clamp(0.0, 1.0);
            wide * (1.0 - (1.0 - in_by).powi(2)).sqrt()
        })
        .collect();
    let byte = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
    (0..SIZE * SIZE)
        .map(|k| {
            let (x, y) = (k % SIZE, k / SIZE);
            let at = |x: usize, y: usize| high[(y % SIZE) * SIZE + x % SIZE];
            let climbs =
                |on: f32, back: f32| 0.5 + (on - back) * SIZE as f32 / 2.0 / (2.0 * STEEPEST);
            let [first, second, wide] = map[k];
            [
                byte(1.0 - (second - first) / WALL),
                byte(climbs(at(x + 1, y), at(x + SIZE - 1, y))),
                byte(climbs(at(x, y + 1), at(x, y + SIZE - 1))),
                byte(wide / MOST),
            ]
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bubbles_of_many_widths_fill_the_tile() {
        let packed = packed();
        let wide = |least: f32| packed.iter().filter(|b| b.wide > least * MOST).count();
        assert!(packed.len() > 1200, "{} bubbles", packed.len());
        assert!(wide(0.6) > 15 && wide(0.3) > 60, "{} wide", wide(0.3));
        for (k, a) in packed.iter().enumerate() {
            for b in &packed[..k] {
                let far = off(a.at[0], b.at[0]).hypot(off(a.at[1], b.at[1]));
                assert!(far >= (a.wide + b.wide) * APART);
            }
        }
    }

    #[test]
    fn its_walls_are_thin_and_its_domes_level_in_all() {
        let picture = picture();
        let mean = |c: usize| {
            let sum: u64 = picture.iter().map(|texel| u64::from(texel[c])).sum();
            sum as f32 / (SIZE * SIZE) as f32 / 255.0
        };
        assert!((0.08..0.4).contains(&mean(0)), "walls {}", mean(0));
        assert!((mean(1) - 0.5).abs() < 0.01 && (mean(2) - 0.5).abs() < 0.01);
    }

    #[test]
    fn its_climbs_are_told_as_the_shader_reads_them() {
        let told = format!("const CELLS_STEEPEST: f32 = {STEEPEST:.1};");
        assert!(include_str!("shaders/ocean.wgsl").contains(&told), "{told}");
    }
}
