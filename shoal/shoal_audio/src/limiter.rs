/// −0.3 dBFS, linear: under full scale so a device's resampling cannot carry a peak over.
pub const LIMIT_CEILING: f32 = 0.966;

/// Seconds for the gain to come back to within 1/e after a peak.
pub const LIMIT_RELEASE: f32 = 0.2;

/// Seconds the mix is held back, so the gain is already down as a peak comes: no edge is bent.
pub const LIMIT_AHEAD: f32 = 0.0015;

/// The master's peak limiter: it looks ahead, and cuts both sides alike so the image holds.
#[derive(Clone, Debug)]
pub struct Limiter {
    ceiling: f32,
    keep: f32,
    /// The mix held back.
    held: Box<[[f32; 2]]>,
    /// The gain each frame held asks for, and its mean over them, which is what is given.
    asked: Box<[f32]>,
    sum: f64,
    at: usize,
    /// The least gain the frames held ask for, as their places and gains, rising.
    least: Box<[(u64, f32)]>,
    first: usize,
    count: usize,
    frame: u64,
    /// 1 - gain, released as a share of itself: `gain += (1 - gain) * k` would stall under 1.
    cut: f32,
    given: f32,
}

impl Limiter {
    /// `ceiling` is kept within 0…1.
    pub fn new(sample_rate: u32, ceiling: f32, release_seconds: f32) -> Limiter {
        let rate = sample_rate.max(1) as f32;
        Limiter::looking(
            sample_rate,
            ceiling,
            release_seconds,
            (LIMIT_AHEAD * rate) as usize,
        )
    }

    /// `ahead` in frames; 0 holds nothing back.
    pub(crate) fn looking(
        sample_rate: u32,
        ceiling: f32,
        release_seconds: f32,
        ahead: usize,
    ) -> Limiter {
        let frames = (release_seconds.max(1e-4) * sample_rate.max(1) as f32).max(1.0);
        let ahead = ahead + 1;
        Limiter {
            ceiling: if ceiling.is_finite() {
                ceiling.clamp(0.0, 1.0)
            } else {
                1.0
            },
            keep: (-1.0 / frames).exp(),
            held: vec![[0.0; 2]; ahead].into_boxed_slice(),
            asked: vec![1.0; ahead].into_boxed_slice(),
            sum: ahead as f64,
            at: 0,
            least: vec![(0, 1.0); ahead + 1].into_boxed_slice(),
            first: 0,
            count: 0,
            frame: 0,
            cut: 0.0,
            given: 1.0,
        }
    }

    pub fn standard(sample_rate: u32) -> Limiter {
        Limiter::new(sample_rate, LIMIT_CEILING, LIMIT_RELEASE)
    }

    pub fn gain(&self) -> f32 {
        self.given
    }

    pub fn ceiling(&self) -> f32 {
        self.ceiling
    }

    /// Frames it holds the mix back by.
    pub fn ahead(&self) -> usize {
        self.held.len() - 1
    }

    /// The least gain asked for by the frames held and this one.
    fn least_with(&mut self, gain: f32) -> f32 {
        let room = self.least.len();
        while self.count > 0 {
            let last = (self.first + self.count - 1) % room;
            if self.least[last].1 < gain {
                break;
            }
            self.count -= 1;
        }
        self.least[(self.first + self.count) % room] = (self.frame, gain);
        self.count += 1;
        if self.least[self.first].0 + self.held.len() as u64 <= self.frame {
            self.first = (self.first + 1) % room;
            self.count -= 1;
        }
        self.frame += 1;
        self.least[self.first].1
    }

    /// Takes a frame in and gives the one held longest; one that is not finite is silenced.
    #[inline]
    pub fn frame(&mut self, l: &mut f32, r: &mut f32) {
        if !l.is_finite() {
            *l = 0.0;
        }
        if !r.is_finite() {
            *r = 0.0;
        }
        let peak = l.abs().max(r.abs());
        let wanted = if peak > self.ceiling {
            self.ceiling / peak
        } else {
            1.0
        };
        let least = self.least_with(wanted);
        self.cut *= self.keep;
        if self.cut < 1e-6 {
            // A millionth under unity is unity: a quiet mix passes bit for bit.
            self.cut = 0.0;
        }
        self.cut = self.cut.max(1.0 - least);
        let gain = 1.0 - self.cut;
        self.sum += f64::from(gain) - f64::from(self.asked[self.at]);
        self.asked[self.at] = gain;
        self.given = if self.cut == 0.0 && self.sum > self.held.len() as f64 - 1e-6 {
            self.sum = self.held.len() as f64;
            1.0
        } else {
            (self.sum / self.held.len() as f64) as f32
        };
        self.held[self.at] = [*l, *r];
        self.at = (self.at + 1) % self.held.len();
        let out = self.held[self.at];
        // The mean may round a hair over: the clamp holds it.
        *l = (out[0] * self.given).clamp(-self.ceiling, self.ceiling);
        *r = (out[1] * self.given).clamp(-self.ceiling, self.ceiling);
    }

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

    /// Sines, noise and bursts up to many times full scale.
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
        let late = limiter.ahead() * 2;
        assert_eq!(out[late..], quiet[..quiet.len() - late]);
        assert_eq!(limiter.gain(), 1.0);
    }

    #[test]
    fn it_is_down_before_a_peak_and_comes_back_after() {
        let mut limiter = Limiter::standard(RATE);
        let mut mix = vec![0.5f32; RATE as usize * 6];
        let at = 1_000;
        mix[2 * at..2 * at + 20].fill(2.0);
        limiter.process(&mut mix);
        let heard = |frame: usize| mix[2 * (frame + limiter.ahead())];
        assert_eq!(heard(at - limiter.ahead() - 1), 0.5);
        assert!((heard(at) - LIMIT_CEILING).abs() < 1e-3, "{}", heard(at));
        let steepest = (at - 100..at - 1)
            .map(|i| (heard(i + 1) - heard(i)).abs())
            .fold(0.0, f32::max);
        assert!(steepest < 0.01, "eased down, not cut: {steepest}");
        let ducked = LIMIT_CEILING / 2.0;
        let back = heard(at + 10 + (LIMIT_RELEASE * RATE as f32) as usize) / 0.5;
        let share = (back - ducked) / (1.0 - ducked);
        assert!((share - (1.0 - (-1.0f32).exp())).abs() < 0.02, "{share}");
        assert_eq!(limiter.gain(), 1.0, "all the way back");
    }

    #[test]
    fn a_ceiling_out_of_range_is_kept_to_full_scale() {
        assert_eq!(Limiter::new(RATE, 3.0, 0.1).ceiling(), 1.0);
        assert_eq!(Limiter::new(RATE, f32::NAN, 0.1).ceiling(), 1.0);
        assert_eq!(Limiter::new(RATE, -1.0, 0.1).ceiling(), 0.0);
    }
}
