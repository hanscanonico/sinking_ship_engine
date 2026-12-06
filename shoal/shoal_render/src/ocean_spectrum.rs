//! The sea's spectrum, made on the CPU (ADR 0033): a JONSWAP wind sea with a fetch and a long
//! swell, cut into three cascades of plane waves on square patches, each wave's complex height
//! at rest (`h0`) drawn from a seeded hash. The GPU turns them on with time and sums them by an
//! inverse FFT each frame (`ocean_sim.wgsl`); the CPU sums the first cascade's waves itself
//! (`Spectrum::shared`, a few hundred at most), so what floats rides the sea drawn.
//!
//! Conventions, shared with the shader:
//! - Texel `(x, y)` of a cascade of patch `L` holds the wave of wavevector `2π/L (n, m)`, `n`
//!   and `m` the signed indices (`signed`): 0…N/2−1, then −N/2…−1. The rows and columns at
//!   −N/2 are left empty, so every wave has its opposite in the grid.
//! - The sea is `η(x, t) = Σ_k 2 Re(h0(k) e^{i(k·x − ω t)})`, every `k` of every cascade: each
//!   texel one wave running along its `k`, `2|h0|` high (crest over the mean).
//! - Its spectrum at time `t`, the one the FFT sums, is `h(k, t) = h0(k) e^{−iωt} +
//!   conj(h0(−k)) e^{iωt}`; the FFT's output at texel `(x, y)` is the sea at world
//!   `(L x/N, L y/N)`, no scale.
//! - The sideways (choppy) shift is `D = Σ_k 2 Re(λ i k̂ h0 e^{iθ})`: toward each crest, as a
//!   Gerstner wave's (`λ` the choppiness, a Gerstner wave's steepness).
//! - `ω` is rounded to a whole number of turns in `SEA_PERIOD`, so the sea repeats exactly
//!   after it and its phases can be taken from the period's fraction gone, never from a large
//!   time.

use std::f64::consts::{PI, TAU};
use std::sync::{Arc, Mutex};

use glam::Vec2;

/// How many cascades the sea is summed from.
pub const CASCADES: usize = 3;
/// Texels a side of every cascade (the FFT's size).
pub const SIZE: usize = 256;
/// Each cascade's patch, metres a side: the first holds the swell and the wind sea's long
/// waves, the second the chop, the third the ripples. Their ratios are far from whole numbers,
/// so the three tilings never line up.
pub const PATCHES: [f32; CASCADES] = [250.0, 37.0, 5.0];
/// Where a cascade's band ends and the next's begins: this many of the next one's wavenumber
/// steps, so the shortest wave a cascade holds still spans several of its texels.
const BAND_STEPS: f64 = 6.0;
/// Seconds after which the sea repeats: every wave turns a whole number of times in it.
pub const SEA_PERIOD: f64 = 400.0;
/// How many waves the first cascade keeps (its largest, grown by the rest): every one of them
/// the CPU sums too, for what floats.
pub const SHARED_WAVES: usize = 160;
/// Entries of the table of slope variance lost under a wavelength (`slope_table`).
pub const SLOPE_BINS: usize = 32;
/// The longest wavelength in the slope table, metres; each next entry is `1/√2` as long.
pub const SLOPE_LONGEST: f64 = 512.0;

const GRAVITY: f64 = 9.81;
/// Surface tension over density, m³/s²: the ripples' dispersion.
const TENSION: f64 = 7.28e-5;
/// How narrow the swell is in frequency (its standard deviation over its own frequency) and in
/// direction (its spreading exponent).
const SWELL_WIDTH: f64 = 0.06;
const SWELL_SPREAD: f64 = 24.0;
/// The dimensionless fetch past which the wind sea is fully developed.
const DEVELOPED: f64 = 22_000.0;
/// JONSWAP's peak enhancement.
const GAMMA: f64 = 3.3;

