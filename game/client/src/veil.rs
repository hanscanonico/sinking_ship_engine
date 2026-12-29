//! A swimmer's frost and dark over the screen (Unity's SwimVeil), made once per step.

use crate::ahead::Ahead;
use drawing::maths::ease;
use shell::match_hud;
use shoal_ui::ImageId;

pub const WIDE: u32 = 640;
pub const HIGH: u32 = 360;
/// The dark is smooth: a quarter of the pixels will do.
const DARK: (u32, u32) = (WIDE / 2, HIGH / 2);

/// In screen heights, on an empty meter.
const REACH: f32 = 0.3;
const WANDER: f32 = 0.15;
const FEATHER: f32 = 0.24;
/// The higher, the squarer the clear middle's corners.
const SQUARE: f32 = 7.0;
const OPACITY: f32 = 0.78;
const FROST: [f32; 3] = [0.66, 0.77, 0.88];
const RIME: [f32; 3] = [0.93, 0.97, 1.0];

/// The frost's and the dark's, as `VeilImages` has them.
pub static PICTURES: Ahead<[Vec<Vec<u8>>; 2]> = Ahead::new("the veils' pictures", || {
    let steps = 1..=match_hud::VEIL_LEVELS;
    let pane = pane();
    let frost = steps.clone().map(|step| frost(step, &pane)).collect();
    [frost, steps.map(dark).collect()]
});

/// A step's at `[step - 1]`.
pub struct VeilImages {
    pub frost: Vec<ImageId>,
    pub dark: Vec<ImageId>,
}

impl VeilImages {
    /// `add` takes width, height and sRGB RGBA.
    pub fn make(mut add: impl FnMut(u32, u32, &[u8]) -> ImageId) -> VeilImages {
        let [frost, dark] = PICTURES.take();
        let frost = frost.iter().map(|rgba| add(WIDE, HIGH, rgba)).collect();
        let dark = dark.iter().map(|rgba| add(DARK.0, DARK.1, rgba)).collect();
        VeilImages { frost, dark }
    }

    /// `step` from 1.
    pub fn frost(&self, step: i32) -> Option<ImageId> {
        self.frost.get(usize::try_from(step - 1).ok()?).copied()
    }

    pub fn dark(&self, step: i32) -> Option<ImageId> {
        self.dark.get(usize::try_from(step - 1).ok()?).copied()
    }
}

fn share(step: i32) -> f32 {
    step as f32 / match_hud::VEIL_LEVELS as f32
}

/// Each pixel's middle, 0…1, row by row.
fn places((wide, high): (u32, u32)) -> impl Iterator<Item = (f32, f32)> {
    let of = |at: u32, all: u32| (at as f32 + 0.5) / all as f32;
    (0..high).flat_map(move |y| (0..wide).map(move |x| (of(x, wide), of(y, high))))
}

fn pane() -> Vec<Pane> {
    places((WIDE, HIGH)).map(|(u, v)| pane_at(u, v)).collect()
}

fn bytes(c: [f32; 4]) -> [u8; 4] {
    c.map(|v| (v.clamp(0.0, 1.0) * 255.0).round() as u8)
}

/// sRGB RGBA, straight alpha.
fn frost(step: i32, pane: &[Pane]) -> Vec<u8> {
    let cold = share(step);
    pane.iter()
        .flat_map(|at| bytes(frost_at(at, cold)))
        .collect()
}

/// sRGB RGBA, straight alpha.
fn dark(step: i32) -> Vec<u8> {
    let gone = share(step);
    places(DARK)
        .flat_map(|(u, v)| bytes(dark_at(u, v, gone)))
        .collect()
}

/// From the nearest edge across and down, in screen heights.
fn edges(u: f32, v: f32) -> (f32, f32) {
    let aspect = WIDE as f32 / HIGH as f32;
    (u.min(1.0 - u) * aspect, v.min(1.0 - v))
}

/// What of the frost no cold changes, at one place.
struct Pane {
    /// Screen heights from the edge, less in a corner, where both edges count.
    edge: f32,
    /// How far ahead of the rest it grows here, -1…1.
    ahead: f32,
    /// How thick its needles stand, 0…1.
    crystals: f32,
    /// How its whole plate catches the light, -0.5…0.5.
    facet: f32,
}

