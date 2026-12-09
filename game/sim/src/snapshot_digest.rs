//! The digest of a match (D4): the snapshot, walked through its records' field tables
//! (SnapshotField) and each field rounded at its kind's quantum, folded in every Rate ticks and
//! at the end. A field is in unless its row leaves it out, with its reason. Same seed + same
//! input log on the same build and platform ⇒ the same digest. A record of a list the last
//! snapshot folded in shared — a crate at rest, the same entry from snapshot to snapshot
//! (PropState.ToDict) — is its text again, unwalked. The text a fold hashes — the digest so
//! far, then the snapshot's — is written into one kept from fold to fold, and read into bytes
//! kept too: a liner's is a hundred thousand characters, and each copy of it was garbage.
//!
//! Ported from the C# `SnapshotDigest.cs`. C# hashes with .NET's SHA256; the sim has no
//! crate for it, so `sha256` below is FIPS 180-4 written out. A Rust `String` is UTF-8
//! already, so C#'s char and byte buffers are the kept `text` itself.

use crate::match_state::MatchState;
use crate::snapshot_field::field;
use crate::snapshot_field::Kind;
use crate::snapshot_field::Row;
use crate::snapshot_field::SnapValue;
use crate::snapshot_field::Snapshot;
use crate::snapshot_field::SnapshotField;
use crate::ticks::Ticks;
use indexmap::IndexMap;
use std::fmt::Write;
use std::sync::Arc;

/// The digest as it stood once a tick was stepped: what a replay keeps to tell, played again,
/// where it stopped making the match it recorded (ADR 0057).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Checkpoint {
    pub tick: i32,
    pub digest: String,
}

/// The records of a list last folded in, and their text.
#[derive(Clone, Debug)]
struct Told {
    pub were: Arc<Vec<Arc<Snapshot>>>,
    pub was: Vec<String>,
}

impl Told {
    pub fn new(were: Arc<Vec<Arc<Snapshot>>>, was: Vec<String>) -> Self {
        Told { were, was }
    }
}

/// The digest of a match (D4): the snapshot, walked through its records' field tables (SnapshotField) and each field rounded at its kind's quantum, folded in every Rate ticks and at the end. A field is in unless its row leaves it out, with its reason. Same seed + same input log on the same build and platform ⇒ the same digest. A record of a list the last snapshot folded in shared — a crate at rest, the same entry from snapshot to snapshot (PropState.ToDict) — is its text again, unwalked. The text a fold hashes — the digest so far, then the snapshot's — is written into one kept from fold to fold, and read into bytes kept too: a liner's is a hundred thousand characters, and each copy of it was garbage.
#[derive(Clone, Debug, Default)]
pub struct SnapshotDigest {
    hash: String,
    /// Per list of records, by its key: the records last folded in, and their text.
    texts: IndexMap<String, Told>,
    /// The text a fold hashes.
    text: String,
}

impl SnapshotDigest {
    /// How often a runner keeps a checkpoint of the digest: every ten seconds, on a fold.
    pub const CHECKPOINT_TICKS: i32 = 10 * Ticks::RATE;

    pub fn new() -> Self {
        SnapshotDigest::default()
    }

    /// Folds a snapshot in when its tick is on the digest's beat, or when final says it is the match's last.
    /// C# defaults: final = false.
    pub fn add(&mut self, snapshot: &Snapshot, final_: bool) {
        if final_ || field(snapshot, "tick").as_i32() % Ticks::RATE == 0 {
            let mut text = std::mem::take(&mut self.text);
            text.clear();
            text.push_str(&self.hash);
            Self::record(&mut text, MatchState::fields(), snapshot, &mut self.texts);
            self.hash = sha256_hex(text.as_bytes());
            self.text = text;
        }
    }

    pub fn hex(&self) -> &str {
        &self.hash
    }

    /// A snapshot's digested fields, each at its quantum, as text.
    pub fn quantized(snapshot: &Snapshot) -> String {
        let mut text = String::new();
        Self::record(
            &mut text,
            MatchState::fields(),
            snapshot,
            &mut IndexMap::new(),
        );
        text
    }

    /// A record's digested fields in fields' order, as text, onto text; texts the lists of
    /// records last made text, by key, and where this one's go.
    fn record(
        text: &mut String,
        fields: &[Row],
        record: &Snapshot,
        texts: &mut IndexMap<String, Told>,
    ) {
        text.push('(');
        let mut first = true;
        for row in fields {
            if SnapshotField::digested(row) {
                if !first {
                    text.push(',');
                }

                first = false;
                Self::field(text, row, field(record, row.key.unwrap_or(row.name)), texts);
            }
        }

        text.push(')');
    }

    /// A record of a list's own text, as Record writes it: what the next fold may take again.
    fn record_text(fields: &[Row], record: &Snapshot) -> String {
        let mut text = String::new();
        Self::record(&mut text, fields, record, &mut IndexMap::new());
        text
    }

