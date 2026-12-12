//! A seat's source several hold, as C# shares the object (not a C# file): `MatchRunner` owns
//! its sources boxed, while a `MatchHost` fills a client's `SeatBuffer` and a room hands its
//! `ClientSeat` to a bot. Each holds an `Arc<Mutex<…>>`; the runner is handed this over a clone.

use sim::input_frame::InputFrame;
use sim::input_source::InputSource;
use sim::ship_pose::ShipPose;
use sim::snapshot_field::Snapshot;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

/// The runner's door to a shared source: every call passed through, the source locked for it.
pub struct SharedSource<T: InputSource>(pub Arc<Mutex<T>>);

impl<T: InputSource> SharedSource<T> {
    /// A door to a source another holds too.
    pub fn new(source: &Arc<Mutex<T>>) -> SharedSource<T> {
        SharedSource(Arc::clone(source))
    }

    /// A source made shared: the share to keep, and the door to hand a runner.
    pub fn of(source: T) -> (Arc<Mutex<T>>, SharedSource<T>) {
        let shared = Arc::new(Mutex::new(source));
        let door = SharedSource::new(&shared);
        (shared, door)
    }
}

impl<T: InputSource> InputSource for SharedSource<T> {
    fn next_frame(&mut self, tick: i32) -> Option<InputFrame> {
        held(&self.0).next_frame(tick)
    }

    fn observe(&mut self, snapshot: &Arc<Snapshot>, pose: &Arc<ShipPose>) {
        held(&self.0).observe(snapshot, pose);
    }

    fn weight(&self) -> u32 {
        held(&self.0).weight()
    }
}

/// A shared object, locked; one a panicking holder left is still itself.
pub fn held<T: ?Sized>(shared: &Mutex<T>) -> MutexGuard<'_, T> {
    shared.lock().unwrap_or_else(PoisonError::into_inner)
}