/// What makes the sea: everything here is in its waves, nothing else.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SeaState {
    /// The way the wind blows toward (world x, z).
    pub wind_dir: Vec2,
    /// Wind speed ten metres up, m/s.
    pub wind_speed: f32,
    /// How far over open water the wind has blown, metres.
    pub fetch: f32,
    /// The long swell's significant height (four standard deviations), metres.
    pub swell_height: f32,
    /// The long swell's wavelength at its peak, metres.
    pub swell_wavelength: f32,
    /// The way the swell runs, radians off the wind's.
    pub swell_angle: f32,
    pub seed: u32,
}

impl SeaState {
    fn key(&self) -> [u32; 8] {
        [
            self.wind_dir.x.to_bits(),
            self.wind_dir.y.to_bits(),
            self.wind_speed.to_bits(),
            self.fetch.to_bits(),
            self.swell_height.to_bits(),
            self.swell_wavelength.to_bits(),
            self.swell_angle.to_bits(),
            self.seed,
        ]
    }

    fn wind(&self) -> (f64, f64) {
        let w = self.wind_dir.normalize_or(Vec2::X);
        (w.x as f64, w.y as f64)
    }
}

/// One plane wave of the sea, as the CPU sums it (`ocean::Wave` mirrors it): height
/// `amplitude · sin(k dir·x − ω t + phase)`, shifted sideways `steepness · amplitude · dir ·
/// cos(…)`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Component {
    pub dir: Vec2,
    pub k: f32,
    pub omega: f32,
    pub amplitude: f32,
    pub phase: f32,
}

/// One cascade's waves at rest, texel by texel (row-major, `y * SIZE + x`).
#[derive(Clone, Debug, PartialEq)]
pub struct Cascade {
    pub patch: f32,
    /// `h0(k)`, real and imaginary.
    pub h0: Vec<[f32; 2]>,
    /// Turns in `SEA_PERIOD` (`ω = turns · 2π / SEA_PERIOD`); 0 where there is no wave there
    /// or opposite.
    pub turns: Vec<f32>,
}

impl Cascade {
    /// The texel holding `−k` for the one holding `k`.
    pub fn opposite(i: usize) -> usize {
        let (x, y) = (i % SIZE, i / SIZE);
        ((SIZE - y) % SIZE) * SIZE + (SIZE - x) % SIZE
    }

    /// What the GPU reads for each texel: `h0(k)` and `conj(h0(−k))` (x, y, z, w), then the
    /// turns (x).
    pub fn gpu_texels(&self) -> Vec<[f32; 8]> {
        (0..SIZE * SIZE)
            .map(|i| {
                let a = self.h0[i];
                let b = self.h0[Self::opposite(i)];
                [a[0], a[1], b[0], -b[1], self.turns[i], 0.0, 0.0, 0.0]
            })
            .collect()
    }
}

/// The whole sea at rest: its cascades, and what follows from them.
#[derive(Clone, Debug, PartialEq)]
pub struct Spectrum {
    pub cascades: Vec<Cascade>,
    /// The first cascade's largest waves, largest first, `SHARED_WAVES` of them at most.
    pub shared: Vec<Component>,
    /// Entry `j`: the variance of the slopes (both ways summed) of every wave shorter than
    /// `SLOPE_LONGEST / √2^j`.
    pub slope_table: [f32; SLOPE_BINS],
    /// Significant height of the whole sea (four standard deviations), metres.
    pub significant_height: f32,
    /// Standard deviation of what the shared waves leave out: the first cascade's rest and
    /// the other cascades, metres (`shared_error`).
    pub unshared_rms: f32,
}

/// Index along a side as a signed wavenumber step: 0…N/2−1, then −N/2…−1.
pub fn signed(i: usize) -> i32 {
    if i < SIZE / 2 {
        i as i32
    } else {
        i as i32 - SIZE as i32
    }
}

/// Angular frequency of a wave of wavenumber `k` (deep water, with surface tension).
pub fn dispersion(k: f64) -> f64 {
    (GRAVITY * k + TENSION * k * k * k).sqrt()
}

