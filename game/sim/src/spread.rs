//! Seats each own their world and frames are gathered by seat: same match on 1 thread or 20.

use crate::input_frame::InputFrame;
use crate::input_source::InputSource;

pub struct SeatSlot {
    pub(crate) source: Box<dyn InputSource>,
    pub(crate) frame: Option<InputFrame>,
}

impl SeatSlot {
    pub(crate) fn new(source: Box<dyn InputSource>) -> Self {
        Self {
            source,
            frame: None,
        }
    }

    /// A hint for the order seats go to workers, never for what they answer.
    pub fn weight(&self) -> u32 {
        self.source.weight()
    }
}

/// Runs work on every seat, each at most once and each by itself.
pub trait Spread: Send + Sync {
    fn each(&self, seats: &mut [SeatSlot], work: &(dyn Fn(&mut SeatSlot) + Sync));

    /// Work on every index under `count`, each once; its caller gathers by index (`MatchSetup`).
    fn each_of(&self, count: usize, work: &(dyn Fn(usize) + Sync)) {
        (0..count).for_each(work);
    }
}

/// The C# sim's way, and the default.
pub struct InOrder;

impl Spread for InOrder {
    fn each(&self, seats: &mut [SeatSlot], work: &(dyn Fn(&mut SeatSlot) + Sync)) {
        for seat in seats {
            work(seat);
        }
    }
}
