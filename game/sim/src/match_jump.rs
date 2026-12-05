//! A match begun at a moment of its sinking rather than at its first tick — a tool's, never a
//! rule (§5b.4), and valid because the sinking never depends on play (D7, Q19). It is the match
//! MatchSim.Create starts, moved on to that tick and live, standing on whichever of her faces
//! are floors then (Faces, from her decks), every seat stood on dry footing: on its own spawn
//! where that is dry, else on the dry floors, highest in the world first, each taking its turn,
//! a body's width apart along it. Nothing else of the time before is made up: railings whole,
//! crates as loaded. A snapshot (D5), which a host and its client start from as from any other.
//!
//! Ported from the C# `MatchJump.cs`; bodies are `todo!()` until its work package
//! (docs/port-plan.md) fills them.

use crate::match_config::MatchConfig;
use crate::snapshot_field::Snapshot;
use std::sync::Arc;

/// A match begun at a moment of its sinking rather than at its first tick — a tool's, never a rule (§5b.4), and valid because the sinking never depends on play (D7, Q19). It is the match MatchSim.Create starts, moved on to that tick and live, standing on whichever of her faces are floors then (Faces, from her decks), every seat stood on dry footing: on its own spawn where that is dry, else on the dry floors, highest in the world first, each taking its turn, a body's width apart along it. Nothing else of the time before is made up: railings whole, crates as loaded. A snapshot (D5), which a host and its client start from as from any other.
pub struct MatchJump;

impl MatchJump {
    /// Seats sharing one floor stand this far apart along her, in metres.
    pub const APART: f64 = 0.9;

    /// The snapshot of a config's match jumped to a tick: once she has broken (SH33), each seat on the piece of her its spawn stands over — the aft one, where it stands in a gap between two — on that piece's own floors.
    pub fn snapshot(config: &Arc<MatchConfig>, tick: i32) -> Arc<Snapshot> {
        todo!()
    }
}