/// `ω` rounded to whole turns in `SEA_PERIOD` (at least one).
pub fn turns_of(k: f64) -> f64 {
    (dispersion(k) * SEA_PERIOD / TAU).round().max(1.0)
}

/// The wavenumbers cascade `c` holds: from its low bound to below its high one.
pub fn band(c: usize) -> (f64, f64) {
    let edge = |c: usize| BAND_STEPS * TAU / PATCHES[c] as f64;
    let lo = if c == 0 { 0.0 } else { edge(c) };
    let hi = if c + 1 < CASCADES {
        edge(c + 1)
    } else {
        f64::INFINITY
    };
    (lo, hi)
}

/// A fixed hash of a seed and a lattice point to two numbers in (0, 1].
fn hash2(seed: u32, c: u32, n: i32, m: i32) -> (f64, f64) {
    let mix = |mut x: u32| {
        x ^= x >> 16;
        x = x.wrapping_mul(0x7feb_352d);
        x ^= x >> 15;
        x = x.wrapping_mul(0x846c_a68b);
        x ^= x >> 16;
        x
    };
    let base = seed.wrapping_mul(0x9e37_79b9)
        ^ c.wrapping_mul(0x85eb_ca6b)
        ^ (n as u32).wrapping_mul(0x8da6_b343)
        ^ (m as u32).wrapping_mul(0xd816_3841);
    let a = mix(base);
    let b = mix(a ^ 0x68e3_1da4);
    let unit = |x: u32| ((x >> 8) as f64 + 1.0) / 16_777_216.0;
    (unit(a), unit(b))
}

/// ln Γ(x) for x > 0 (Lanczos, g = 7).
fn ln_gamma(x: f64) -> f64 {
    const C: [f64; 9] = [
        0.999_999_999_999_809_9,
        676.520_368_121_885_1,
        -1_259.139_216_722_402_8,
        771.323_428_777_653_1,
        -176.615_029_162_140_6,
        12.507_343_278_686_905,
        -0.138_571_095_265_720_12,
        9.984_369_578_019_572e-6,
        1.505_632_735_149_311_6e-7,
    ];
    if x < 0.5 {
        return (PI / (PI * x).sin()).ln() - ln_gamma(1.0 - x);
    }
    let x = x - 1.0;
    let mut a = C[0];
    let t = x + 7.5;
    for (i, c) in C.iter().enumerate().skip(1) {
        a += c / (x + i as f64);
    }
    0.5 * TAU.ln() + (x + 0.5) * t.ln() - t + a.ln()
}

/// The spreading `cos^{2s}(θ/2)`, normalized over the circle.
pub fn spreading(theta: f64, s: f64) -> f64 {
    let ln_q = 2.0 * s * 2f64.ln() + 2.0 * ln_gamma(s + 1.0) - TAU.ln() - ln_gamma(2.0 * s + 1.0);
    (ln_q + 2.0 * s * (theta * 0.5).cos().abs().max(1e-300).ln()).exp()
}

/// The wind sea's peak frequency and JONSWAP's alpha for a wind and a fetch.
fn wind_peak(u: f64, fetch: f64) -> (f64, f64) {
    let x = (GRAVITY * fetch / (u * u)).clamp(1.0, DEVELOPED);
    let alpha = 0.076 * x.powf(-0.22);
    let wp = 22.0 * (GRAVITY / u) * x.powf(-1.0 / 3.0);
    (wp, alpha)
}

/// The JONSWAP frequency spectrum, m²·s.
fn jonswap(w: f64, wp: f64, alpha: f64) -> f64 {
    if w <= 0.0 {
        return 0.0;
    }
    let sigma = if w <= wp { 0.07 } else { 0.09 };
    let r = (-(w - wp) * (w - wp) / (2.0 * sigma * sigma * wp * wp)).exp();
    alpha * GRAVITY * GRAVITY / w.powi(5) * (-1.25 * (wp / w).powi(4)).exp() * GAMMA.powf(r)
}

