//! The sea's spectrum on the CPU (ADR 0033): a JONSWAP wind sea and swell, summed by GPU FFT.

use std::f64::consts::{PI, TAU};
use std::sync::{Arc, Mutex};

use glam::Vec2;

pub const CASCADES: usize = 3;
/// The FFT's size, texels a side.
pub const SIZE: usize = 256;
/// Metres a side; ratios far from whole numbers, so the three tilings never line up.
pub const PATCHES: [f32; CASCADES] = [250.0, 37.0, 5.0];
/// In the next cascade's wavenumber steps, so a cascade's shortest wave spans several texels.
const BAND_STEPS: f64 = 6.0;
/// Seconds; every wave turns a whole number of times in it.
const SEA_PERIOD: f64 = 400.0;
/// The first cascade's largest waves, which the CPU sums too, for what floats.
pub const LARGEST_WAVES: usize = 160;
/// And those drawn from the rest by their steepness: without them no wave was 6 to 16 m long.
pub const CHOP_WAVES: usize = 240;
/// The finer cascades' largest too, where `chop` raises them: what floats lay 11 cm rms off.
const CHOP_RIDDEN: usize = 240;
pub const SHARED_WAVES: usize = LARGEST_WAVES + CHOP_WAVES + CHOP_RIDDEN;
/// The finer cascades' largest, for what floats close to an eye.
const FINE_WAVES: usize = 4800;
pub const SLOPE_BINS: usize = 32;
/// Metres; each next entry is `1/√2` as long.
pub const SLOPE_LONGEST: f64 = 512.0;

const GRAVITY: f64 = 9.81;
/// Surface tension over density, m³/s²: the ripples' dispersion.
const TENSION: f64 = 7.28e-5;
/// The swell's frequency spread over its own frequency; then its spreading exponent.
const SWELL_WIDTH: f64 = 0.06;
const SWELL_SPREAD: f64 = 24.0;
/// The dimensionless fetch past which the wind sea is fully developed.
const DEVELOPED: f64 = 22_000.0;
/// JONSWAP's peak enhancement.
const GAMMA: f64 = 3.3;
/// Parts the draw of the chop's waves from the draw of their heights.
const LOTS: u32 = 0x5bd1_e995;
/// Metres; the length of wave `SeaState::chop` raises most.
const CHOP_LENGTH: f64 = 2.5;
/// Octaves longer and shorter at which it raises by `exp(−½)` of that; by the fourth power shorter.
const CHOP_REACH: (f64, f64) = (1.0, 2.1);

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SeaState {
    /// Toward which the wind blows (world x, z).
    pub wind_dir: Vec2,
    /// Ten metres up, m/s.
    pub wind_speed: f32,
    /// Metres of open water the wind has blown over.
    pub fetch: f32,
    /// Significant height (four standard deviations), metres.
    pub swell_height: f32,
    /// At its peak, metres.
    pub swell_wavelength: f32,
    /// Radians off the wind's.
    pub swell_angle: f32,
    /// `CHOP_WAVES` at most.
    pub chop_waves: u32,
    /// What waves of half a metre to six have over the wind's, in shares of it; 0 is a real sea's.
    pub chop: f32,
    pub seed: u32,
}

impl SeaState {
    fn key(&self) -> [u32; 10] {
        [
            self.wind_dir.x.to_bits(),
            self.wind_dir.y.to_bits(),
            self.wind_speed.to_bits(),
            self.fetch.to_bits(),
            self.swell_height.to_bits(),
            self.swell_wavelength.to_bits(),
            self.swell_angle.to_bits(),
            self.chop_waves,
            self.chop.to_bits(),
            self.seed,
        ]
    }

    fn wind(&self) -> (f64, f64) {
        let w = self.wind_dir.normalize_or(Vec2::X);
        (w.x as f64, w.y as f64)
    }
}

/// Height `amplitude · sin(k dir·x − ω t + phase)`; `ocean::Wave` mirrors it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Component {
    pub dir: Vec2,
    pub k: f32,
    pub omega: f32,
    pub amplitude: f32,
    pub phase: f32,
}

/// Texel (x, y) holds wave `2π/patch · (signed(x), signed(y))`; the −N/2 ones stay empty.
#[derive(Clone, Debug, PartialEq)]
pub struct Cascade {
    pub patch: f32,
    /// `h0(k)`, real and imaginary.
    pub h0: Vec<[f32; 2]>,
    /// Turns in `SEA_PERIOD`; 0 where there is no wave there or opposite.
    pub turns: Vec<f32>,
}

impl Cascade {
    /// The texel holding `−k` for the one holding `k`.
    fn opposite(i: usize) -> usize {
        let (x, y) = (i % SIZE, i / SIZE);
        ((SIZE - y) % SIZE) * SIZE + (SIZE - x) % SIZE
    }

