//! A match plays the same whatever spreads its seats: in order, or over pools of any size.

use shoal_jobs::JobPool;
use std::sync::Arc;

fn play_on(ship: &str, seats: usize, threads: Option<usize>, ticks: i32) -> String {
    let config = crate::config(ship, 1701, seats);
    let pool = threads.map(|n| Arc::new(JobPool::new(n)));
    let mut runner = bots::bots_only(&config, pool.as_ref());
    runner.run(ticks);
    format!("{} {}", runner.tick(), runner.digest.hex())
}

fn play(threads: Option<usize>, ticks: i32) -> String {
    play_on("steamer", 8, threads, ticks)
}

#[test]
fn bots_side_by_side_play_the_match_they_play_in_turn() {
    let ticks = 30 * 60;
    let in_order = play(None, ticks);
    for threads in [1, 3, 8] {
        assert_eq!(play(Some(threads), ticks), in_order, "{threads} threads");
    }
}

/// Past the countdown and, on most, her hit.
#[test]
fn every_ship_plays_the_same_in_turn_and_side_by_side() {
    let ticks = 30 * 40;
    let fleet = sim::fleet::Fleet::new(&bots::data_root(), None).names();
    assert!(fleet.len() >= 7, "the fleet: {fleet:?}");
    let runs = fleet.iter().map(|ship| {
        Box::new(move || {
            let in_order = play_on(ship, 4, None, ticks);
            assert_eq!(play_on(ship, 4, Some(3), ticks), in_order, "{ship}");
        }) as Box<dyn FnOnce() + Send>
    });
    crate::side_by_side(runs.collect());
}
