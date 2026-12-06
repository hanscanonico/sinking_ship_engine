//! What the water does to a swimmer's eyes (Unity's `SwimVeil`; the Godot game's SwimVeil):
//! frost grown in from the screen's edges as its cold meter empties, thickest where two edges
//! meet and broken into crystals at its front; and the dark closing in from the edges as its
//! breath runs out. Each is a picture made once for each of `LEVELS` steps of how far it has
//! come, and laid over the whole screen under the HUD; the two never read as one — the cold is
//! white, the breath dark with a bar of its own.
//!
//! **Client glue.** Each frame, for the seat shown, take `step(cold_gone(..))` and
//! `step(1 - breath_left(..))`; for a step over 0, lay `frost(step)` / `dark(step)` (RGBA, `WIDE`
//! by `HIGH`, row 0 the top, straight alpha; upload each step once and keep it) over the whole
//! screen under the HUD, clamped. The breath bar's colour runs from `AIR` to `GASPING` under
//! `BREATH_LOW`.

/// How many steps each veil is drawn at, and the size its pictures are made at.
pub const LEVELS: i32 = 24;
pub const WIDE: usize = 320;
pub const HIGH: usize = 180;
/// How far in from an edge the frost reaches on an empty meter, its front's softness, and how
/// far further it reaches into a corner, in screen heights; how opaque it is at most.
pub const REACH: f32 = 0.3;
pub const FEATHER: f32 = 0.06;
pub const CORNER: f32 = 0.12;
pub const OPACITY: f32 = 0.85;
/// The breath reads as air, pale until under `BREATH_LOW` of a full one, then gasping.
pub const BREATH_LOW: f32 = 0.35;
pub const AIR: [f32; 3] = [0.78, 0.93, 1.0];
pub const GASPING: [f32; 3] = [1.0, 0.3, 0.25];
const FROST_COLOUR: [f32; 3] = [0.74, 0.86, 0.98];
const RIME_COLOUR: [f32; 3] = [0.96, 0.99, 1.0];

/// How far the frost has come over a seat's eyes, 0…1: the share of its cold meter gone while
/// it swims; none on its feet or out.
pub fn cold_gone(swimming: bool, is_out: bool, cold: f64, cold_meter: f64) -> f32 {
    if !swimming || is_out {
        0.0
    } else {
        (1.0 - (cold / cold_meter) as f32).clamp(0.0, 1.0)
    }
}

/// The share of a full breath a seat has left, 0…1; a full one for a seat that is out.
pub fn breath_left(is_out: bool, breath: f64, breath_meter: f64) -> f32 {
    if is_out {
        1.0
    } else {
        ((breath / breath_meter) as f32).clamp(0.0, 1.0)
    }
}

/// The step of a veil that has come so far, 0 for none.
pub fn step(share: f32) -> i32 {
    ((share * LEVELS as f32).ceil() as i32).clamp(0, LEVELS)
}

/// The frost's picture at a step: `WIDE` × `HIGH` RGBA, row 0 the top.
pub fn frost(step: i32) -> Vec<[f32; 4]> {
    made(step, frost_at)
}

/// The dark's picture at a step.
pub fn dark(step: i32) -> Vec<[f32; 4]> {
    made(step, dark_at)
}

fn made(step: i32, at: fn(f32, f32, f32) -> [f32; 4]) -> Vec<[f32; 4]> {
    let share = step as f32 / LEVELS as f32;
    let mut pixels = Vec::with_capacity(WIDE * HIGH);
    for y in 0..HIGH {
        for x in 0..WIDE {
            pixels.push(at(
                (x as f32 + 0.5) / WIDE as f32,
                (y as f32 + 0.5) / HIGH as f32,
                share,
            ));
        }
    }

    pixels
}

/// How far a point of the screen is from its nearest edge, in screen heights, and how far into
/// a corner it is, 0…1.
fn edge(u: f32, v: f32) -> (f32, f32) {
    let aspect = WIDE as f32 / HIGH as f32;
    let across = u.min(1.0 - u) * aspect;
    let down = v.min(1.0 - v);
    let cornered = (CORNER - (across - down).abs()).max(0.0) / CORNER;
    (across.min(down), cornered)
}

fn lerp3(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    [
        a[0] + (b[0] - a[0]) * t,
        a[1] + (b[1] - a[1]) * t,
        a[2] + (b[2] - a[2]) * t,
    ]
}