/// Hasselmann's spreading exponent for a frequency, capped.
fn wind_spread(w: f64, wp: f64, u: f64) -> f64 {
    let f = w / wp;
    let s = if f <= 1.05 {
        6.97 * f.powf(4.06)
    } else {
        let mu = -2.33 - 1.45 * (u * wp / GRAVITY - 1.17);
        9.77 * f.powf(mu)
    };
    s.clamp(1.0, 40.0)
}

/// The directional wavenumber spectrum at `k` (world x, z), m⁴: the variance of a texel's wave
/// is this times the texel's area in wavenumbers.
pub fn density(state: &SeaState, kx: f64, kz: f64) -> f64 {
    let k = (kx * kx + kz * kz).sqrt();
    if k <= 0.0 {
        return 0.0;
    }
    let w = dispersion(k);
    let dw_dk = (GRAVITY + 3.0 * TENSION * k * k) / (2.0 * w);
    let heading = kz.atan2(kx);
    let (wx, wz) = state.wind();
    let wind_heading = wz.atan2(wx);

    let u = (state.wind_speed as f64).max(0.5);
    let (wp, alpha) = wind_peak(u, (state.fetch as f64).max(1.0));
    let mut s = jonswap(w, wp, alpha) * spreading(heading - wind_heading, wind_spread(w, wp, u));

    let hs = state.swell_height as f64;
    if hs > 0.0 && state.swell_wavelength > 0.0 {
        let ws = dispersion(TAU / state.swell_wavelength as f64);
        let sd = SWELL_WIDTH * ws;
        let sw =
            hs * hs / 16.0 / (sd * TAU.sqrt()) * (-(w - ws) * (w - ws) / (2.0 * sd * sd)).exp();
        let swell_heading = wind_heading + state.swell_angle as f64;
        s += sw * spreading(heading - swell_heading, SWELL_SPREAD);
    }
    s * dw_dk / k
}

/// A wave drawn at a lattice point of a cascade, before it is kept or folded into another.
struct Drawn {
    i: usize,
    kx: f64,
    kz: f64,
    re: f64,
    im: f64,
}

impl Drawn {
    fn var(&self) -> f64 {
        2.0 * (self.re * self.re + self.im * self.im)
    }
}