    fn field(text: &mut String, row: &Row, value: &SnapValue, texts: &mut IndexMap<String, Told>) {
        let kind = row.kind;
        match kind {
            Kind::Bool => {
                text.push_str(if value.as_bool() { "1" } else { "0" });
                return;
            }
            Kind::Ints => {
                text.push('[');
                let mut first = true;
                for whole in value.as_ints().iter() {
                    if !first {
                        text.push(',');
                    }

                    first = false;
                    write!(text, "{whole}").expect("text");
                }

                text.push(']');
                return;
            }
            Kind::Records => {
                let key = row.name;
                let entries = value.as_records();
                let last = texts.get(key);
                let mut records: Vec<String> = Vec::with_capacity(entries.len());
                for (index, entry) in entries.iter().enumerate() {
                    match last {
                        Some(last)
                            if index < last.were.len() && Arc::ptr_eq(&last.were[index], entry) =>
                        {
                            records.push(last.was[index].clone());
                        }
                        _ => records.push(Self::record_text(row.fields.expect("a table"), entry)),
                    }
                }

                text.push('[');
                for told in &records {
                    text.push_str(told);
                }

                text.push(']');
                texts.insert(key.to_string(), Told::new(entries.clone(), records));
                return;
            }
            _ => {}
        }

        if !SnapshotField::quantized(kind) {
            Self::plain(text, value);
            return;
        }

        let quanta = match value {
            SnapValue::Double(number) => SnapshotField::quanta(kind, *number),
            SnapValue::Vec3(vector) => SnapshotField::quanta_vec3(kind, *vector),
            other => SnapshotField::quanta_double(kind, other.as_amounts()),
        };
        if SnapshotField::quanta_count(kind) == 1 {
            write!(text, "{}", quanta[0]).expect("text");
            return;
        }

        text.push('[');
        for (index, whole) in quanta.iter().enumerate() {
            if index != 0 {
                text.push(',');
            }

            write!(text, "{whole}").expect("text");
        }

        text.push(']');
    }

    /// A whole number or a name as text, the same on every machine.
    fn plain(text: &mut String, value: &SnapValue) {
        match value {
            SnapValue::Int(whole) => write!(text, "{whole}").expect("text"),
            SnapValue::Long(wide) => write!(text, "{wide}").expect("text"),
            SnapValue::Name(name) => text.push_str(name),
            other => panic!("snapshot digest: nothing writes a {other:?}"),
        }
    }
}

/// SHA-256's round constants (FIPS 180-4, 4.2.2).
const ROUND: [u32; 64] = [
    0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5,
    0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
    0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
    0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
    0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
    0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
    0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
    0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
];

/// A text's SHA-256 (FIPS 180-4), as sixty-four lowercase hexadecimal digits.
pub fn sha256_hex(bytes: &[u8]) -> String {
    let mut state: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
        0x5be0cd19,
    ];
    let whole = bytes.len() / 64;
    for block in bytes[..whole * 64].as_chunks::<64>().0 {
        compress(&mut state, block);
    }

    let rest = &bytes[whole * 64..];
    let mut tail = [0u8; 128];
    tail[..rest.len()].copy_from_slice(rest);
    tail[rest.len()] = 0x80;
    let tail_length = if rest.len() < 56 { 64 } else { 128 };
    let bits = (bytes.len() as u64).wrapping_mul(8);
    tail[tail_length - 8..tail_length].copy_from_slice(&bits.to_be_bytes());
    for block in tail[..tail_length].as_chunks::<64>().0 {
        compress(&mut state, block);
    }

    let mut hex = String::with_capacity(64);
    for word in state {
        write!(hex, "{word:08x}").expect("text");
    }

    hex
}

/// One 64-byte block into the state.
fn compress(state: &mut [u32; 8], block: &[u8]) {
    let mut schedule = [0u32; 64];
    for (index, word) in block.as_chunks::<4>().0.iter().enumerate() {
        schedule[index] = u32::from_be_bytes([word[0], word[1], word[2], word[3]]);
    }

    for index in 16..64 {
        let before = schedule[index - 15];
        let behind = schedule[index - 2];
        let small0 = before.rotate_right(7) ^ before.rotate_right(18) ^ (before >> 3);
        let small1 = behind.rotate_right(17) ^ behind.rotate_right(19) ^ (behind >> 10);
        schedule[index] = schedule[index - 16]
            .wrapping_add(small0)
            .wrapping_add(schedule[index - 7])
            .wrapping_add(small1);
    }

    let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut h] = *state;
    for index in 0..64 {
        let big1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
        let choose = (e & f) ^ (!e & g);
        let first = h
            .wrapping_add(big1)
            .wrapping_add(choose)
            .wrapping_add(ROUND[index])
            .wrapping_add(schedule[index]);
        let big0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
        let majority = (a & b) ^ (a & c) ^ (b & c);
        let second = big0.wrapping_add(majority);
        h = g;
        g = f;
        f = e;
        e = d.wrapping_add(first);
        d = c;
        c = b;
        b = a;
        a = first.wrapping_add(second);
    }

    for (word, add) in state.iter_mut().zip([a, b, c, d, e, f, g, h]) {
        *word = word.wrapping_add(add);
    }
}

#[cfg(test)]
mod tests {
    use super::sha256_hex;

    #[test]
    fn sha256_matches_the_standard_vectors() {
        assert_eq!(
            sha256_hex(b""),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
        assert_eq!(
            sha256_hex(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        assert_eq!(
            sha256_hex(b"abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq"),
            "248d6a61d20638b8e5c026930c3e6039a33ce45964ff2167f6ecedd419db06c1"
        );
        let million = vec![b'a'; 1_000_000];
        assert_eq!(
            sha256_hex(&million),
            "cdc76e5c9914fb9281a1c7e284d73e67f1809a48a497200e046d39ccc7112cd0"
        );
    }
}
