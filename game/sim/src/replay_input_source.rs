//! Plays one seat back from an InputLog.
//!
//! Ported from the C# `ReplayInputSource.cs`; bodies are `todo!()` until its work package
//! (docs/port-plan.md) fills them.

use crate::input_frame::InputFrame;
use crate::input_log::InputLog;
use crate::input_source::InputSource;
use std::sync::Arc;

/// Plays one seat back from an InputLog.
#[derive(Clone, Debug)]
pub struct ReplayInputSource {
    log: Arc<InputLog>,
    seat: i32,
}

impl ReplayInputSource {
    pub fn new(input_log: Arc<InputLog>, seat: i32) -> Self {
        ReplayInputSource {
            log: input_log,
            seat,
        }
    }

    /// The seat's frame the log holds for a tick (InputLog.Frame).
    pub fn next_frame(&self, tick: i32) -> Option<InputFrame> {
        self.log.frame(tick, self.seat)
    }
}

impl InputSource for ReplayInputSource {
    fn next_frame(&mut self, tick: i32) -> Option<InputFrame> {
        ReplayInputSource::next_frame(self, tick)
    }
}
