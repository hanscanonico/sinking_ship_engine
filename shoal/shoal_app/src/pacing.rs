//! The frame cap, on a grid of deadlines so the rate holds whatever the sleep's granularity.

use shoal_os::time::{Duration, Instant};

#[derive(Clone, Debug, Default)]
pub struct FramePacer {
    period: Option<Duration>,
    next: Option<Instant>,
}

impl FramePacer {
    /// `None` (or not a positive rate) for no cap.
    pub fn new(max_fps: Option<f64>) -> FramePacer {
        let mut pacer = FramePacer::default();
        pacer.set_max_fps(max_fps);
        pacer
    }

    /// `None` (or not a positive rate) lifts it.
    pub fn set_max_fps(&mut self, max_fps: Option<f64>) {
        let period = max_fps
            .filter(|fps| fps.is_finite() && *fps > 0.0)
            .map(|fps| Duration::from_secs_f64(1.0 / fps));
        if period != self.period {
            self.period = period;
            self.next = None;
        }
    }

    pub fn period(&self) -> Option<Duration> {
        self.period
    }

    /// How long to wait first; a frame a whole period late starts the grid again, not racing.
    pub fn wait(&mut self, now: Instant) -> Duration {
        let Some(period) = self.period else {
            return Duration::ZERO;
        };
        match self.next {
            Some(next) if now < next => {
                self.next = Some(next + period);
                next - now
            }
            Some(next) if now - next < period => {
                self.next = Some(next + period);
                Duration::ZERO
            }
            _ => {
                self.next = Some(now + period);
                Duration::ZERO
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ms(n: f64) -> Duration {
        Duration::from_secs_f64(n / 1000.0)
    }

    #[test]
    fn no_cap_never_waits() {
        let mut pacer = FramePacer::new(None);
        let t = Instant::now();
        for i in 0..10 {
            assert_eq!(pacer.wait(t + ms(i as f64)), Duration::ZERO);
        }
        assert_eq!(FramePacer::new(Some(0.0)).period(), None);
        assert_eq!(FramePacer::new(Some(-60.0)).period(), None);
        assert_eq!(FramePacer::new(Some(f64::NAN)).period(), None);
    }

    #[test]
    fn fast_frames_are_held_to_the_cap() {
        let mut pacer = FramePacer::new(Some(100.0));
        let mut now = Instant::now();
        let first = now;
        let mut starts = Vec::new();
        for _ in 0..50 {
            now += pacer.wait(now);
            starts.push(now);
            now += ms(2.0);
        }
        for pair in starts.windows(2) {
            let apart = pair[1] - pair[0];
            assert!((apart.as_secs_f64() - 0.010).abs() < 1e-6, "{apart:?}");
        }
        let span = (starts[49] - first).as_secs_f64();
        assert!((span - 0.49).abs() < 1e-6, "{span}");
    }

    #[test]
    fn slow_frames_never_wait_and_a_stall_resets_the_grid() {
        let mut pacer = FramePacer::new(Some(60.0));
        let mut now = Instant::now();
        for _ in 0..20 {
            assert_eq!(pacer.wait(now), Duration::ZERO);
            now += ms(25.0);
        }
        now += ms(500.0);
        assert_eq!(pacer.wait(now), Duration::ZERO);
        now += ms(1.0);
        let wait = pacer.wait(now);
        assert!(
            (wait.as_secs_f64() - (1.0 / 60.0 - 0.001)).abs() < 1e-6,
            "{wait:?}"
        );
    }

    /// The next comes on time, not a period later.
    #[test]
    fn a_frame_a_little_late_keeps_the_grid() {
        let mut pacer = FramePacer::new(Some(100.0));
        let t = Instant::now();
        assert_eq!(pacer.wait(t), Duration::ZERO);
        assert_eq!(pacer.wait(t + ms(13.0)), Duration::ZERO, "3 ms late");
        let wait = pacer.wait(t + ms(15.0));
        assert!((wait.as_secs_f64() - 0.005).abs() < 1e-6, "{wait:?}");
    }

    #[test]
    fn a_new_cap_starts_afresh() {
        let mut pacer = FramePacer::new(Some(30.0));
        let t = Instant::now();
        pacer.wait(t);
        pacer.set_max_fps(Some(240.0));
        assert_eq!(pacer.wait(t + ms(1.0)), Duration::ZERO);
        pacer.set_max_fps(None);
        assert_eq!(pacer.wait(t + ms(1.5)), Duration::ZERO);
    }
}
