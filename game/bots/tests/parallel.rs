//! A match plays the same whatever spreads its seats: in order, or over pools of any size.

use shoal_jobs::JobPool;
use std::sync::Arc;

fn play(threads: Option<usize>, ticks: i32) -> String {
    let config = bots::config("steamer", 1701, 8);
    let pool = threads.map(|n| Arc::new(JobPool::new(n)));
    let mut runner = bots::bots_only(&config, pool.as_ref());
    runner.run(ticks);
    format!("{} {}", runner.tick(), runner.digest.hex())
}

#[test]
fn bots_side_by_side_play_the_match_they_play_in_turn() {
    let ticks = 30 * 60;
    let in_order = play(None, ticks);
    for threads in [1, 3, 8] {
        assert_eq!(play(Some(threads), ticks), in_order, "{threads} threads");
    }
}
