//! What the water does to a swimmer's eyes, as pictures (the Unity game's SwimVeil): frost
//! grown in from the screen's edges as the cold meter empties, thickest where two edges
//! meet and broken into crystals at its front; and the dark closing in as the breath runs
//! out. Each is made once for each of [`match_hud::VEIL_LEVELS`] steps, at [`WIDE`]×[`HIGH`],
//! and laid over the whole screen under the HUD.

use shell::match_hud;
use shoal_ui::ImageId;

/// The size the pictures are made at (SwimVeil.Wide, High).
pub const WIDE: u32 = 320;
pub const HIGH: u32 = 180;

/// How far in from an edge the frost reaches on an empty meter, its front's softness, how
/// much further it reaches into a corner (screen heights), and how opaque it is.
const REACH: f32 = 0.3;
const FEATHER: f32 = 0.06;
const CORNER: f32 = 0.12;
const OPACITY: f32 = 0.85;
const FROST: [f32; 3] = [0.74, 0.86, 0.98];
const RIME: [f32; 3] = [0.96, 0.99, 1.0];

/// The veils' pictures on the UI's GPU, a step's at `[step - 1]`.
pub struct VeilImages {
    pub frost: Vec<ImageId>,
    pub dark: Vec<ImageId>,
}

impl VeilImages {
    /// Every step of both veils made and uploaded through `add` (width, height, sRGB RGBA).
    pub fn make(mut add: impl FnMut(u32, u32, &[u8]) -> ImageId) -> VeilImages {
        let steps = 1..=match_hud::VEIL_LEVELS;
        VeilImages {
            frost: steps
                .clone()
                .map(|step| add(WIDE, HIGH, &picture(step, frost_at)))
                .collect(),
            dark: steps
                .map(|step| add(WIDE, HIGH, &picture(step, dark_at)))
                .collect(),
        }
    }

    /// The frost's picture at a step (1 to the levels), if made.
    pub fn frost(&self, step: i32) -> Option<ImageId> {
        self.frost.get(usize::try_from(step - 1).ok()?).copied()
    }

    /// The dark's picture at a step (1 to the levels), if made.
    pub fn dark(&self, step: i32) -> Option<ImageId> {
        self.dark.get(usize::try_from(step - 1).ok()?).copied()
    }
}

/// A veil's picture at a step, sRGB RGBA bytes, straight alpha.
fn picture(step: i32, at: fn(f32, f32, f32) -> [f32; 4]) -> Vec<u8> {
    let share = step as f32 / match_hud::VEIL_LEVELS as f32;
    let mut out = Vec::with_capacity((WIDE * HIGH * 4) as usize);
    for y in 0..HIGH {
        for x in 0..WIDE {
            let c = at(
                (x as f32 + 0.5) / WIDE as f32,
                (y as f32 + 0.5) / HIGH as f32,
                share,
            );
            out.extend(c.map(|v| (v.clamp(0.0, 1.0) * 255.0).round() as u8));
        }
    }
    out
}

/// How near a point is to the nearest edge (screen heights), and how far into a corner it
/// is, 0…1 (SwimVeil.Edge).
fn edge(u: f32, v: f32) -> (f32, f32) {
    let aspect = WIDE as f32 / HIGH as f32;
    let across = u.min(1.0 - u) * aspect;
    let down = v.min(1.0 - v);
    let cornered = (CORNER - (across - down).abs()).max(0.0) / CORNER;
    (across.min(down), cornered)
}

/// The frost at a point, so far come (SwimVeil.FrostAt).
fn frost_at(u: f32, v: f32, cold: f32) -> [f32; 4] {
    let (edge, cornered) = edge(u, v);
    let reach = (REACH + CORNER * cornered * 0.5) * cold;
    let crystals = 0.75 + 0.25 * perlin(u * 41.0, v * 23.0);
    let front = ((reach - edge) / FEATHER).clamp(0.0, 1.0) * crystals;
    let settled = ((reach - edge - FEATHER) / (REACH * 0.4)).clamp(0.0, 1.0);
    let mix = |a: f32, b: f32| a + (b - a) * settled;
    [
        mix(FROST[0], RIME[0]),
        mix(FROST[1], RIME[1]),
        mix(FROST[2], RIME[2]),
        front * OPACITY * mix(0.7, 1.0),
    ]
}

/// The dark at a point, so far come (SwimVeil.DarkAt).
fn dark_at(u: f32, v: f32, gone: f32) -> [f32; 4] {
    let (edge, _) = edge(u, v);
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

/// Gradient noise in the plane, about 0…1 (as Unity's Mathf.PerlinNoise reads).
fn perlin(x: f32, y: f32) -> f32 {
    let hash = |i: i32, j: i32| P[(P[(i & 255) as usize] as i32 + (j & 255)) as usize & 255];
    let grad = |h: u8, x: f32, y: f32| match h & 3 {
        0 => x + y,
        1 => -x + y,
        2 => x - y,
        _ => -x - y,
    };
    let fade = |t: f32| t * t * t * (t * (t * 6.0 - 15.0) + 10.0);
    let (xi, yi) = (x.floor() as i32, y.floor() as i32);
    let (xf, yf) = (x - x.floor(), y - y.floor());
    let (u, v) = (fade(xf), fade(yf));
    let lerp = |a: f32, b: f32, t: f32| a + (b - a) * t;
    let n = lerp(
        lerp(
            grad(hash(xi, yi), xf, yf),
            grad(hash(xi + 1, yi), xf - 1.0, yf),
            u,
        ),
        lerp(
            grad(hash(xi, yi + 1), xf, yf - 1.0),
            grad(hash(xi + 1, yi + 1), xf - 1.0, yf - 1.0),
            u,
        ),
        v,
    );
    (n * 0.5 + 0.5).clamp(0.0, 1.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_frost_comes_in_from_the_edges_and_further_into_the_corners() {
        let full = picture(match_hud::VEIL_LEVELS, frost_at);
        let alpha = |x: u32, y: u32| full[((y * WIDE + x) * 4 + 3) as usize];
        // The middle clear, an edge frosted, a corner the most.
        assert_eq!(alpha(WIDE / 2, HIGH / 2), 0);
        assert!(alpha(WIDE / 2, 2) > 150);
        // Along the diagonal the frost reaches further than straight in from an edge.
        let inward = (0..HIGH / 2)
            .take_while(|y| alpha(WIDE / 2, *y) > 0)
            .count() as f32;
        let aspect = WIDE as f32 / HIGH as f32;
        let diagonal = (0..HIGH / 2)
            .take_while(|d| alpha((*d as f32 * aspect) as u32, *d) > 0)
            .count() as f32;
        assert!(diagonal > inward, "{diagonal} > {inward}");
    }

    #[test]
    fn the_noise_stays_in_its_range_and_varies() {
        let samples: Vec<f32> = (0..400)
            .map(|i| perlin(i as f32 * 0.37, i as f32 * 0.11))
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
