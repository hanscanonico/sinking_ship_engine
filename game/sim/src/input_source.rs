//! `Send`, so a bot's source can think on a worker thread.

use std::sync::Arc;

use crate::input_frame::InputFrame;
use crate::ship_pose::ShipPose;
use crate::snapshot_field::Snapshot;

pub trait InputSource: Send {
    /// `None` repeats its last frame.
    fn next_frame(&mut self, tick: i32) -> Option<InputFrame> {
        let _ = tick;
        None
    }

    /// Shared, never copied: a source may keep them (BotView keeps a history of snapshots).
    fn observe(&mut self, snapshot: &Arc<Snapshot>, pose: &Arc<ShipPose>) {
        let _ = (snapshot, pose);
    }

    /// A hint to start the heaviest seats first (ADR 0015); changes nothing the seat decides.
    fn weight(&self) -> u32 {
        0
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct IdleSource;

impl InputSource for IdleSource {}