/// Plates of ice to a screen's height, each its needles' own way, as frost grows on a window.
const PLATES: f32 = 13.0;

fn pane_at(u: f32, v: f32) -> Pane {
    let (across, down) = edges(u, v);
    let edge = -((-SQUARE * across).exp() + (-SQUARE * down).exp()).ln() / SQUARE;
    let (x, y) = (u * WIDE as f32 / HIGH as f32, v);
    let bend = |seed: i32| 0.03 * noise(x * 11.0, y * 11.0, seed);
    let (i, j) = plate((x + bend(5)) * PLATES, (y + bend(6)) * PLATES);
    let (sin, cos) = (chance(i, j, 9) * std::f32::consts::PI).sin_cos();
    let (along, over) = (x * cos + y * sin, y * cos - x * sin);
    let needles = noise(over * 130.0, along * 13.0, i * 7 + j);
    let facet = chance(i, j, 12) - 0.5;
    let wide = |often: f32, seed: i32| noise(x * often, y * often, seed) * 2.0 - 1.0;
    let ahead = wide(2.3, 2) + 0.6 * wide(6.0, 4) + 0.32 * facet + 0.6 * (needles - 0.5);
    Pane {
        edge,
        ahead: ahead.clamp(-1.2, 1.2),
        crystals: 0.15 + 0.55 * needles.powf(1.5) + 0.25 * noise(x * 150.0, y * 150.0, 3),
        facet,
    }
}

fn frost_at(pane: &Pane, cold: f32) -> [f32; 4] {
    let front = (REACH + WANDER * pane.ahead) * cold - pane.edge;
    let thick = (front / (FEATHER * (0.35 + 0.65 * cold))).clamp(0.0, 1.0);
    let thick = ease(thick);
    let mix = |a: f32, b: f32, t: f32| a + (b - a) * t;
    let white = (pane.crystals * (0.5 + 0.5 * thick) + 0.12 * pane.facet).clamp(0.0, 1.0);
    [
        mix(FROST[0], RIME[0], white),
        mix(FROST[1], RIME[1], white),
        mix(FROST[2], RIME[2], white),
        // Thin, only its crystals show; thick, it is whole.
        OPACITY
            * thick
            * mix(
                0.2 + 0.8 * pane.crystals,
                0.72 + 0.28 * pane.crystals,
                thick,
            ),
    ]
}

/// SwimVeil.DarkAt.
fn dark_at(u: f32, v: f32, gone: f32) -> [f32; 4] {
    let (across, down) = edges(u, v);
    let edge = across.min(down);
    let reach = 0.55 * gone;
    let shade = ((reach - edge) / 0.25).clamp(0.0, 1.0);
    [0.0, 0.02, 0.05, shade * (0.6 + (0.97 - 0.6) * gone)]
}

/// Ken Perlin's permutation.
const P: [u8; 256] = [
    151, 160, 137, 91, 90, 15, 131, 13, 201, 95, 96, 53, 194, 233, 7, 225, 140, 36, 103, 30, 69,
    142, 8, 99, 37, 240, 21, 10, 23, 190, 6, 148, 247, 120, 234, 75, 0, 26, 197, 62, 94, 252, 219,
    203, 117, 35, 11, 32, 57, 177, 33, 88, 237, 149, 56, 87, 174, 20, 125, 136, 171, 168, 68, 175,
    74, 165, 71, 134, 139, 48, 27, 166, 77, 146, 158, 231, 83, 111, 229, 122, 60, 211, 133, 230,
    220, 105, 92, 41, 55, 46, 245, 40, 244, 102, 143, 54, 65, 25, 63, 161, 1, 216, 80, 73, 209, 76,
    132, 187, 208, 89, 18, 169, 200, 196, 135, 130, 116, 188, 159, 86, 164, 100, 109, 198, 173,
    186, 3, 64, 52, 217, 226, 250, 124, 123, 5, 202, 38, 147, 118, 126, 255, 82, 85, 212, 207, 206,
    59, 227, 47, 16, 58, 17, 182, 189, 28, 42, 223, 183, 170, 213, 119, 248, 152, 2, 44, 154, 163,
    70, 221, 153, 101, 155, 167, 43, 172, 9, 129, 22, 39, 253, 19, 98, 108, 110, 79, 113, 224, 232,
    178, 185, 112, 104, 218, 246, 97, 228, 251, 34, 242, 193, 238, 210, 144, 12, 191, 179, 162,
    241, 81, 51, 145, 235, 249, 14, 239, 107, 49, 192, 214, 31, 181, 199, 106, 157, 184, 84, 204,
    176, 115, 121, 50, 45, 127, 4, 150, 254, 138, 236, 205, 93, 222, 114, 67, 29, 24, 72, 243, 141,
    128, 195, 78, 66, 215, 61, 156, 180,
];

