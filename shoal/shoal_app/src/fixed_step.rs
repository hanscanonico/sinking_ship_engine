//! The fixed-step clock: the real time between frames in, the game's whole ticks out.

/// The most real time one frame can bring: a stall (a breakpoint, a window dragged) is not
/// caught up tick by tick.
pub(crate) const MAX_DT: f64 = 0.25;

/// Real time banked toward the next tick at a fixed rate.
#[derive(Clone, Debug)]
pub struct FixedStep {
    tick: f64,
    banked: f64,
}

impl FixedStep {
    pub fn new(tick_hz: f64) -> Self {
        Self {
            tick: 1.0 / tick_hz,
            banked: 0.0,
        }
    }

    /// One tick's length, in seconds.
    pub fn tick(&self) -> f64 {
        self.tick
    }

    /// Banks `dt` seconds; returns how many ticks are due now.
    pub fn advance(&mut self, dt: f64) -> u32 {
        self.banked += dt;
        let mut due = 0;
        while self.banked >= self.tick {
            self.banked -= self.tick;
            due += 1;
        }
        due
    }

    /// How far time has gone from the last tick toward the next, in [0, 1).
    pub fn alpha(&self) -> f64 {
        self.banked / self.tick
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn whole_ticks_come_due_and_the_rest_is_banked() {
        let mut c = FixedStep::new(30.0);
        assert_eq!(c.advance(0.01), 0);
        assert!((c.alpha() - 0.3).abs() < 1e-9);
        assert_eq!(c.advance(0.03), 1);
        assert!((c.alpha() - 0.2).abs() < 1e-9);
        assert_eq!(c.advance(0.1), 3);
    }

    #[test]
    fn a_second_of_frames_is_the_rate_in_ticks() {
        for hz in [30.0, 60.0, 144.0] {
            let mut c = FixedStep::new(30.0);
            let due: u32 = (0..hz as u32).map(|_| c.advance(1.0 / hz)).sum();
            assert!((29..=30).contains(&due), "{hz} Hz frames: {due} ticks");
            assert!((0.0..1.0).contains(&c.alpha()));
        }
    }

    #[test]
    fn a_long_frame_brings_all_its_ticks() {
        let mut c = FixedStep::new(30.0);
        assert_eq!(c.advance(MAX_DT), 7);
        assert!((0.0..1.0).contains(&c.alpha()));
    }
}
