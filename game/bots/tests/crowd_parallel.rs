//! A crowd plays the same on one worker or many (ADR 0015): the bots' shared finds, the order
//! the heaviest seats are handed out in and the sight lines asked cell by cell leave every
//! answer as it was, so a Titanic of 8 or 128 seats comes to one digest on a pool of 1 thread
//! and on one of 18.

use shoal_jobs::JobPool;
use std::sync::Arc;

fn play(seats: usize, threads: usize, ticks: i32) -> String {
    let config = bots::config("titanic", 1701, seats);
    let pool = Arc::new(JobPool::new(threads));
    let mut runner = bots::bots_only(&config, Some(&pool));
    runner.run(ticks);
    format!("{} {}", runner.tick(), runner.digest.hex())
}

#[test]
fn eight_bots_on_her_play_the_same_on_1_thread_or_18() {
    let ticks = 30 * 60;
    assert_eq!(play(8, 1, ticks), play(8, 18, ticks));
}

#[test]
#[cfg_attr(
    debug_assertions,
    ignore = "128 bots for 45 s of match: run with --release"
)]
fn a_crowd_of_128_plays_the_same_on_1_thread_or_18() {
    // Past her hit (10 to 40 s after the start), when her flooding's cells first come into
    // every bot's floors and the bots share what they make of them.
    let ticks = 30 * 45;
    assert_eq!(play(128, 1, ticks), play(128, 18, ticks));
}
