//! How a match's seats are asked for their frames and shown each snapshot: one after another
//! (`InOrder`), or side by side on a host's workers. A seat's source owns its whole world
//! (docs/sim-architecture.md: one world per bot), so seats asked side by side answer as they
//! would one after another, and their frames are gathered by seat, never by who finished first:
//! a match plays the same on 1 thread or 20. Not a C# file: the C# sim asked its seats in turn.

use crate::input_frame::InputFrame;
use crate::input_source::InputSource;

/// One seat as the runner keeps it: its source, and the frame it gave this tick.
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

    /// How much work its source's next frame looks to be (InputSource::weight): a hint for
    /// the order seats are handed to workers in, never for what they answer.
    pub fn weight(&self) -> u32 {
        self.source.weight()
    }
}

/// Runs a piece of work on every seat, each seat at most once and each by itself.
pub trait Spread: Send + Sync {
    fn each(&self, seats: &mut [SeatSlot], work: &(dyn Fn(&mut SeatSlot) + Sync));
}

/// Every seat in turn, on the caller's thread: the C# sim's way, and the default.
pub struct InOrder;

impl Spread for InOrder {
    fn each(&self, seats: &mut [SeatSlot], work: &(dyn Fn(&mut SeatSlot) + Sync)) {
        for seat in seats {
            work(seat);
        }
    }
}