/// Makes the sea for a state: the same state always gives the same sea, to the bit.
///
/// The first cascade is sparse: of its lattice's waves only the `SHARED_WAVES` largest are
/// kept, each grown by the variance of the waves nearest to it in wavevector that are not
/// (their heights' variance is kept, and nearly their spectrum's shape). Those are the waves
/// the CPU sums too, so the CPU and the GPU agree on every wave longer than the first band's
/// end (about 6 m); what the CPU leaves out is the other two cascades (`unshared_rms`).
pub fn build(state: &SeaState) -> Spectrum {
    let mut cascades = Vec::with_capacity(CASCADES);
    let mut all: Vec<(f64, f64)> = Vec::new(); // (k, variance) of every wave kept
    let mut shared = Vec::new();
    let mut unshared = 0.0f64;
    for (c, &patch) in PATCHES.iter().enumerate() {
        let step = TAU / patch as f64;
        let (lo, hi) = band(c);
        let mut drawn = Vec::new();
        for y in 0..SIZE {
            let m = signed(y);
            for x in 0..SIZE {
                let n = signed(x);
                if n == -(SIZE as i32) / 2 || m == -(SIZE as i32) / 2 || (n == 0 && m == 0) {
                    continue;
                }
                let (kx, kz) = (n as f64 * step, m as f64 * step);
                let k = (kx * kx + kz * kz).sqrt();
                if k < lo || k >= hi {
                    continue;
                }
                let var = density(state, kx, kz) * step * step;
                if var <= 0.0 {
                    continue;
                }
                // A complex Gaussian of unit variance (Box–Muller), scaled so the wave's own
                // variance, 2|h0|², is the spectrum's over the texel.
                let (u1, u2) = hash2(state.seed, c as u32, n, m);
                let r = (-2.0 * u1.ln()).sqrt() * std::f64::consts::FRAC_1_SQRT_2;
                let scale = (var * 0.5).sqrt();
                drawn.push(Drawn {
                    i: y * SIZE + x,
                    kx,
                    kz,
                    re: r * (TAU * u2).cos() * scale,
                    im: r * (TAU * u2).sin() * scale,
                });
            }
        }
        if c == 0 {
            drawn = keep_largest(drawn, SHARED_WAVES);
        }
        let mut h0 = vec![[0.0f32; 2]; SIZE * SIZE];
        let mut turns = vec![0.0f32; SIZE * SIZE];
        for d in &drawn {
            let k = d.kx.hypot(d.kz);
            let tn = turns_of(k);
            h0[d.i] = [d.re as f32, d.im as f32];
            // Its opposite turns as fast: the texel there carries it as `conj(h0(−k))`.
            turns[d.i] = tn as f32;
            turns[Cascade::opposite(d.i)] = tn as f32;
            let (re, im) = (d.re as f32 as f64, d.im as f32 as f64);
            let var = 2.0 * (re * re + im * im);
            all.push((k, var));
            if c == 0 {
                shared.push(Component {
                    dir: Vec2::new((d.kx / k) as f32, (d.kz / k) as f32),
                    k: k as f32,
                    omega: (tn * TAU / SEA_PERIOD) as f32,
                    amplitude: (2.0 * (re * re + im * im).sqrt()) as f32,
                    phase: (im.atan2(re) + 0.5 * PI).rem_euclid(TAU) as f32,
                });
            } else {
                unshared += var;
            }
        }
        cascades.push(Cascade { patch, h0, turns });
    }
    // The largest first; a tie to the wave's place, so the order never depends on the sort.
    shared.sort_by(|a, b| {
        b.amplitude
            .total_cmp(&a.amplitude)
            .then(a.k.total_cmp(&b.k))
            .then(a.dir.x.total_cmp(&b.dir.x))
    });

    let total: f64 = all.iter().map(|a| a.1).sum();
    let mut slope_table = [0.0f32; SLOPE_BINS];
    for (j, entry) in slope_table.iter_mut().enumerate() {
        let lambda = SLOPE_LONGEST * 0.5f64.powf(j as f64 * 0.5);
        *entry = all
            .iter()
            .filter(|a| TAU / a.0 < lambda)
            .map(|a| a.0 * a.0 * a.1)
            .sum::<f64>() as f32;
    }
    Spectrum {
        cascades,
        shared,
        slope_table,
        significant_height: (4.0 * total.sqrt()) as f32,
        unshared_rms: unshared.sqrt() as f32,
    }
}

/// The `count` largest of a cascade's waves, each grown by the variance of the others nearest
/// to it in wavevector (its phase kept).
fn keep_largest(mut drawn: Vec<Drawn>, count: usize) -> Vec<Drawn> {
    drawn.sort_by(|a, b| b.var().total_cmp(&a.var()).then(a.i.cmp(&b.i)));
    let rest = drawn.split_off(count.min(drawn.len()));
    let mut gained = vec![0.0f64; drawn.len()];
    for r in &rest {
        let nearest = drawn
            .iter()
            .enumerate()
            .min_by(|(_, a), (_, b)| {
                let da = (a.kx - r.kx).powi(2) + (a.kz - r.kz).powi(2);
                let db = (b.kx - r.kx).powi(2) + (b.kz - r.kz).powi(2);
                da.total_cmp(&db)
            })
            .map(|(j, _)| j);
        if let Some(j) = nearest {
            gained[j] += r.var();
        }
    }
    for (d, g) in drawn.iter_mut().zip(gained) {
        let grow = ((d.var() + g) / d.var()).sqrt();
        d.re *= grow;
        d.im *= grow;
    }
    drawn
}

