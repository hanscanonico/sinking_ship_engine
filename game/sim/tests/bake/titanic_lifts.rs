//! Her lifts on a night of hers: they go their rounds till the sea or the dark stops them.

use crate::common::sinking as data;
use sim::{SinkSchedule, Ticks};

/// A hit that leaves her generators running for minutes.
const SEED: i64 = 2;

#[test]
fn each_runs_on_after_the_hit_and_stops_for_good_at_a_landing_with_its_gate_open() {
    let scenario = data::scenario("titanic_open_sea");
    let config = data::config(2, Some(scenario), SEED, Some(data::layout("titanic")));
    let schedule = SinkSchedule::for_match(&config, None);
    let lifts = &config.ship.lifts;
    assert_eq!(lifts.len(), 4, "three first-class, one second-class");
    let end = schedule.end_tick();
    let mut last_moved = vec![-1; lifts.len()];
    let mut stands = schedule.pose_at(0).lifts.clone();
    for tick in (Ticks::RATE..=end).step_by(Ticks::RATE as usize) {
        let now = schedule.pose_at(tick).lifts.clone();
        for (moved, (was, is)) in last_moved.iter_mut().zip(stands.iter().zip(&now)) {
            if was.floor != is.floor {
                *moved = tick;
            }
        }

        stands = now;
    }

    for ((lift, moved), stands) in lifts.iter().zip(last_moved).zip(stands) {
        let name = &lift.name;
        assert!(moved > schedule.hit_tick(), "{name} runs on after the hit");
        assert!(moved < end / 2, "{name} stops long before she is gone");
        assert_eq!(stands.shut, 0.0, "{name}'s gate stands open");
        let landing = stands.landing.expect("at a landing");
        assert_eq!(stands.floor, lift.landings[landing], "{name}");
    }
}
