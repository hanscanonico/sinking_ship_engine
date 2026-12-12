//! What the whole-sim tests share: the goldens and a SHA-256 for the tables that hash.

#![allow(dead_code, reason = "each test takes its own part of what they share")]

pub mod bots;
pub mod deck;
pub mod flooding;
pub mod golden_text;
pub mod matches;
pub mod sims;
pub mod sinking;
pub mod snapshots;
pub mod titanic_scale;
pub mod whole_matches;

use std::cell::Cell;
use std::path::PathBuf;

/// The crate's folder.
pub fn manifest_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

thread_local! {
    /// Whether this thread's test reads the reference's data (`on_reference`).
    static ON_REFERENCE: Cell<bool> = const { Cell::new(false) };
}

/// The data folder this thread's test reads: the game's (`data/`), or within `on_reference`
/// the reference's as the Unity port shipped it (ADR 0117).
pub fn data_root() -> PathBuf {
    if ON_REFERENCE.get() {
        reference_root()
    } else {
        manifest_dir().join("../../data")
    }
}

/// The Unity port's `Data/` as this repo took it, frozen (ADR 0117): never edited, so the
/// goldens of `tests/golden/` keep the fleet they were answered on.
pub fn reference_root() -> PathBuf {
    manifest_dir().join("tests/fixtures/reference")
}

/// Runs a test's body with every data helper on this thread reading the reference's data
/// (ADR 0117): a test held to `tests/golden/` runs in it.
pub fn on_reference<T>(body: impl FnOnce() -> T) -> T {
    struct Back(bool);
    impl Drop for Back {
        fn drop(&mut self) {
            ON_REFERENCE.set(self.0);
        }
    }
    let _back = Back(ON_REFERENCE.replace(true));
    body()
}

/// Holds a text to `tests/golden/NAME.txt`, the reference's answer, to the byte (C#'s
/// `Goldens.Check`). On a difference it names the first line that parts, and writes the text
/// worked out beside the target folder for a diff.
pub fn check_golden(golden: &str, text: &str) {
    check_text(&manifest_dir().join("tests/golden"), golden, text);
}

/// Where the bots' own goldens are (ADR 0059): answers that hang on what the bots decide.
pub fn ours_dir() -> PathBuf {
    manifest_dir().join("tests/ours")
}

/// Whether this run writes the bots' own goldens anew (`REWRITE_OURS=1`) rather than holding to them.
#[expect(
    clippy::disallowed_methods,
    reason = "the test's, not a match's: it chooses to write or to check"
)]
pub fn rewriting_ours() -> bool {
    std::env::var("REWRITE_OURS").is_ok_and(|value| value == "1")
}

/// The lines of `tests/ours/NAME.txt`.
pub fn ours_lines(golden: &str) -> Vec<String> {
    let path = ours_dir().join(format!("{golden}.txt"));
    std::fs::read_to_string(&path)
        .unwrap_or_else(|error| panic!("{}: {error}", path.display()))
        .lines()
        .map(str::to_string)
        .collect()
}

/// Writes `tests/ours/NAME.txt` anew, as `REWRITE_OURS=1` asks.
pub fn write_ours(golden: &str, text: &str) {
    let path = ours_dir().join(format!("{golden}.txt"));
    std::fs::write(&path, text).unwrap_or_else(|error| panic!("{}: {error}", path.display()));
    eprintln!("rewrote {}", path.display());
}

/// Holds a text to `tests/ours/NAME.txt`, one of the bots' own goldens, to the byte; with
/// `REWRITE_OURS=1` it writes the text there instead.
pub fn check_ours(golden: &str, text: &str) {
    if rewriting_ours() {
        write_ours(golden, text);
        return;
    }

    check_text(&ours_dir(), golden, text);
}

fn check_text(folder: &std::path::Path, golden: &str, text: &str) {
    let path = folder.join(format!("{golden}.txt"));
    let recorded = std::fs::read_to_string(&path)
        .unwrap_or_else(|error| panic!("{}: {error}", path.display()));
    if text == recorded {
        return;
    }

    let worked = manifest_dir()
        .join("../../target")
        .join(format!("{golden}.worked.txt"));
    let _ = std::fs::write(&worked, text);
    let mut ours = text.lines();
    let mut theirs = recorded.lines();
    let mut line = 1;
    loop {
        match (ours.next(), theirs.next()) {
            (Some(a), Some(b)) if a == b => line += 1,
            (a, b) => panic!(
                "{golden}.txt parts at line {line}:\n  worked:   {a:?}\n  recorded: {b:?}\n(the whole text is in {})",
                worked.display()
            ),
        }
    }
}

/// A double's bits in sixteen hexadecimal digits, as the goldens write one.
pub fn hex(value: f64) -> String {
    format!("{:016x}", value.to_bits())
}

/// SHA-256 (FIPS 180-4), for the tables a golden holds by their hash.
pub fn sha256(message: &[u8]) -> [u8; 32] {
    const K: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4,
        0xab1c5ed5, 0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe,
        0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f,
        0x4a7484aa, 0x5cb0a9dc, 0x76f988da, 0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7,
        0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967, 0x27b70a85, 0x2e1b2138, 0x4d2c6dfc,
        0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b,
        0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070, 0x19a4c116,
        0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
        0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7,
        0xc67178f2,
    ];
    let mut h: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
        0x5be0cd19,
    ];

    let mut padded = message.to_vec();
    padded.push(0x80);
    while padded.len() % 64 != 56 {
        padded.push(0);
    }
    padded.extend_from_slice(&((message.len() as u64) * 8).to_be_bytes());

    for block in padded.chunks(64) {
        let mut w = [0u32; 64];
        for (i, word) in block.chunks(4).enumerate() {
            w[i] = u32::from_be_bytes([word[0], word[1], word[2], word[3]]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }

        let mut v = h;
        for i in 0..64 {
            let s1 = v[4].rotate_right(6) ^ v[4].rotate_right(11) ^ v[4].rotate_right(25);
            let ch = (v[4] & v[5]) ^ (!v[4] & v[6]);
            let t1 = v[7]
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(K[i])
                .wrapping_add(w[i]);
            let s0 = v[0].rotate_right(2) ^ v[0].rotate_right(13) ^ v[0].rotate_right(22);
            let maj = (v[0] & v[1]) ^ (v[0] & v[2]) ^ (v[1] & v[2]);
            let t2 = s0.wrapping_add(maj);
            v[7] = v[6];
            v[6] = v[5];
            v[5] = v[4];
            v[4] = v[3].wrapping_add(t1);
            v[3] = v[2];
            v[2] = v[1];
            v[1] = v[0];
            v[0] = t1.wrapping_add(t2);
        }

        for (state, worked) in h.iter_mut().zip(v) {
            *state = state.wrapping_add(worked);
        }
    }

    let mut digest = [0u8; 32];
    for (i, word) in h.iter().enumerate() {
        digest[i * 4..i * 4 + 4].copy_from_slice(&word.to_be_bytes());
    }

    digest
}
