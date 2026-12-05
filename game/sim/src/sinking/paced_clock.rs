//! A sinking's paced clock (Q20, SinkPacing.ClockOf; `Sinking/PacedClock.cs`): physics
//! seconds after the hit to match seconds after it and back, a straight run between knots —
//! each knot the second she first holds a share of her water, and the match second it is
//! played at — and on past the last at the last pace. Before the first knot it runs one to
//! one. Only +, −, × and ÷ (D4): built the same from the same timeline, on the host and on
//! a client.

/// Physics seconds to match seconds and back (C# `PacedClock`).
#[derive(Clone, Debug, PartialEq)]
pub struct PacedClock {
    /// Per knot, its physics second and its match second, both rising; the pace — physics
    /// seconds per match second — from the last on.
    physics: Vec<f64>,
    match_: Vec<f64>,
    last_pace: f64,
}

impl Default for PacedClock {
    fn default() -> Self {
        PacedClock::even()
    }
}

impl PacedClock {
    /// The clock that plays the physics as it is: one to one.
    pub fn even() -> PacedClock {
        PacedClock {
            physics: vec![0.0],
            match_: vec![0.0],
            last_pace: 1.0,
        }
    }

    /// Adds a knot so many physics seconds after the last, played at a pace — physics
    /// seconds per match second — and keeps that pace as the last.
    pub fn add(&mut self, physics_seconds: f64, pace: f64) {
        let physics = self.physics[self.physics.len() - 1] + physics_seconds;
        self.physics.push(physics);
        let matched = self.match_[self.match_.len() - 1] + (physics_seconds / pace);
        self.match_.push(matched);
        self.last_pace = pace;
    }

    /// The match second some seconds of physics after the hit are played at.
    pub fn match_of(&self, seconds: f64) -> f64 {
        read(seconds, &self.physics, &self.match_, 1.0 / self.last_pace)
    }

    /// The physics second the match stands at some seconds after the hit.
    pub fn physics_of(&self, seconds: f64) -> f64 {
        read(seconds, &self.match_, &self.physics, self.last_pace)
    }
}

/// A second on the from knots, read on the to knots: straight between the two either
/// side, one to one before the first, on at past after the last.
fn read(at: f64, from: &[f64], to: &[f64], past: f64) -> f64 {
    let last = from.len() - 1;
    if at <= from[0] {
        return to[0] + at - from[0];
    }

    if at >= from[last] {
        return to[last] + ((at - from[last]) * past);
    }

    let mut low = 0usize;
    let mut high = last;
    while high - low > 1 {
        let middle = (low + high) >> 1;
        if from[middle] <= at {
            low = middle;
        } else {
            high = middle;
        }
    }

    let span = from[high] - from[low];
    if span <= 0.0 {
        return to[high];
    }

    to[low] + ((at - from[low]) * (to[high] - to[low]) / span)
}

#[cfg(test)]
mod tests {
    use super::PacedClock;

    #[test]
    fn an_even_clock_runs_one_to_one() {
        let clock = PacedClock::even();
        assert_eq!(clock.match_of(12.5), 12.5);
        assert_eq!(clock.physics_of(12.5), 12.5);
        assert_eq!(clock.match_of(-3.0), -3.0);
    }

    #[test]
    fn a_paced_clock_runs_straight_between_knots() {
        let mut clock = PacedClock::even();
        clock.add(100.0, 2.0);
        clock.add(300.0, 4.0);
        // 100 physics seconds at 2 a match second is 50; 300 more at 4 is 75 more.
        assert_eq!(clock.match_of(100.0), 50.0);
        assert_eq!(clock.match_of(400.0), 125.0);
        assert_eq!(clock.match_of(50.0), 25.0);
        assert_eq!(clock.match_of(250.0), 87.5);
        assert_eq!(
            clock.match_of(800.0),
            225.0,
            "past the last knot at the last pace"
        );
        assert_eq!(clock.physics_of(87.5), 250.0);
        assert_eq!(clock.physics_of(225.0), 800.0);
        assert_eq!(
            clock.physics_of(-1.0),
            -1.0,
            "one to one before the first knot"
        );
        for seconds in [0.0, 1.0, 99.0, 101.0, 399.5, 1000.0] {
            assert_eq!(clock.physics_of(clock.match_of(seconds)), seconds);
        }
    }

    #[test]
    fn a_knot_of_no_length_is_read_at_its_end() {
        let mut clock = PacedClock::even();
        clock.add(10.0, 1.0);
        clock.add(0.0, 2.0);
        clock.add(10.0, 2.0);
        assert_eq!(clock.match_of(10.0), 10.0);
        assert_eq!(clock.match_of(15.0), 12.5);
    }
}