/// 0…1, a cell's own under each `seed`.
fn chance(i: i32, j: i32, seed: i32) -> f32 {
    let through = |at: i32| i32::from(P[(at & 255) as usize]);
    through(through(through(i) + j) + seed) as f32 / 255.0
}

/// 0…1, smooth from cell to cell.
fn noise(x: f32, y: f32, seed: i32) -> f32 {
    let (i, j) = (x.floor() as i32, y.floor() as i32);
    let (u, v) = (ease(x - x.floor()), ease(y - y.floor()));
    let mix = |a: f32, b: f32, t: f32| a + (b - a) * t;
    let row = |j: i32| mix(chance(i, j, seed), chance(i + 1, j, seed), u);
    mix(row(j), row(j + 1), v)
}

/// The cell whose own point is nearest: a plate of ice.
fn plate(x: f32, y: f32) -> (i32, i32) {
    let (at_x, at_y) = (x.floor() as i32, y.floor() as i32);
    let mut nearest = (f32::MAX, (at_x, at_y));
    for i in at_x - 1..=at_x + 1 {
        for j in at_y - 1..=at_y + 1 {
            let off = (
                i as f32 + chance(i, j, 1) - x,
                j as f32 + chance(i, j, 2) - y,
            );
            let far = off.0 * off.0 + off.1 * off.1;
            if far < nearest.0 {
                nearest = (far, (i, j));
            }
        }
    }
    nearest.1
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_frost_comes_in_from_the_edges_and_further_into_the_corners() {
        let full = frost(match_hud::VEIL_LEVELS, &pane());
        let alpha = |x: u32, y: u32| full[((y * WIDE + x) * 4 + 3) as usize];
        assert_eq!(alpha(WIDE / 2, HIGH / 2), 0);
        assert!(alpha(WIDE / 2, 2) > 100);
        let clear = |along: &dyn Fn(u32) -> (u32, u32)| {
            (0..HIGH / 2)
                .take_while(|at| alpha(along(*at).0, along(*at).1) > 0)
                .count()
        };
        // As far from both edges in screen heights: as many pixels in from each.
        let corners = [
            clear(&|d| (d, d)),
            clear(&|d| (WIDE - 1 - d, d)),
            clear(&|d| (d, HIGH - 1 - d)),
            clear(&|d| (WIDE - 1 - d, HIGH - 1 - d)),
        ];
        let along_the_top: Vec<usize> = (HIGH / 2..WIDE - HIGH / 2)
            .map(|x| clear(&|d| (x, d)))
            .collect();
        let mean = |all: &[usize]| all.iter().sum::<usize>() as f32 / all.len() as f32;
        let (corner, top) = (mean(&corners), mean(&along_the_top));
        assert!(corner > top, "{corner} > {top}");
        let (least, most) = (along_the_top.iter().min(), along_the_top.iter().max());
        let wander = most.unwrap() - least.unwrap();
        assert!(wander > HIGH as usize / 10, "a straight front: {wander}");
    }

    #[test]
    fn the_noise_stays_in_its_range_and_varies() {
        let samples: Vec<f32> = (0..400)
            .map(|i| noise(i as f32 * 0.37, i as f32 * 0.11, 3))
            .collect();
        assert!(samples.iter().all(|s| (0.0..=1.0).contains(s)));
        let spread = samples.iter().copied().fold(f32::MIN, f32::max)
            - samples.iter().copied().fold(f32::MAX, f32::min);
        assert!(spread > 0.4, "{spread}");
    }

    #[test]
    fn no_step_draws_no_veil() {
        let images = VeilImages {
            frost: vec![ImageId(7)],
            dark: vec![],
        };
        assert_eq!(images.frost(0), None);
        assert_eq!(images.frost(1), Some(ImageId(7)));
        assert_eq!(images.dark(1), None);
    }
}