type Cached = Option<([u32; 8], Arc<Spectrum>)>;
static LAST: Mutex<Cached> = Mutex::new(None);

/// The sea for a state, made once and kept while the state stays the same: the client asks
/// for its waves every frame.
pub fn spectrum(state: &SeaState) -> Arc<Spectrum> {
    let key = state.key();
    let mut last = LAST.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((k, s)) = last.as_ref() {
        if *k == key {
            return s.clone();
        }
    }
    let s = Arc::new(build(state));
    *last = Some((key, s.clone()));
    s
}

/// The phase a wave of `turns` has gone through at `cycle` (the fraction of `SEA_PERIOD`
/// gone), radians: as the shader takes it.
pub fn phase_at(turns: f32, cycle: f32) -> f32 {
    std::f32::consts::TAU * (turns * cycle).fract()
}

/// The fraction of `SEA_PERIOD` gone at a time of the sea's clock, taken in double precision.
pub fn cycle_of(time: f32) -> f32 {
    (time as f64 / SEA_PERIOD).rem_euclid(1.0) as f32
}

/// A texel's spectrum at a phase, as `ocean_sim.wgsl`'s `spectrum` takes it:
/// `h0 e^{−iφ} + conj(h0(−k)) e^{iφ}`.
pub fn evolve(texel: &[f32; 8], cycle: f32) -> [f32; 2] {
    let p = phase_at(texel[4], cycle);
    let (s, c) = p.sin_cos();
    [
        texel[0] * c + texel[1] * s + texel[2] * c - texel[3] * s,
        texel[1] * c - texel[0] * s + texel[3] * c + texel[2] * s,
    ]
}

