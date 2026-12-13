//! A seat's source several hold, as C# shares the object (not a C# file).

use sim::input_frame::InputFrame;
use sim::input_source::InputSource;
use sim::ship_pose::ShipPose;
use sim::snapshot_field::Snapshot;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

pub struct SharedSource<T: InputSource>(pub Arc<Mutex<T>>);

impl<T: InputSource> SharedSource<T> {
    pub fn new(source: &Arc<Mutex<T>>) -> SharedSource<T> {
        SharedSource(Arc::clone(source))
    }

    /// The share to keep, and the door to hand a runner.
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

/// Locked; one a panicking holder left is still itself.
pub fn held<T: ?Sized>(shared: &Mutex<T>) -> MutexGuard<'_, T> {
    shared.lock().unwrap_or_else(PoisonError::into_inner)
}
