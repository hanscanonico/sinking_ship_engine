//! The drawn sea's face on the CPU: the sum of the waves of the ocean's first cascade
//! (`shoal_render::OceanSettings::waves`), copied in by the client, so what floats on it rides
//! the waves as they are drawn. Engine-free: the client turns the renderer's waves into
//! `Wave`s; nothing here reaches the sim.
//!
//! The ocean sums three cascades of waves by FFT on the GPU (ADR 0033). The first, every wave
//! longer than about 6 m, is a few hundred plane waves at most, and these are they: here and on
//! the GPU the same waves, so the two agree on them to float rounding (and the half floats the
//! GPU keeps them in, a millimetre or so). The two shorter cascades, the chop and the ripples,
//! are not summed here: the face found misses them by about 4.7 cm rms by default
//! (`shoal_render::ocean_spectrum::Spectrum::unshared_rms`), waves shorter than most pieces
//! that float on them.
//!
//! A choppy wave moves the surface sideways as well as up (as a Gerstner wave does), so the
//! face over a world point is the one whose resting point was shifted onto it: found here by
//! `SHIFTS` rounds of taking the shift back off (the shift is under the wave's own length, so a
//! round or two lands it within millimetres), each round by the `SHIFT_WAVES` largest waves
//! (the rest shift it a centimetre or two, a few millimetres of height). The shader reads each
//! cascade at the mip as wide as the grid's cell round the eye and fades them all far off;
//! `Swell::shares` gives the same shares for a point seen from an eye, so a piece far from the
//! eye rides only the waves drawn there.

use glam::Vec2;

/// The most waves the ocean's first cascade holds (`shoal_render::ocean::MAX_WAVES`).
pub const MAX_WAVES: usize = 160;

/// Rounds of taking the sideways shift back off a point to find the face over it.
pub const SHIFTS: usize = 2;

/// How many of the largest waves the shift is taken back off by (the waves are listed largest
/// first).
pub const SHIFT_WAVES: usize = 40;

/// One wave as the shader sums it: the way it runs (world x, z, unit), its wave number and
/// angular frequency, its height, how sharp its crests are (0…1) and its phase.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Wave {
    pub dir: Vec2,
    pub k: f32,
    pub omega: f32,
    pub amplitude: f32,
    pub steepness: f32,
    pub phase: f32,
}

/// The sea's face where a point lies: its height, and how fast the water there moves
/// sideways (world x, z, m/s).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Face {
    pub height: f32,
    pub flow: Vec2,
}

/// The waves drawn (largest first, as the ocean lists them), the sea's mean height, the way
/// the wind blows toward (world x, z, unit), and the distances from the eye between which
/// every wave fades out.
#[derive(Clone, Debug, PartialEq)]
pub struct Swell {
    pub level: f32,
    pub wind: Vec2,
    pub waves: Vec<Wave>,
    pub fade_start: f32,
    pub fade_end: f32,
}

impl Default for Swell {
    fn default() -> Self {
        Swell::flat(0.0)
    }
}

impl Swell {
    /// A sea with no waves at a height, the wind along world x.
    pub fn flat(level: f32) -> Swell {
        Swell {
            level,
            wind: Vec2::X,
            waves: Vec::new(),
            fade_start: f32::MAX,
            fade_end: f32::MAX,
        }
    }

    /// The share each wave is drawn at round a point so far from the eye: the shader's fade
    /// with distance times what its mip leaves of the wave there (about a box as wide as the
    /// grid's cell, which keeps `sin(πx)/(πx)` of a wave `1/x` cells long and nothing of one
    /// shorter than a cell). Whole with no eye.
    pub fn shares(&self, distance: Option<f32>) -> [f32; MAX_WAVES] {
        let mut shares = [1.0; MAX_WAVES];
        let Some(distance) = distance else {
            return shares;
        };

        let fade = 1.0 - smoothstep(self.fade_start, self.fade_end, distance);
        // The ocean's polar grid's cells grow about 3.5% of their distance.
        let foot = 0.04 * distance + 0.1;
        for (share, wave) in shares.iter_mut().zip(&self.waves) {
            *share = fade * box_filter(foot * wave.k / std::f32::consts::TAU);
        }

        shares
    }

    /// The face over a world point (x, z) at a time of the sea's clock, each wave at its share.
    pub fn face(&self, xz: Vec2, t: f32, shares: &[f32; MAX_WAVES]) -> Face {
        let mut rest = xz;
        for _ in 0..SHIFTS {
            let mut shift = Vec2::ZERO;
            for (wave, &share) in self.waves.iter().zip(shares).take(SHIFT_WAVES) {
                if share > 0.0 {
                    let a = wave.amplitude * share;
                    shift += wave.dir * (wave.steepness * a * sin_cos(theta(wave, rest, t)).1);
                }
            }
            rest = xz - shift;
        }

        let mut height = self.level;
        let mut flow = Vec2::ZERO;
        for (wave, &share) in self.waves.iter().zip(shares) {
            if share > 0.0 {
                let a = wave.amplitude * share;
                let s = sin_cos(theta(wave, rest, t)).0;
                height += a * s;
                flow += wave.dir * (wave.steepness * a * wave.omega * s);
            }
        }

        Face { height, flow }
    }