    /// `h0(k)` and `conj(h0(−k))` (x, y, z, w), then the turns (x).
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

#[derive(Clone, Debug, PartialEq)]
pub struct Spectrum {
    pub cascades: Vec<Cascade>,
    /// Largest first, `SHARED_WAVES` at most.
    pub shared: Vec<Component>,
    /// Largest first, `FINE_WAVES` at most.
    pub fine: Vec<Component>,
    /// Entry `j`: slope variance (both ways) of every wave shorter than `SLOPE_LONGEST / √2^j`.
    pub slope_table: [f32; SLOPE_BINS],
    /// Four standard deviations, metres.
    pub significant_height: f32,
    /// Metres; what the shared waves leave out: the first cascade's rest and the others.
    pub unshared_rms: f32,
}

/// 0…N/2−1, then −N/2…−1.
pub fn signed(i: usize) -> i32 {
    if i < SIZE / 2 {
        i as i32
    } else {
        i as i32 - SIZE as i32
    }
}

/// Angular frequency in deep water, with surface tension.
fn dispersion(k: f64) -> f64 {
    (GRAVITY * k + TENSION * k * k * k).sqrt()
}

/// `ω` rounded to whole turns in `SEA_PERIOD` (at least one).
pub fn turns_of(k: f64) -> f64 {
    (dispersion(k) * SEA_PERIOD / TAU).round().max(1.0)
}

/// Half-open: the high bound is the next cascade's.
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

/// Two numbers in (0, 1].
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

/// `cos^{2s}(θ/2)`, normalized over the circle.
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

/// m⁴: a texel's wave variance is this times the texel's area in wavenumbers.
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
    let octaves = (TAU / k / CHOP_LENGTH).log2();
    let (longer, shorter) = CHOP_REACH;
    // Flat-topped: trailing down to the ripples, it shredded near faces and lamplight.
    let falls = if octaves > 0.0 {
        (octaves / longer).powi(2)
    } else {
        (octaves / shorter).powi(4)
    };
    s *= 1.0 + state.chop as f64 * (-0.5 * falls).exp();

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

struct Drawn {
    i: usize,
    kx: f64,
    kz: f64,
    re: f64,
    im: f64,
    /// The lower, the likelier it is kept for its steepness.
    lot: f64,
}

impl Drawn {
    fn var(&self) -> f64 {
        2.0 * (self.re * self.re + self.im * self.im)
    }
}

/// Cascade 0 keeps its `SHARED_WAVES` largest, so CPU and GPU agree on every wave over ~6 m.
pub fn build(state: &SeaState) -> Spectrum {
    let mut cascades = Vec::with_capacity(CASCADES);
    let mut all: Vec<(f64, f64)> = Vec::new(); // (k, variance) of every wave kept
    let mut shared = Vec::new();
    let mut fine = Vec::new();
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
                // Box–Muller, scaled so 2|h0|² is the spectrum's variance over the texel.
                let (u1, u2) = hash2(state.seed, c as u32, n, m);
                let r = (-2.0 * u1.ln()).sqrt() * std::f64::consts::FRAC_1_SQRT_2;
                let scale = (var * 0.5).sqrt();
                drawn.push(Drawn {
                    i: y * SIZE + x,
                    kx,
                    kz,
                    re: r * (TAU * u2).cos() * scale,
                    im: r * (TAU * u2).sin() * scale,
                    // Efraimidis and Spirakis: the lowest are a draw weighted by slope variance.
                    lot: -hash2(state.seed ^ LOTS, c as u32, n, m).0.ln() / (var * k * k),
                });
            }
        }
        if c == 0 {
            let chop = (state.chop_waves as usize).min(CHOP_WAVES);
            drawn = thinned(drawn, LARGEST_WAVES, chop);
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
            let wave = Component {
                dir: Vec2::new((d.kx / k) as f32, (d.kz / k) as f32),
                k: k as f32,
                omega: (tn * TAU / SEA_PERIOD) as f32,
                amplitude: (2.0 * (re * re + im * im).sqrt()) as f32,
                phase: (im.atan2(re) + 0.5 * PI).rem_euclid(TAU) as f32,
            };
            if c == 0 {
                shared.push(wave);
            } else {
                fine.push(wave);
                unshared += var;
            }
        }
        cascades.push(Cascade { patch, h0, turns });
    }
    // A tie to the wave's place, so the order never depends on the sort.
    let largest_first = |a: &Component, b: &Component| {
        b.amplitude
            .total_cmp(&a.amplitude)
            .then(a.k.total_cmp(&b.k))
            .then(a.dir.x.total_cmp(&b.dir.x))
    };
    if fine.len() > FINE_WAVES {
        fine.select_nth_unstable_by(FINE_WAVES, largest_first);
        fine.truncate(FINE_WAVES);
    }
    fine.sort_by(largest_first);
    if state.chop > 0.0 {
        for wave in fine.drain(..CHOP_RIDDEN.min(fine.len())) {
            unshared -= (wave.amplitude as f64).powi(2) * 0.5;
            shared.push(wave);
        }
    }
    shared.sort_by(largest_first);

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
        fine,
        slope_table,
        significant_height: (4.0 * total.sqrt()) as f32,
        unshared_rms: unshared.sqrt() as f32,
    }
}

