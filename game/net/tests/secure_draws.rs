//! SecureDrawsTests (from the Godot test_secure_draws.gd): a server's room codes come from
//! `SecureDraws` (SH12, R9): every number below a count comes up and none past it, a u32 spans
//! all 32 bits, and a generator that gives fewer bytes than asked draws nothing.

use net::{Draws, RoomCodec, SecureDraws};
use std::collections::BTreeSet;

const DRAWS: i32 = 2000;

#[test]
fn below_reaches_every_number_and_none_past() {
    let mut draws = SecureDraws::new();
    let count = RoomCodec::CODE_LETTERS.len() as i32;
    let seen: BTreeSet<i32> = (0..DRAWS).map(|_| draws.below(count)).collect();
    let every: BTreeSet<i32> = (0..count).collect();
    assert_eq!(seen, every, "every letter, and nothing else");
}

#[test]
fn u32_spans_32_bits() {
    let mut draws = SecureDraws::new();
    let mut lowest = SecureDraws::SPAN;
    let mut highest = -1;
    for _ in 0..DRAWS {
        let drawn = draws.u32();
        lowest = lowest.min(drawn);
        highest = highest.max(drawn);
    }

    assert!(lowest >= 0);
    assert!(highest < SecureDraws::SPAN);
    assert!(highest >= 1 << 31, "the top bit is drawn too");
}

#[test]
fn short_bytes_draw_nothing() {
    let mut draws = SecureDraws::with_bytes(|count| vec![0; count - 1]);
    assert_eq!(draws.u32(), -1);
    assert_eq!(draws.below(RoomCodec::CODE_LETTERS.len() as i32), -1);
}
