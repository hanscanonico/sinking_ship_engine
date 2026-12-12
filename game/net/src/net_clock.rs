//! The time a loopback's packets are in flight against (the Unity port's `NetClock`): seconds,
//! moved on by whoever steps the match, so a wire that lies about latency lies in the match's
//! time — the same under a fixed frame rate, a slow machine or a test.

use std::sync::{Arc, Mutex, PoisonError};

/// A clock shared as C# shares the object: a clone is the same clock, not a copy of it.
#[derive(Clone, Debug, Default)]
pub struct NetClock {
    now: Arc<Mutex<f64>>,
}

impl NetClock {
    /// A clock at 0.
    pub fn new() -> NetClock {
        NetClock::default()
    }

    /// C#'s `Now`.
    pub fn now(&self) -> f64 {
        *self.now.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// C#'s `Now = value`.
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
