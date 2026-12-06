//! The master bus's limiter: whatever the voices sum to, the mix leaves the mixer no louder
//! than a ceiling under full scale, so it never clips.
//!
//! A peak limiter without look-ahead: a stereo frame louder than the ceiling turns the gain
//! down at once to just what brings it to the ceiling (both sides alike, so the image holds),
//! and the gain comes back up toward unity with a one-pole release. Quiet mixes pass through
//! untouched. Allocation-free and lock-free, it runs in the audio callback.

/// The loudest a sample leaves the mixer, linear (−0.3 dBFS): a little under full scale, so a
/// device's resampling cannot carry a peak over it.
pub const LIMIT_CEILING: f32 = 0.966;

/// How long the gain takes to come most of the way back (to within 1/e) after a peak, seconds.
pub const LIMIT_RELEASE: f32 = 0.2;

/// A stereo peak limiter (see the module).
#[derive(Clone, Copy, Debug)]
pub struct Limiter {
    ceiling: f32,
    /// The share of the cut kept each frame as it releases.
    keep: f32,
    /// How far under unity the gain stands (0 for none): released as a share of itself, so
    /// it comes all the way back where `gain += (1 - gain) * k` would stall under 1 in f32.
    cut: f32,
}

impl Limiter {
    /// A limiter at `sample_rate` frames a second holding peaks to `ceiling` (kept within
    /// 0…1), its gain released over `release_seconds`.
    pub fn new(sample_rate: u32, ceiling: f32, release_seconds: f32) -> Limiter {
        let frames = (release_seconds.max(1e-4) * sample_rate.max(1) as f32).max(1.0);
        Limiter {
            ceiling: if ceiling.is_finite() {
                ceiling.clamp(0.0, 1.0)
            } else {
                1.0
            },
            keep: (-1.0 / frames).exp(),
            cut: 0.0,
        }
    }

    /// The game's: [`LIMIT_CEILING`], [`LIMIT_RELEASE`].
    pub fn standard(sample_rate: u32) -> Limiter {
        Limiter::new(sample_rate, LIMIT_CEILING, LIMIT_RELEASE)
    }

    /// The gain it applies now (1 for none).
    pub fn gain(&self) -> f32 {
        1.0 - self.cut
    }

    /// The ceiling it holds peaks to.
    pub fn ceiling(&self) -> f32 {
        self.ceiling
    }

    /// One stereo frame, limited in place. A sample that is not a number is silenced.
    #[inline]
    pub fn frame(&mut self, l: &mut f32, r: &mut f32) {
        if !l.is_finite() {
            *l = 0.0;
        }
        if !r.is_finite() {
            *r = 0.0;
        }
        self.cut *= self.keep;
        if self.cut < 1e-6 {
            // A millionth under unity is unity: a quiet mix passes bit for bit.
            self.cut = 0.0;
        }
        let peak = l.abs().max(r.abs());
        let mut gain = 1.0 - self.cut;
        if peak * gain > self.ceiling {
            gain = self.ceiling / peak;
            self.cut = 1.0 - gain;
        }
        if gain < 1.0 {
            // The gain may round a hair over the ceiling: the clamp holds it.
            *l = (*l * gain).clamp(-self.ceiling, self.ceiling);
            *r = (*r * gain).clamp(-self.ceiling, self.ceiling);
        }
    }

    /// Interleaved stereo frames, limited in place.
    pub fn process(&mut self, stereo: &mut [f32]) {
        for [l, r] in stereo.as_chunks_mut::<2>().0 {
            self.frame(l, r);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: u32 = 48_000;

    /// A loud, unpredictable mix: sums of sines and bursts up to many times full scale.
    fn loud(frames: usize) -> Vec<f32> {
        let mut seed = 0x2545_F491_u32;
        let mut noise = || {
            seed ^= seed << 13;
            seed ^= seed >> 17;
            seed ^= seed << 5;
            seed as f32 / u32::MAX as f32 * 2.0 - 1.0
        };
        (0..frames * 2)
            .map(|i| {
                let t = (i / 2) as f32 / RATE as f32;
                let burst = if (i / 4800) % 3 == 0 { 8.0 } else { 0.3 };
                let tau = std::f32::consts::TAU;
                burst * ((t * 440.0 * tau).sin() + 0.7 * (t * 97.0 * tau).sin()) + 2.0 * noise()
            })
            .collect()
    }

    #[test]
    fn nothing_leaves_it_over_the_ceiling_whatever_comes_in() {
        let mut limiter = Limiter::standard(RATE);
        let mut mix = loud(RATE as usize * 2);
        mix.extend([f32::NAN, f32::INFINITY, -f32::INFINITY, 1e30, -1e30, 0.0]);
        limiter.process(&mut mix);
        for s in &mix {
            assert!(s.is_finite(), "{s}");
            assert!(s.abs() <= LIMIT_CEILING, "{s}");
            assert!(s.abs() <= 1.0);
        }
        assert!(
            mix.iter().any(|s| s.abs() > LIMIT_CEILING * 0.99),
            "it limits, not mutes"
        );
    }

    #[test]
    fn a_quiet_mix_passes_untouched() {
        let mut limiter = Limiter::standard(RATE);
        let quiet: Vec<f32> = (0..4800).map(|i| 0.5 * (i as f32 * 0.05).sin()).collect();
        let mut out = quiet.clone();
        limiter.process(&mut out);
        assert_eq!(out, quiet);
        assert_eq!(limiter.gain(), 1.0);
    }

    #[test]
    fn a_peak_turns_it_down_at_once_and_it_comes_back() {
        let mut limiter = Limiter::standard(RATE);
        let (mut l, mut r) = (2.0, -1.0);
        limiter.frame(&mut l, &mut r);
        assert!((l - LIMIT_CEILING).abs() < 1e-6, "{l}");
        assert!(
            (r + LIMIT_CEILING / 2.0).abs() < 1e-6,
            "both sides alike: {r}"
        );
        let ducked = limiter.gain();
        assert!((ducked - LIMIT_CEILING / 2.0).abs() < 1e-6);
        // A release later, most of the way back.
        for _ in 0..(LIMIT_RELEASE * RATE as f32) as usize {
            let (mut l, mut r) = (0.0, 0.0);
            limiter.frame(&mut l, &mut r);
        }
        let back = (limiter.gain() - ducked) / (1.0 - ducked);
        assert!((back - (1.0 - (-1.0f32).exp())).abs() < 0.01, "{back}");
        for _ in 0..RATE * 3 {
            let (mut l, mut r) = (0.0, 0.0);
            limiter.frame(&mut l, &mut r);
        }
        assert_eq!(limiter.gain(), 1.0, "all the way back");
    }

    #[test]
    fn a_ceiling_out_of_range_is_kept_to_full_scale() {
        assert_eq!(Limiter::new(RATE, 3.0, 0.1).ceiling(), 1.0);
        assert_eq!(Limiter::new(RATE, f32::NAN, 0.1).ceiling(), 1.0);
        assert_eq!(Limiter::new(RATE, -1.0, 0.1).ceiling(), 0.0);
    }
}
