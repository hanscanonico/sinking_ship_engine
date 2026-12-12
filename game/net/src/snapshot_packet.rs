//! A snapshot as one client receives it (D11; the Unity port's `SnapshotPacket`): the
//! snapshot itself — the seats it lists, by id, which may be only some of the match's — and
//! what the host says of that client's input.

use sim::snapshot_field::Snapshot;
use std::sync::Arc;

#[derive(Clone, Debug)]
pub struct SnapshotPacket {
    pub snapshot: Arc<Snapshot>,
    /// The tick of the last frame of this client's the host applied, or -1.
    pub ack: i32,
    /// The newest tick this client has sent a frame for that the host has heard, or -1.
    pub heard: i32,
    /// How many ticks before its tick was stepped that newest frame arrived: below zero, it
    /// came late and was dropped.
    pub early: i32,
}

impl SnapshotPacket {
    pub fn new(
        match_snapshot: Arc<Snapshot>,
        acked: i32,
        newest: i32,
        ahead: i32,
    ) -> SnapshotPacket {
        SnapshotPacket {
            snapshot: match_snapshot,
            ack: acked,
            heard: newest,
            early: ahead,
        }
    }
}