/// Each kept wave grown by the variance of the dropped ones nearest it (its phase kept).
fn thinned(mut drawn: Vec<Drawn>, largest: usize, chop: usize) -> Vec<Drawn> {
    drawn.sort_by(|a, b| b.var().total_cmp(&a.var()).then(a.i.cmp(&b.i)));
    let mut rest = drawn.split_off(largest.min(drawn.len()));
    rest.sort_by(|a, b| a.lot.total_cmp(&b.lot).then(a.i.cmp(&b.i)));
    let dropped = rest.split_off(chop.min(rest.len()));
    drawn.append(&mut rest);
    let rest = dropped;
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

type Cached = Option<([u32; 10], Arc<Spectrum>)>;
static LAST: Mutex<Cached> = Mutex::new(None);

/// Cached while the state stays the same: the client asks for its waves every frame.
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

/// Radians at `cycle` (the fraction of `SEA_PERIOD` gone), as the shader takes it.
pub fn phase_at(turns: f32, cycle: f32) -> f32 {
    std::f32::consts::TAU * (turns * cycle).fract()
}

/// The fraction of `SEA_PERIOD` gone, worked in double precision.
pub fn cycle_of(time: f32) -> f32 {
    (time as f64 / SEA_PERIOD).rem_euclid(1.0) as f32
}

#[cfg(test)]
mod tests {
    use super::*;

    /// As `ocean_sim.wgsl`'s `spectrum`: `h0 e^{−iφ} + conj(h0(−k)) e^{iφ}`.
    fn evolve(texel: &[f32; 8], cycle: f32) -> [f32; 2] {
        let p = phase_at(texel[4], cycle);
        let (s, c) = p.sin_cos();
        [
            texel[0] * c + texel[1] * s + texel[2] * c - texel[3] * s,
            texel[1] * c - texel[0] * s + texel[3] * c + texel[2] * s,
        ]
    }

    /// Unscaled inverse DFT in place, step by step as a workgroup of `ocean_sim.wgsl`'s `fft`.
    fn fft_like_shader(row: &mut [[f32; 2]]) {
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

    fn state() -> SeaState {
        SeaState {
            wind_dir: Vec2::new(1.0, 0.35),
            wind_speed: 6.5,
            fetch: 80_000.0,
            swell_height: 0.5,
            swell_wavelength: 120.0,
            swell_angle: 0.4,
            chop_waves: CHOP_WAVES as u32,
            chop: 0.0,
            seed: 7,
        }
    }

    #[test]
    fn no_length_of_wave_is_missing() {
        // Of the slope the wind gives the waves of each length, what is drawn.
        let shares = |state: &SeaState| {
            let s = build(state);
            let step = TAU / PATCHES[0] as f64;
            [(16.0, 32.0), (11.0, 16.0), (8.0, 11.0), (6.2, 8.0)].map(|(short, long)| {
                let within = |k: f64| (short..long).contains(&(TAU / k));
                let drawn: f64 = (s.shared.iter())
                    .filter(|w| within(w.k as f64))
                    .map(|w| (w.k as f64 * w.amplitude as f64).powi(2) * 0.5)
                    .sum();
                let mut raised = 0.0;
                for i in 0..SIZE * SIZE {
                    let (kx, kz) = (
                        signed(i % SIZE) as f64 * step,
                        signed(i / SIZE) as f64 * step,
                    );
                    let k = kx.hypot(kz);
                    if k > 0.0 && within(k) {
                        raised += k * k * density(state, kx, kz) * step * step;
                    }
                }
                drawn / raised
            })
        };
        let sea = crate::OceanSettings::default().sea_state();
        let whole = shares(&sea);
        // A sea raised where it is short has some of these among its largest.
        let largest_only = shares(&SeaState {
            chop_waves: 0,
            chop: 0.0,
            ..sea
        });
        println!("drawn of each length: {whole:.2?}, of the largest alone {largest_only:.2?}");
        assert!(whole.iter().all(|s| (0.7..1.4).contains(s)), "{whole:?}");
        assert!(largest_only[2] < 0.2 && largest_only[3] < 0.05);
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
        // Another test's sea can take the one slot between the two: asked again, it is kept.
        let kept = || Arc::ptr_eq(&spectrum(&state()), &spectrum(&state()));
        assert!((0..20).any(|_| kept()));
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
        // About Beaufort 3–4 with a low swell.
        assert!(
            (0.5..1.5).contains(&s.significant_height),
            "Hs {}",
            s.significant_height
        );
        for c in 1..CASCADES {
            assert_eq!(band(c - 1).1, band(c).0);
        }
        for c in &s.cascades {
            assert!(c.h0.iter().any(|h| h[0] != 0.0));
            for i in 0..SIZE * SIZE {
                assert_eq!(Cascade::opposite(Cascade::opposite(i)), i);
            }
        }
        assert_eq!(s.shared.len(), LARGEST_WAVES + CHOP_WAVES);
        assert!(s
            .shared
            .windows(2)
            .all(|w| w[0].amplitude >= w[1].amplitude));
        assert!(s.slope_table.windows(2).all(|w| w[0] >= w[1]));
        assert!(s.slope_table[SLOPE_BINS - 1] >= 0.0);
    }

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

    /// By the shader's steps: the spectrum turned on, then the FFT along rows and columns.
    fn heights_by_fft(cascade: &Cascade, cycle: f32) -> Vec<f32> {
        let texels = cascade.gpu_texels();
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
        let grid = heights_by_fft(&s.cascades[0], cycle_of(t));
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
    fn what_floats_in_a_calm_lies_within_millimetres_of_the_sea_drawn() {
        let calm = SeaState {
            wind_speed: 1.6,
            swell_height: 0.12,
            chop: 0.0,
            ..crate::OceanSettings::default().sea_state()
        };
        let s = build(&calm);
        let t = 321.25f32;
        let finer: Vec<Vec<f32>> = (s.cascades[1..].iter())
            .map(|cascade| heights_by_fft(cascade, cycle_of(t)))
            .collect();
        let bilinear = |c: usize, p: Vec2| {
            let at = p / PATCHES[c + 1] * SIZE as f32;
            let (low, part) = (at.floor(), at - at.floor());
            let texel = |x: f32, y: f32| {
                let wrap = |v: f32| (v as i64).rem_euclid(SIZE as i64) as usize;
                finer[c][wrap(low.y + y) * SIZE + wrap(low.x + x)]
            };
            let along = |y: f32| texel(0.0, y) + (texel(1.0, y) - texel(0.0, y)) * part.x;
            along(0.0) + (along(1.0) - along(0.0)) * part.y
        };
        let mut off = 0.0f32;
        for i in 0..400 {
            let p = Vec2::new(-57.0 + 0.31 * i as f32, 212.0 - 0.23 * i as f32);
            let stands =
                |w: &Component| w.amplitude * (w.k * w.dir.dot(p) - w.omega * t + w.phase).sin();
            let fine: f32 = s.fine.iter().map(stands).sum();
            off += (fine - bilinear(0, p) - bilinear(1, p)).powi(2) / 400.0;
        }
        assert!(off.sqrt() < 0.002, "{} m rms", off.sqrt());
        assert!(
            s.unshared_rms > 4.0 * off.sqrt(),
            "{} m rms",
            s.unshared_rms
        );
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
        assert!((0.8..1.4).contains(&s.significant_height));
        assert!(s.unshared_rms < 0.06);
        // About Cox and Munk's for a 6 m/s wind (0.003 + 0.00512 U), under the ripples'.
        let winds = build(&SeaState {
            chop: 0.0,
            ..crate::OceanSettings::default().sea_state()
        });
        assert!((0.015..0.04).contains(&winds.slope_table[0]));
        // And what its chop makes of it, about three times as rough.
        let rougher = s.slope_table[0] / winds.slope_table[0];
        assert!((2.5..3.5).contains(&rougher), "{rougher}");
    }

    #[test]
    fn the_chop_raises_waves_of_half_a_metre_and_leaves_the_ripples() {
        let sea = crate::OceanSettings::default().sea_state();
        let winds = SeaState { chop: 0.0, ..sea };
        let raised = |long: f64| {
            let k = TAU / long;
            density(&sea, k, 0.0) / density(&winds, k, 0.0)
        };
        let by_length = [10.0, 2.5, 1.0, 0.5, 0.25, 0.1].map(raised);
        println!("raised at 10 m to 10 cm: {by_length:.2?}");
        assert!(by_length[1] > 6.5 && by_length[2] > 6.0 && by_length[3] > 3.0);
        assert!(by_length[0] < 2.0 && by_length[4] < 1.5 && by_length[5] < 1.01);
    }
}