/// The inverse DFT (`Σ_n a_n e^{+2πi nm/N}`, no scale) of a row in place, step by step as each
/// workgroup of `ocean_sim.wgsl`'s `fft` takes it: the row laid in bit-reversed order, then
/// `log2 N` rounds of butterflies, every output of a round from the last round's values.
pub fn fft_like_shader(row: &mut [[f32; 2]]) {
    let n = row.len();
    let bits = n.trailing_zeros();
    let mut sh = vec![[0.0f32; 2]; n];
    for (i, v) in row.iter().enumerate() {
        sh[(i as u32).reverse_bits().wrapping_shr(32 - bits) as usize] = *v;
    }
    let mut half = 1;
    while half < n {
        let block = half * 2;
        let next: Vec<[f32; 2]> = (0..n)
            .map(|i| {
                let j = i & (block - 1);
                let jj = j & (half - 1);
                let base = i - j;
                let a = sh[base + jj];
                let b = sh[base + jj + half];
                let angle = std::f32::consts::TAU * jj as f32 / block as f32;
                let (s, c) = angle.sin_cos();
                let wb = [b[0] * c - b[1] * s, b[0] * s + b[1] * c];
                if j < half {
                    [a[0] + wb[0], a[1] + wb[1]]
                } else {
                    [a[0] - wb[0], a[1] - wb[1]]
                }
            })
            .collect();
        sh = next;
        half = block;
    }
    row.copy_from_slice(&sh);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn state() -> SeaState {
        SeaState {
            wind_dir: Vec2::new(1.0, 0.35),
            wind_speed: 6.5,
            fetch: 80_000.0,
            swell_height: 0.5,
            swell_wavelength: 120.0,
            swell_angle: 0.4,
            seed: 7,
        }
    }

    #[test]
    fn the_same_state_makes_the_same_sea() {
        let a = build(&state());
        let b = build(&state());
        assert_eq!(a, b);
        let other = build(&SeaState { seed: 8, ..state() });
        assert_ne!(a.cascades[0].h0, other.cascades[0].h0);
        // Its height is the spectrum's, not the seed's (within the scatter of its draws).
        let ratio = a.significant_height / other.significant_height;
        assert!((0.85..1.15).contains(&ratio), "{ratio}");
        assert!(Arc::ptr_eq(&spectrum(&state()), &spectrum(&state())));
    }

    #[test]
    fn spreading_covers_the_circle_once() {
        for s in [1.0, 2.5, 8.0, 24.0, 40.0] {
            let steps = 20_000;
            let sum: f64 = (0..steps)
                .map(|i| spreading(-PI + TAU * (i as f64 + 0.5) / steps as f64, s))
                .sum::<f64>()
                * TAU
                / steps as f64;
            assert!((sum - 1.0).abs() < 1e-3, "s {s}: {sum}");
        }
    }

    #[test]
    fn a_calm_to_moderate_sea() {
        let s = build(&state());
        // About Beaufort 3–4 with a low swell: under a metre and a half, over half a metre.
        assert!(
            (0.5..1.5).contains(&s.significant_height),
            "Hs {}",
            s.significant_height
        );
        // The bands meet and do not overlap: each wave in one cascade only.
        for c in 1..CASCADES {
            assert_eq!(band(c - 1).1, band(c).0);
        }
        // Every cascade has waves, and every wave its opposite slot in the grid.
        for c in &s.cascades {
            assert!(c.h0.iter().any(|h| h[0] != 0.0));
            for i in 0..SIZE * SIZE {
                assert_eq!(Cascade::opposite(Cascade::opposite(i)), i);
            }
        }
        assert_eq!(s.shared.len(), SHARED_WAVES);
        assert!(s
            .shared
            .windows(2)
            .all(|w| w[0].amplitude >= w[1].amplitude));
        // The slope table grows toward long waves and holds every wave at its head.
        assert!(s.slope_table.windows(2).all(|w| w[0] >= w[1]));
        assert!(s.slope_table[SLOPE_BINS - 1] >= 0.0);
    }

    /// The naive inverse DFT, in double precision.
    fn dft(a: &[[f32; 2]]) -> Vec<[f64; 2]> {
        let n = a.len();
        (0..n)
            .map(|m| {
                let mut s = [0.0f64; 2];
                for (k, v) in a.iter().enumerate() {
                    let t = TAU * (k * m) as f64 / n as f64;
                    s[0] += v[0] as f64 * t.cos() - v[1] as f64 * t.sin();
                    s[1] += v[0] as f64 * t.sin() + v[1] as f64 * t.cos();
                }
                s
            })
            .collect()
    }

    #[test]
    fn the_shaders_fft_is_the_inverse_dft() {
        for n in [8usize, 64, SIZE] {
            let row: Vec<[f32; 2]> = (0..n)
                .map(|i| {
                    let (a, b) = hash2(3, 0, i as i32, n as i32);
                    [(a - 0.5) as f32, (b - 0.5) as f32]
                })
                .collect();
            let mut fast = row.clone();
            fft_like_shader(&mut fast);
            for (f, d) in fast.iter().zip(dft(&row)) {
                assert!((f[0] as f64 - d[0]).abs() < 1e-4, "{n}: {f:?} {d:?}");
                assert!((f[1] as f64 - d[1]).abs() < 1e-4, "{n}: {f:?} {d:?}");
            }
        }
    }

    /// Cascade 0's height over its whole patch at a cycle, summed by the shader's steps: the
    /// spectrum turned on, then the FFT along rows and along columns.
    fn heights_by_fft(s: &Spectrum, cycle: f32) -> Vec<f32> {
        let texels = s.cascades[0].gpu_texels();
        let mut grid: Vec<[f32; 2]> = texels.iter().map(|t| evolve(t, cycle)).collect();
        for y in 0..SIZE {
            fft_like_shader(&mut grid[y * SIZE..(y + 1) * SIZE]);
        }
        let mut col = vec![[0.0f32; 2]; SIZE];
        for x in 0..SIZE {
            for y in 0..SIZE {
                col[y] = grid[y * SIZE + x];
            }
            fft_like_shader(&mut col);
            for y in 0..SIZE {
                grid[y * SIZE + x] = col[y];
            }
        }
        grid.iter().map(|v| v[0]).collect()
    }

    /// Every wave of cascade 0 summed straight at a point, at a time.
    fn height_by_sum(s: &Spectrum, p: Vec2, t: f64) -> f64 {
        let c = &s.cascades[0];
        let step = TAU / c.patch as f64;
        let mut h = 0.0;
        for (i, (h0, turns)) in c.h0.iter().zip(&c.turns).enumerate() {
            if *turns == 0.0 {
                continue;
            }
            let (n, m) = (signed(i % SIZE) as f64, signed(i / SIZE) as f64);
            let w = *turns as f64 * TAU / SEA_PERIOD;
            let th = step * (n * p.x as f64 + m * p.y as f64) - w * t;
            h += 2.0 * (h0[0] as f64 * th.cos() - h0[1] as f64 * th.sin());
        }
        h
    }

    #[test]
    fn the_fft_draws_the_sum_of_the_waves_and_the_cpu_shares_them() {
        let s = build(&state());
        let t = 1234.5f32;
        let grid = heights_by_fft(&s, cycle_of(t));
        let patch = s.cascades[0].patch;
        let mut worst = 0.0f64;
        for (i, h) in grid.iter().enumerate().step_by(37) {
            let p = Vec2::new(
                patch * (i % SIZE) as f32 / SIZE as f32,
                patch * (i / SIZE) as f32 / SIZE as f32,
            );
            let direct = height_by_sum(&s, p, t as f64);
            assert!(
                (*h as f64 - direct).abs() < 2e-3,
                "FFT {h} against the sum {direct}"
            );
            // The CPU's sum, as `swell` takes it (sin form, f32): the very waves the FFT sums.
            let shared: f32 = s
                .shared
                .iter()
                .map(|w| w.amplitude * (w.k * w.dir.dot(p) - w.omega * t + w.phase).sin())
                .sum();
            worst = worst.max((shared - h).abs() as f64);
        }
        assert!(
            worst < 5e-3,
            "the CPU's first cascade against the GPU's: {worst} m"
        );
        // What the CPU leaves out, the chop and the ripples, is a few centimetres.
        assert!(
            s.unshared_rms < 0.06,
            "what the CPU leaves out: {} m rms",
            s.unshared_rms
        );
        // The first cascade kept its variance when it was thinned.
        let var0: f64 = s
            .shared
            .iter()
            .map(|w| (w.amplitude as f64).powi(2) * 0.5)
            .sum();
        let total = (s.significant_height as f64 / 4.0).powi(2);
        assert!((var0 + (s.unshared_rms as f64).powi(2) - total).abs() < 1e-6 * total.max(1.0));
    }

    #[test]
    fn the_cpu_and_the_shader_turn_a_wave_alike() {
        // A wave's phase from the period's fraction equals ω t, far into the clock too.
        let s = build(&state());
        for w in s.shared.iter().take(8) {
            for t in [0.0f32, 3.5, 399.0, 4321.25] {
                let turns = (w.omega as f64 * SEA_PERIOD / TAU).round() as f32;
                let a = phase_at(turns, cycle_of(t)) as f64;
                let b = (w.omega as f64 * t as f64).rem_euclid(TAU);
                let d = (a - b).abs().min(TAU - (a - b).abs());
                assert!(d < 2e-3, "{a} against {b}");
            }
        }
    }

    #[test]
    fn the_default_sea() {
        let s = crate::OceanSettings::default().spectrum();
        println!(
            "Hs {:.3} m, unshared {:.4} m rms, slope variance {:.4}, largest wave {:.3} m",
            s.significant_height, s.unshared_rms, s.slope_table[0], s.shared[0].amplitude
        );
        assert!((0.6..1.2).contains(&s.significant_height));
        assert!(s.unshared_rms < 0.06);
        // About Cox and Munk's for a 6 m/s wind (0.003 + 0.00512 U), under the ripples'.
        assert!((0.015..0.04).contains(&s.slope_table[0]));
    }
}
