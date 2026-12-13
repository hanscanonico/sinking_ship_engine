//! Plays one seat back from an InputLog (`ReplayInputSource.cs`).

use crate::input_frame::InputFrame;
use crate::input_log::InputLog;
use crate::input_source::InputSource;
use std::sync::Arc;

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

    pub fn next_frame(&self, tick: i32) -> Option<InputFrame> {
        self.log.frame(tick, self.seat)
    }
}

impl InputSource for ReplayInputSource {
    fn next_frame(&mut self, tick: i32) -> Option<InputFrame> {
        ReplayInputSource::next_frame(self, tick)
    }
}
