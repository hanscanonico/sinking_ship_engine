//! A replay's moment dumped (`bots::dump`, `replay_check --dump-at`): moments read as the game's
//! `--at` reads them, and shadow bots that think what the match's bots thought.

use bots::dump::{self, moment, moments};
use shoal_jobs::JobPool;
use sim::input_source::IdleSource;
use sim::match_runner::MatchRunner;
use sim::match_sim::MatchSim;
use std::sync::Arc;

#[test]
fn moments_read_as_the_games_at_or_by_tick() {
    assert_eq!(moment("01:01.5"), Ok(1845));
    assert_eq!(moment("61.5"), Ok(1845));
    assert_eq!(moment("1:00:00"), Ok(108_000));
    assert_eq!(moment("tick:900"), Ok(900));
    assert!(moment("soon").is_err());
    assert!(moment("tick:-1").is_err());
    assert_eq!(moments("1:00..1:01", 15), Ok(vec![1800, 1815, 1830]));
    assert_eq!(moments("tick:10..tick:20", 7), Ok(vec![10, 17]));
    assert!(moments("1:01..1:00", 15).is_err());
}

/// A match whose seat 0 stands idle and the rest are bots, played again from its log with a
/// shadow bot beside every seat: each bot's shadow sends what was played, seat 0's does not;
/// the match plays to the same digest, and its moment is JSON.
#[test]
fn shadow_bots_think_what_the_bots_played() {
    let ticks = 30 * 30;
    let config = bots::config("tug", 1701, 4);
    let pool = Arc::new(JobPool::new(2));
    let mut played = bots::with_seats(&config, &pool, vec![(0, Box::new(IdleSource))]);
    played.run(ticks);
    let log = Arc::new(played.input_log.clone());

    let seats: Vec<i32> = (0..config.seats).collect();
    let (sources, thoughts) = dump::shadowed(&config, log.replay_sources(), &seats);
    let mut again = MatchRunner::new(MatchSim::create(&config), sources);
    again.run(ticks);
    assert_eq!(again.digest.hex(), played.digest.hex());

    let thought = |seat: usize| *thoughts[seat].as_ref().unwrap().lock().unwrap();
    assert_eq!(thought(0).differs_from, Some(0), "an idle seat is no bot");
    for seat in 1..config.seats as usize {
        assert_eq!(thought(seat).differs_from, None, "seat {seat}");
    }

    let text = dump::moment_json(&again.sim, &[], &thoughts);
    let json: serde_json::Value = serde_json::from_str(&text).expect("JSON");
    assert_eq!(json["tick"], ticks);
    let seats = json["seats"].as_array().unwrap();
    assert_eq!(seats.len(), config.seats as usize);
    assert_eq!(seats[0]["bot"]["played_as_bot"], false);
    assert_eq!(seats[1]["bot"]["played_as_bot"], true);
    assert!(seats[1]["bot"]["intent"].is_string());

    let one = dump::moment_json(&again.sim, &[2], &[]);
    let json: serde_json::Value = serde_json::from_str(&one).expect("JSON");
    assert_eq!(json["seats"][0]["seat"], 2);
    assert!(json["seats"][0]["bot"].is_null());
}
