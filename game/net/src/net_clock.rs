//! Unity's `NetClock`: seconds stepped with the match, so faked latency is in the match's time.

use std::sync::{Arc, Mutex, PoisonError};

/// A clone is the same clock, as C# shares the object.
#[derive(Clone, Debug, Default)]
pub struct NetClock {
    now: Arc<Mutex<f64>>,
}

impl NetClock {
    pub fn new() -> NetClock {
        NetClock::default()
    }

    pub fn now(&self) -> f64 {
        *self.now.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn set_now(&self, value: f64) {
        *self.now.lock().unwrap_or_else(PoisonError::into_inner) = value;
    }

    pub fn advance(&self, seconds: f64) {
        *self.now.lock().unwrap_or_else(PoisonError::into_inner) += seconds;
    }
}

#[cfg(test)]
mod tests {
    use super::NetClock;

    #[test]
    fn a_clone_is_the_same_clock() {
        let clock = NetClock::new();
        let held = clock.clone();
        clock.advance(0.5);
        held.advance(0.25);
        assert_eq!(clock.now(), 0.75);
        held.set_now(2.0);
        assert_eq!(clock.now(), 2.0);
    }
}
