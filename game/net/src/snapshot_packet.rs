//! A snapshot as one client receives it (D11; the Unity port's `SnapshotPacket`).

use sim::snapshot_field::Snapshot;
use std::sync::Arc;

#[derive(Clone, Debug)]
pub struct SnapshotPacket {
    /// Its seats listed by id, maybe only some of the match's.
    pub snapshot: Arc<Snapshot>,
    pub ack: i32,
    pub heard: i32,
    /// Ticks ahead of need the newest frame came; below zero, late and dropped.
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