    /// The face's height over a world point at a time, every wave whole.
    pub fn height(&self, xz: Vec2, t: f32) -> f32 {
        self.face(xz, t, &[1.0; MAX_WAVES]).height
    }
}

fn theta(wave: &Wave, xz: Vec2, t: f32) -> f32 {
    wave.k * wave.dir.dot(xz) - wave.omega * t + wave.phase
}

/// What a box `x` wavelengths wide leaves of a wave: `sin(πx)/(πx)`, nothing past one.
fn box_filter(x: f32) -> f32 {
    if x >= 1.0 {
        return 0.0;
    }
    if x < 1e-4 {
        return 1.0;
    }

    let p = std::f32::consts::PI * x;
    sin_cos(p).0 / p
}

/// The sine and cosine of `x`, to about 1e-7 past the rounding of `x` itself: the angle taken
/// to within π/4 of a quarter turn in double precision, then a short series. Several times
/// quicker than `f32::sin_cos`, which counts here: every piece afloat sums every wave at four
/// corners, twice a frame.
fn sin_cos(x: f32) -> (f32, f32) {
    let q = (x as f64 * std::f64::consts::FRAC_2_PI).round();
    let r = (x as f64 - q * std::f64::consts::FRAC_PI_2) as f32;
    let r2 = r * r;
    let s =
        r * (1.0 + r2 * (-1.0 / 6.0 + r2 * (1.0 / 120.0 + r2 * (-1.0 / 5040.0 + r2 / 362_880.0))));
    let c = 1.0 + r2 * (-0.5 + r2 * (1.0 / 24.0 + r2 * (-1.0 / 720.0 + r2 / 40_320.0)));
    match (q as i64).rem_euclid(4) {
        0 => (s, c),
        1 => (c, -s),
        2 => (-s, -c),
        _ => (-c, s),
    }
}

/// WGSL's `smoothstep`.
fn smoothstep(from: f32, to: f32, x: f32) -> f32 {
    if to <= from {
        return if x < from { 0.0 } else { 1.0 };
    }

    let t = ((x - from) / (to - from)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn one_wave(steepness: f32) -> Swell {
        let k = std::f32::consts::TAU / 40.0;
        Swell {
            waves: vec![Wave {
                dir: Vec2::X,
                k,
                omega: (9.81 * k).sqrt(),
                amplitude: 0.5,
                steepness,
                phase: 0.0,
            }],
            ..Swell::flat(0.2)
        }
    }

    #[test]
    fn a_flat_sea_lies_at_its_level() {
        let sea = Swell::flat(-0.3);
        assert_eq!(sea.height(Vec2::new(12.0, -4.0), 7.0), -0.3);
        assert_eq!(
            sea.face(Vec2::ZERO, 1.0, &[1.0; MAX_WAVES]).flow,
            Vec2::ZERO
        );
    }

    #[test]
    fn with_no_shift_the_face_is_the_sum_of_sines() {
        let sea = one_wave(0.0);
        let wave = sea.waves[0];
        let at = Vec2::new(7.0, 3.0);
        let expected = 0.2 + 0.5 * (wave.k * 7.0 - wave.omega * 2.0).sin();
        assert!((sea.height(at, 2.0) - expected).abs() < 1e-5);
    }

    #[test]
    fn the_face_found_is_the_shifted_one() {
        // A drawn point: rest at x0, shifted sideways by the wave, raised by it.
        let sea = one_wave(0.8);
        let wave = sea.waves[0];
        let t = 3.0;
        for step in 0..20 {
            let x0 = step as f32 * 2.0;
            let th = wave.k * x0 - wave.omega * t;
            let drawn_x = x0 + wave.steepness * wave.amplitude * th.cos();
            let drawn_y = 0.2 + wave.amplitude * th.sin();
            let found = sea.height(Vec2::new(drawn_x, 0.0), t);
            assert!((found - drawn_y).abs() < 0.01, "{found} against {drawn_y}");
        }
    }

    #[test]
    fn far_off_short_waves_are_dropped_and_long_ones_kept() {
        let mut sea = one_wave(0.0);
        let mut short = sea.waves[0];
        short.k = std::f32::consts::TAU / 1.5;
        sea.waves.push(short);
        sea.fade_start = 400.0;
        sea.fade_end = 2500.0;
        let near = sea.shares(Some(1.0));
        let far = sea.shares(Some(60.0));
        assert!(near[0] > 0.999);
        assert!(near[1] > 0.98, "a short wave drawn by the eye");
        assert!(far[0] > 0.98, "the swell drawn far off");
        assert_eq!(far[1], 0.0, "a short wave not");
        assert!(sea.shares(Some(3000.0))[0] == 0.0, "nothing past the fade");
    }

    #[test]
    fn the_quick_sine_is_the_sine() {
        for i in -2000..2000 {
            let x = i as f32 * 0.731;
            let (s, c) = sin_cos(x);
            assert!((s - x.sin()).abs() < 2e-6, "sin {x}");
            assert!((c - x.cos()).abs() < 2e-6, "cos {x}");
        }
        assert_eq!(box_filter(0.0), 1.0);
        assert_eq!(box_filter(1.0), 0.0);
        assert!((box_filter(0.5) - 2.0 / std::f32::consts::PI).abs() < 1e-6);
    }
}
