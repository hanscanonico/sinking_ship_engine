//! SinkPacingTests: the paced clock (Q20) — physics seconds to match seconds by how far she
//! has flooded, its phases' shares of the match's length, its limits and the plunge's least.
//! Every expected number is worked by hand from the default data: 900 s, phases at 0.3 and
//! 0.8, shares 25 / 50 / 25, the plunge the last 0.05 for 20 s at least, 0.15×…6×.

mod common;

use sim::sinking::{PacedClock, SinkPacing, SinkTimeline};

fn pacing() -> SinkPacing {
    SinkPacing::load_default(&common::data_root().to_string_lossy()).expect("the pacing")
}

/// The physics seconds she first holds each fortieth of her water, flooding evenly over some
/// seconds: the k-th at k/40 of them.
fn even(seconds: f64) -> Vec<f64> {
    let steps = SinkTimeline::SUNK_STEPS;
    (1..steps + 1)
        .map(|step| seconds * step as f64 / steps as f64)
        .collect()
}

fn near(actual: f64, expected: f64, what: &str) {
    assert!(
        (actual - expected).abs() <= 1e-6,
        "{what}: {actual} is not {expected}"
    );
}

#[test]
fn the_data_is_the_decided_pacing() {
    let pacing = pacing();
    assert!(pacing.problems().is_empty(), "the shared data is sound");
    assert_eq!(pacing.length, 900.0, "about 15 minutes");
    assert_eq!(
        [
            pacing.opening_until,
            pacing.middle_until,
            pacing.plunge_from
        ],
        [0.3, 0.8, 0.95]
    );
    assert_eq!([pacing.opening_share, pacing.middle_share], [0.25, 0.5]);
    assert_eq!(
        [pacing.slowest, pacing.fastest, pacing.plunge_least],
        [0.15, 6.0, 20.0]
    );
}

#[test]
fn an_hour_of_even_flooding_plays_in_fifteen_minutes() {
    let clock = pacing().clock_of(&even(3600.0));
    near(clock.match_of(1080.0), 225.0, "the opening, a quarter");
    near(clock.match_of(2880.0), 675.0, "the middle, half");
    near(clock.match_of(3600.0), 900.0, "gone at 15 minutes");
    near(clock.match_of(45.0), 45.0 / 4.8, "even inside a fortieth");
}

#[test]
fn a_slow_opening_runs_at_most_six_times_the_physics() {
    let clock = pacing().clock_of(&even(18000.0));
    near(clock.match_of(5400.0), 900.0, "realism over the length");
    near(clock.match_of(18000.0), 3000.0, "gone");
}

#[test]
fn a_rushed_sinking_runs_at_least_fifteen_hundredths_of_the_physics() {
    let clock = pacing().clock_of(&even(90.0));
    near(clock.match_of(27.0), 180.0, "the opening");
    near(clock.match_of(72.0), 480.0, "the middle");
    near(
        clock.match_of(90.0),
        600.0,
        "shorter than asked, never slower",
    );
}

#[test]
fn slow_then_fast_is_evened_out() {
    let mut sunk = vec![0.0; SinkTimeline::SUNK_STEPS as usize];
    let mut at = 0.0;
    for step in 1..SinkTimeline::SUNK_STEPS + 1 {
        at += if step <= 12 {
            300.0
        } else if step <= 32 {
            30.0
        } else {
            2.0
        };
        sunk[step as usize - 1] = at;
    }

    let clock = pacing().clock_of(&sunk);
    near(clock.match_of(3600.0), 600.0, "the opening, much sooner");
    near(clock.match_of(4200.0), 1050.0, "the middle, its half");
    near(
        clock.match_of(4216.0),
        1050.0 + (320.0 / 3.0),
        "the end, slowed far as it goes",
    );
    near(
        clock.match_of(4216.0) - clock.match_of(4212.0),
        80.0 / 3.0,
        "the plunge",
    );
}

#[test]
fn a_short_length_still_gives_the_plunge_twenty_seconds() {
    let mut pacing = pacing();
    pacing.length = 80.0;
    let clock = pacing.clock_of(&even(360.0));
    near(
        clock.match_of(360.0) - clock.match_of(342.0),
        20.0,
        "the plunge",
    );
}

#[test]
fn a_sinking_that_stops_keeps_its_last_pace() {
    let mut sunk = even(3600.0);
    for slot in sunk.iter_mut().skip(20) {
        *slot = -1.0;
    }

    let clock = pacing().clock_of(&sunk);
    near(
        clock.match_of(1800.0),
        225.0 + (8.0 * 22.5),
        "half her water",
    );
    near(clock.match_of(2200.0), 405.0 + 100.0, "on at 4×");
}

#[test]
fn no_flooding_is_the_physics_itself() {
    let clock = pacing().clock_of(&[]);
    assert_eq!(clock.match_of(1234.5), 1234.5, "one to one");
    assert_eq!(clock.physics_of(77.0), 77.0);
    assert_eq!(clock, PacedClock::even());
}

#[test]
fn match_time_reads_back_to_physics_time() {
    let clock = pacing().clock_of(&even(3600.0));
    for seconds in [0.0, 13.0, 1080.0, 2000.5, 3599.0, 3600.0, 4000.0] {
        near(clock.physics_of(clock.match_of(seconds)), seconds, "back");
    }
}

#[test]
fn its_problems() {
    let mut bad = pacing();
    bad.middle_until = 0.2;
    bad.slowest = 7.0;
    bad.length = 0.0;
    assert_eq!(
        bad.problems(),
        vec![
            "pacing: the length must be over 0",
            "pacing: the phases' marks must rise within 0…1",
            "pacing: the limits must run from over 0 up",
        ]
    );
}
