//! The digest of a match (D4): the snapshot, walked through its records' field tables
//! (SnapshotField) and each field rounded at its kind's quantum, folded in every Rate ticks and
//! at the end. A field is in unless its row leaves it out, with its reason. Same seed + same
//! input log on the same build and platform ⇒ the same digest. A record of a list the last
//! snapshot folded in shared — a crate at rest, the same entry from snapshot to snapshot
//! (PropState.ToDict) — is its text again, unwalked. The text a fold hashes — the digest so
//! far, then the snapshot's — is written into one kept from fold to fold, and read into bytes
//! kept too: a liner's is a hundred thousand characters, and each copy of it was garbage.
//!
//! Ported from the C# `SnapshotDigest.cs`; bodies are `todo!()` until its work package
//! (docs/port-plan.md) fills them.

use crate::snapshot_field::Snapshot;
use indexmap::IndexMap;
use std::sync::Arc;

/// The records of a list last folded in, and their text.
#[derive(Clone, Debug)]
struct Told {
    pub were: Vec<Arc<Snapshot>>,
    pub was: Vec<String>,
}

impl Told {
    pub fn new(were: Vec<Arc<Snapshot>>, was: Vec<String>) -> Self {
        todo!()
    }
}

/// The digest of a match (D4): the snapshot, walked through its records' field tables (SnapshotField) and each field rounded at its kind's quantum, folded in every Rate ticks and at the end. A field is in unless its row leaves it out, with its reason. Same seed + same input log on the same build and platform ⇒ the same digest. A record of a list the last snapshot folded in shared — a crate at rest, the same entry from snapshot to snapshot (PropState.ToDict) — is its text again, unwalked. The text a fold hashes — the digest so far, then the snapshot's — is written into one kept from fold to fold, and read into bytes kept too: a liner's is a hundred thousand characters, and each copy of it was garbage.
#[derive(Clone, Debug)]
pub struct SnapshotDigest {
    hash: String,
    /// Per list of records, by its key: the records last folded in, and their text.
    texts: IndexMap<String, Told>,
    /// The text a fold hashes, and its characters and its UTF-8 bytes as they are hashed.
    text: String,
    chars: Vec<char>,
    bytes: Vec<u8>,
}

impl SnapshotDigest {
    /// Folds a snapshot in when its tick is on the digest's beat, or when final says it is the match's last.
    /// C# defaults: final = false.
    pub fn add(&mut self, snapshot: &Snapshot, final_: bool) {
        todo!()
    }

    pub fn hex(&self) -> &str {
        todo!()
    }

    /// A snapshot's digested fields, each at its quantum, as text.
    pub fn quantized(snapshot: &Snapshot) -> String {
        todo!()
    }
}
