//! One seat's controller, whatever it is — a local player, a bot, a replay, later a remote
//! client (D3, D10). MatchRunner asks each for one frame per tick and shows each the
//! snapshot the tick produced; the sim never learns which kind it is.
//!
//! Ported from the C# `InputSource.cs`: a class of two virtual methods there, a trait here
//! (docs/sim-architecture.md, virtual methods). `Send`, so a bot's source can think on a
//! worker thread.

use std::sync::Arc;

use crate::input_frame::InputFrame;
use crate::ship_pose::ShipPose;
use crate::snapshot_field::Snapshot;

/// One seat's controller (C# `InputSource`). The defaults are the C# base class's: no
/// frame, and nothing learnt from a snapshot.
pub trait InputSource: Send {
    /// This seat's frame for a tick, or `None` to repeat its last one.
    fn next_frame(&mut self, tick: i32) -> Option<InputFrame> {
        let _ = tick;
        None
    }

    /// The snapshot just produced and the ship's pose at it. Both are shared, never copied:
    /// a source may keep them (BotView keeps a history of snapshots).
    fn observe(&mut self, snapshot: &Arc<Snapshot>, pose: &Arc<ShipPose>) {
        let _ = (snapshot, pose);
    }

    /// How much work its next frame looks to be, for a host that spreads the seats over
    /// workers to start the heaviest first (ADR 0015): a hint read before the frame is asked
    /// for, which changes nothing the seat decides. Not a C# method; 0, none to speak of.
    fn weight(&self) -> u32 {
        0
    }
}

/// The C# base class itself, as a seat that sends nothing: what a test puts in a seat it
/// leaves still.
#[derive(Clone, Copy, Debug, Default)]
pub struct IdleSource;

impl InputSource for IdleSource {}
