//! The drawn sea's face on the CPU: the ocean's largest waves (ADR 0033; ~5 cm rms off).

use glam::Vec2;
use std::f64::consts::{FRAC_1_PI, FRAC_PI_2, PI};

/// `shoal_render::MAX_WAVES`.
pub const MAX_WAVES: usize = 640;

/// Waves summed at once.
const LANES: usize = 8;

/// Rounds of taking the choppy waves' sideways shift back off a point to find the face over it.
pub(crate) const SHIFTS: usize = 2;

/// The largest waves the shift is taken back off by (they are listed largest first).
pub(crate) const SHIFT_WAVES: usize = 40;

/// As the shader sums it: `dir` world x, z, unit; `steepness` 0…1.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Wave {
    pub dir: Vec2,
    pub k: f32,
    pub omega: f32,
    pub amplitude: f32,
    pub steepness: f32,
    pub phase: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Face {
    pub height: f32,
    /// World x, z, m/s.
    pub flow: Vec2,
}

/// `waves` largest first, as the ocean lists them; `wind` the way it blows toward.
#[derive(Clone, Debug, PartialEq)]
pub struct Swell {
    pub level: f32,
    pub wind: Vec2,
    pub waves: Vec<Wave>,
    /// The whole sea's, as it goes by her: world x, z, m/s.
    pub going: Vec2,
    pub fade_start: f32,
    pub fade_end: f32,
}

impl Default for Swell {
    fn default() -> Self {
        Swell::flat(0.0)
    }
}

impl Swell {
    pub fn flat(level: f32) -> Swell {
        Swell {
            level,
            wind: Vec2::X,
            waves: Vec::new(),
            going: Vec2::ZERO,
            fade_start: f32::MAX,
            fade_end: f32::MAX,
        }
    }

    /// The shader's fade times what its mip leaves of each wave (`box_filter`); whole with no eye.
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

    /// Where the water now over `xz` rests, its orbit's sideways shift taken back off.
    fn rest(&self, xz: Vec2, t: f32, shares: &[f32; MAX_WAVES]) -> Vec2 {
        let mut rest = xz;
        for _ in 0..SHIFTS {
            let mut shift = Vec2::ZERO;
            for (wave, &share) in self.waves.iter().zip(shares).take(SHIFT_WAVES) {
                if share > 0.0 {
                    let a = wave.amplitude * share;
                    let cosine = sin(theta(wave, rest, t) as f64 + FRAC_PI_2);
                    shift += wave.dir * (wave.steepness * a * cosine);
                }
            }
            rest = xz - shift;
        }
        rest
    }

    pub fn face(&self, xz: Vec2, t: f32, shares: &[f32; MAX_WAVES]) -> Face {
        let rest = self.rest(xz, t, shares);
        let mut sums = [[0.0; LANES]; 3];
        let (eights, last) = self.waves.as_chunks::<LANES>();
        let (shares, last_shares) = shares[..self.waves.len()].as_chunks::<LANES>();
        for (waves, shares) in eights.iter().zip(shares) {
            if shares.iter().any(|&share| share > 0.0) {
                add(&mut sums, waves, shares, rest, t);
            }
        }
        for (wave, share) in last.iter().zip(last_shares) {
            add(&mut sums, &[*wave], &[*share], rest, t);
        }

        let [height, east, south] = sums.map(|lanes| lanes.iter().sum::<f32>());
        Face {
            height: self.level + height,
            flow: Vec2::new(east, south),
        }
    }

    pub fn height(&self, xz: Vec2, t: f32) -> f32 {
        self.face(xz, t, &[1.0; MAX_WAVES]).height
    }

    /// With the sea's `fine` waves on it, which only what is small and near the eye shows.
    pub fn height_with(&self, fine: &[Wave], xz: Vec2, t: f32) -> f32 {
        let rest = self.rest(xz, t, &[1.0; MAX_WAVES]);
        let stands = |wave: &Wave| wave.amplitude * sin(theta(wave, rest, t) as f64);
        self.height(xz, t) + fine.iter().map(stands).sum::<f32>()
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
    sin(p as f64) / p
}

/// Height, and flow along world x and z, a lane a wave so that the processor sums many at once.
#[inline(always)]
fn add<const N: usize>(
    sums: &mut [[f32; LANES]; 3],
    waves: &[Wave; N],
    shares: &[f32; N],
    rest: Vec2,
    t: f32,
) {
    for i in 0..N {
        let wave = &waves[i];
        let stands = wave.amplitude * shares[i] * sin(theta(wave, rest, t) as f64);
        let flows = wave.steepness * wave.omega * stands;
        sums[0][i] += stands;
        sums[1][i] += wave.dir.x * flows;
        sums[2][i] += wave.dir.y * flows;
    }
}

/// To about 1e-7, and with no branch: `f32::sin` takes one at a time.
#[inline(always)]
fn sin(x: f64) -> f32 {
    // Added and taken off again it leaves the nearest whole number, odd or even by its last bit.
    const WHOLE: f64 = 6_755_399_441_055_744.0;
    let halves = x * FRAC_1_PI + WHOLE;
    let r = (x - (halves - WHOLE) * PI) as f32;
    let r2 = r * r;
    let by = 1.0 / 362_880.0 - r2 / 39_916_800.0;
    let s = r * (1.0 + r2 * (-1.0 / 6.0 + r2 * (1.0 / 120.0 + r2 * (-1.0 / 5040.0 + r2 * by))));
    f32::from_bits(s.to_bits() ^ ((halves.to_bits() as u32) << 31))
}

/// WGSL's `smoothstep`.
fn smoothstep(from: f32, to: f32, x: f32) -> f32 {
    if to <= from {
        return if x < from { 0.0 } else { 1.0 };
    }

    crate::maths::smoothstep(from, to, x)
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
                omega: (crate::maths::GRAVITY * k).sqrt(),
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
    fn many_waves_are_summed_as_one_by_one() {
        let wave = |i: usize| Wave {
            dir: Vec2::from_angle(i as f32 * 0.7),
            k: 0.1 + 0.13 * i as f32,
            omega: 1.0 + 0.2 * i as f32,
            amplitude: 0.2 / (1 + i) as f32,
            steepness: 0.0,
            phase: i as f32,
        };
        let mut shares = [1.0; MAX_WAVES];
        shares[3] = 0.0;
        shares[20] = 0.4;
        let at = Vec2::new(31.0, -12.0);
        for many in [0, 7, 8, 21, 24] {
            let sea = Swell {
                waves: (0..many).map(wave).collect(),
                ..Swell::flat(0.2)
            };
            let stands = |(w, s): (&Wave, &f32)| {
                w.amplitude * s * (w.k * w.dir.dot(at) - w.omega * 5.0 + w.phase).sin()
            };
            let expected = 0.2 + sea.waves.iter().zip(&shares).map(stands).sum::<f32>();
            let found = sea.face(at, 5.0, &shares).height;
            assert!(
                (found - expected).abs() < 1e-5,
                "{many}: {found} against {expected}"
            );
        }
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
            let (s, c) = (sin(x as f64), sin(x as f64 + FRAC_PI_2));
            assert!((s - x.sin()).abs() < 2e-7, "sin {x}");
            assert!((c - x.cos()).abs() < 2e-7, "cos {x}");
        }
        assert_eq!(box_filter(0.0), 1.0);
        assert_eq!(box_filter(1.0), 0.0);
        assert!((box_filter(0.5) - 2.0 / std::f32::consts::PI).abs() < 1e-6);
    }
}
