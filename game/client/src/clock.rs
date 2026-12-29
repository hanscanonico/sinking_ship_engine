//! The run's clock (ADR 0132): the wall's, or a recorded run's frames' (ADR 0121).

#[cfg(any(test, feature = "dev"))]
use shoal_os::time::Duration;
use shoal_os::time::Instant;
#[cfg(any(test, feature = "dev"))]
use std::sync::atomic::{AtomicU64, Ordering};
#[cfg(any(test, feature = "dev"))]
use std::sync::Arc;

pub trait Clock: Send + Sync {
    fn now(&self) -> Instant;

    /// A frame waits for its match to step every tick due, so no tick is ever late.
    fn framed(&self) -> bool {
        false
    }
}

pub struct Wall;

impl Clock for Wall {
    fn now(&self) -> Instant {
        Instant::now()
    }
}

/// `--record`: every frame one length of it, set from `Ctx::time`; a test's, set by hand.
#[cfg(any(test, feature = "dev"))]
pub struct Frames {
    base: Instant,
    nanos: AtomicU64,
}

#[cfg(any(test, feature = "dev"))]
impl Frames {
    pub fn new() -> Arc<Frames> {
        Arc::new(Frames {
            base: Instant::now(),
            nanos: AtomicU64::new(0),
        })
    }

    pub fn set(&self, seconds: f64) {
        self.nanos
            .store((seconds.max(0.0) * 1e9) as u64, Ordering::SeqCst);
    }
}

#[cfg(any(test, feature = "dev"))]
impl Clock for Frames {
    fn now(&self) -> Instant {
        self.base + Duration::from_nanos(self.nanos.load(Ordering::SeqCst))
    }

    fn framed(&self) -> bool {
        true
    }
}