fn frost_at(u: f32, v: f32, cold: f32) -> [f32; 4] {
    let (edge, cornered) = edge(u, v);
    let reach = (REACH + CORNER * cornered * 0.5) * cold;
    let crystals = 0.75 + 0.25 * perlin(u * 41.0, v * 23.0);
    let front = ((reach - edge) / FEATHER).clamp(0.0, 1.0) * crystals;
    let settled = ((reach - edge - FEATHER) / (REACH * 0.4)).clamp(0.0, 1.0);
    let [r, g, b] = lerp3(FROST_COLOUR, RIME_COLOUR, settled);
    [r, g, b, front * OPACITY * (0.7 + 0.3 * settled)]
}

fn dark_at(u: f32, v: f32, gone: f32) -> [f32; 4] {
    let (edge, _) = edge(u, v);
    let reach = 0.55 * gone;
    let shade = ((reach - edge) / 0.25).clamp(0.0, 1.0);
    [0.0, 0.02, 0.05, shade * (0.6 + 0.37 * gone)]
}

/// Smooth noise over the plane, 0…1 (in place of Unity's `Mathf.PerlinNoise`): Perlin's
/// improved gradient noise on his permutation, its −1…1 brought into 0…1.
pub fn perlin(x: f32, y: f32) -> f32 {
    const P: [u8; 256] = [
        151, 160, 137, 91, 90, 15, 131, 13, 201, 95, 96, 53, 194, 233, 7, 225, 140, 36, 103, 30,
        69, 142, 8, 99, 37, 240, 21, 10, 23, 190, 6, 148, 247, 120, 234, 75, 0, 26, 197, 62, 94,
        252, 219, 203, 117, 35, 11, 32, 57, 177, 33, 88, 237, 149, 56, 87, 174, 20, 125, 136, 171,
        168, 68, 175, 74, 165, 71, 134, 139, 48, 27, 166, 77, 146, 158, 231, 83, 111, 229, 122, 60,
        211, 133, 230, 220, 105, 92, 41, 55, 46, 245, 40, 244, 102, 143, 54, 65, 25, 63, 161, 1,
        216, 80, 73, 209, 76, 132, 187, 208, 89, 18, 169, 200, 196, 135, 130, 116, 188, 159, 86,
        164, 100, 109, 198, 173, 186, 3, 64, 52, 217, 226, 250, 124, 123, 5, 202, 38, 147, 118,
        126, 255, 82, 85, 212, 207, 206, 59, 227, 47, 16, 58, 17, 182, 189, 28, 42, 223, 183, 170,
        213, 119, 248, 152, 2, 44, 154, 163, 70, 221, 153, 101, 155, 167, 43, 172, 9, 129, 22, 39,
        253, 19, 98, 108, 110, 79, 113, 224, 232, 178, 185, 112, 104, 218, 246, 97, 228, 251, 34,
        242, 193, 238, 210, 144, 12, 191, 179, 162, 241, 81, 51, 145, 235, 249, 14, 239, 107, 49,
        192, 214, 31, 181, 199, 106, 157, 184, 84, 204, 176, 115, 121, 50, 45, 127, 4, 150, 254,
        138, 236, 205, 93, 222, 114, 67, 29, 24, 72, 243, 141, 128, 195, 78, 66, 215, 61, 156, 180,
    ];
    let p = |i: i32| P[(i & 255) as usize] as i32;
    let fade = |t: f32| t * t * t * (t * (t * 6.0 - 15.0) + 10.0);
    let grad = |hash: i32, x: f32, y: f32| {
        let (u, v) = if hash & 2 == 0 { (x, y) } else { (y, x) };
        (if hash & 1 == 0 { u } else { -u }) + (if hash & 4 == 0 { v } else { -v })
    };
    let (xi, yi) = (x.floor() as i32, y.floor() as i32);
    let (xf, yf) = (x - x.floor(), y - y.floor());
    let (u, v) = (fade(xf), fade(yf));
    let aa = p(p(xi) + yi);
    let ab = p(p(xi) + yi + 1);
    let ba = p(p(xi + 1) + yi);
    let bb = p(p(xi + 1) + yi + 1);
    let lerp = |a: f32, b: f32, t: f32| a + (b - a) * t;
    let x1 = lerp(grad(aa, xf, yf), grad(ba, xf - 1.0, yf), u);
    let x2 = lerp(grad(ab, xf, yf - 1.0), grad(bb, xf - 1.0, yf - 1.0), u);
    ((lerp(x1, x2, v) * 0.5) + 0.5).clamp(0.0, 1.0)
}
