//! Every frame a match was stepped with, as received, tick by tick — with the seed and the data
//! hash it was played under, so a replay refuses changed numbers. Held packed, a row of
//! FieldCount integers per seat per tick, never as frame objects: a match has no cap, and hours
//! of eight seats' frames as objects run to gigabytes. Frame() makes the frame again, field for
//! field as it came.
//!
//! Ported from the C# `InputLog.cs`; bodies are `todo!()` until its work package
//! (docs/port-plan.md) fills them.

use crate::byte_cursor::Variant;
use crate::input_frame::InputFrame;
use crate::input_source::InputSource;
use crate::match_config::MatchConfig;
use std::sync::Arc;

/// Every frame a match was stepped with, as received, tick by tick — with the seed and the data hash it was played under, so a replay refuses changed numbers. Held packed, a row of FieldCount integers per seat per tick, never as frame objects: a match has no cap, and hours of eight seats' frames as objects run to gigabytes. Frame() makes the frame again, field for field as it came.
#[derive(Clone, Debug)]
pub struct InputLog {
    pub match_seed: i64,
    pub seats: i32,
    pub data_hash: String,
    pub first_tick: i32,
    rows: Vec<i32>,
    /// The config's data its hash was made from (MatchConfig.DataFields), and that hash: Matches() takes a config holding the same data at it rather than walking her whole ship again, a second on a liner (#645). Empty for a log read from bytes.
    hashed_fields: Vec<Option<Variant>>,
    hashed: String,
    count: i32,
}

impl InputLog {
    /// Per seat per tick: whether a frame came, then its seat, tick, move x and y, buttons and look yaw as received.
    pub const FIELD_COUNT: i32 = 7;

    /// The bytes' first four, and the layout they announce (ToBytes).
    pub const MAGIC: &str = "SSIL";

    pub const FORMAT: i32 = 1;

    /// A log of config's match from a tick, under its data's hash as a warmer kept it ahead (MatchConfig.KeptDataHash); config may be null for a log about to be filled from bytes (FromBytes).
    /// C# defaults: fromTick = 0.
    pub fn new(config: Option<Arc<MatchConfig>>, from_tick: i32) -> Self {
        todo!()
    }

    /// The log as bytes: Magic, Format, the seed, the seats, the data hash, the first tick and the tick count, then the rows as they are kept.
    pub fn to_bytes(&self) -> Vec<u8> {
        todo!()
    }

    /// The log some bytes hold, as ToBytes wrote it; null for a buffer cut short, garbled, or of another layout.
    pub fn from_bytes(bytes: &[u8]) -> Option<InputLog> {
        todo!()
    }

    pub fn record(&mut self, tick: i32, frames: &[Option<InputFrame>]) {
        todo!()
    }

    /// The frame a seat sent on a tick, or null.
    pub fn frame(&self, tick: i32, seat: i32) -> Option<InputFrame> {
        todo!()
    }

    pub fn last_tick(&self) -> i32 {
        todo!()
    }

    /// Whether this log was played under config's seed, seats and data.
    pub fn matches(&self, config: &Arc<MatchConfig>) -> bool {
        todo!()
    }

    /// One source per seat that answers this log's frames.
    pub fn replay_sources(&self) -> Vec<Box<dyn InputSource>> {
        todo!()
    }
}
