//! Plays one seat back from an InputLog.
//!
//! Ported from the C# `ReplayInputSource.cs`; bodies are `todo!()` until its work package
//! (docs/port-plan.md) fills them.

use crate::input_frame::InputFrame;
use crate::input_log::InputLog;
use std::sync::Arc;

/// Plays one seat back from an InputLog.
#[derive(Clone, Debug)]
pub struct ReplayInputSource {
    log: Arc<InputLog>,
    seat: i32,
}

impl ReplayInputSource {
    pub fn new(input_log: &InputLog, seat: i32) -> Self {
        todo!()
    }

    pub fn next_frame(&self, tick: i32) -> Option<InputFrame> {
        todo!()
    }
}
