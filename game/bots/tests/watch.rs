//! The match's invariants as the watcher tells them, on matches set up wrong on purpose (ADR 0140).

use bots::checks::{self, OFF_FLOOR_TICKS};
use bots::watch::{Finding, Kind, Severity, Watcher, What};
use sim::match_runner::MatchRunner;
use sim::match_state::MatchPhase;
use sim::player_state::PlayerBody;
use sim::vec3::Vec3;

fn tug() -> MatchRunner {
    bots::bots_only(&crate::config("tug", 1701, 4), None)
}

fn past_countdown() -> MatchRunner {
    let mut runner = tug();
    while runner.sim.state.phase == MatchPhase::Countdown {
        runner.step();
    }
    runner
}

/// A seat on its feet, on its floor, its eye clear: the one each test sets wrong.
fn standing(runner: &MatchRunner) -> usize {
    let sim = &runner.sim;
    let mut eyes = checks::EyeCheck::new();
    sim.state
        .seats
        .iter()
        .position(|p| {
            p.body == PlayerBody::Grounded
                && !p.is_climbing()
                && checks::off_floor(sim, p).is_none()
                && eyes.check(sim, p).is_none()
        })
        .expect("a seat standing")
}

fn of(found: &[Finding], kind: Kind, seat: usize) -> Vec<Finding> {
    found
        .iter()
        .filter(|f| f.kind() == kind && f.seat == seat as i32)
        .cloned()
        .collect()
}

#[test]
fn a_clean_match_watched_to_its_end_tells_nothing() {
    let mut runner = tug();
    let mut watcher = Watcher::new(&runner.sim.config);
    let mut found = Vec::new();
    while !runner.is_over() {
        runner.step();
        found.extend(watcher.watch(&runner.sim));
    }
    let words: Vec<String> = found.iter().map(Finding::detail).collect();
    assert!(found.is_empty(), "{words:?}");
    assert!(watcher.eye_places().is_empty());
    assert!(
        runner.sim.state.winner() >= 0,
        "won, so its epilogue watched"
    );
}

#[test]
fn feet_off_their_floor_tell_once_a_run_on_its_last_tick() {
    let mut runner = past_countdown();
    let seat = standing(&runner);
    let mut watcher = Watcher::new(&runner.sim.config);
    let stood = runner.sim.state.seats[seat].pos;
    runner.sim.state.seats[seat].pos = stood + Vec3::new(0.0, 2.0, 0.0);
    for _ in 1..OFF_FLOOR_TICKS {
        assert!(of(&watcher.watch(&runner.sim), Kind::OffFloor, seat).is_empty());
    }
    let tripped = of(&watcher.watch(&runner.sim), Kind::OffFloor, seat);
    assert_eq!(tripped.len(), 1, "on tick {OFF_FLOOR_TICKS} of the run");
    let f = &tripped[0];
    assert_eq!(f.severity(), Severity::Hard);
    assert_eq!(f.tick, runner.sim.state.tick - 1);
    let What::OffFloor { why, place } = &f.what else {
        panic!("{:?}", f.what)
    };
    assert!(why.contains("off its surface"), "{why}");
    assert!(place.starts_with("pos=("), "{place}");
    assert!(f.detail().contains(&format!("for {OFF_FLOOR_TICKS} ticks")));
    for _ in 0..OFF_FLOOR_TICKS {
        assert!(
            of(&watcher.watch(&runner.sim), Kind::OffFloor, seat).is_empty(),
            "once a run"
        );
    }
}

#[test]
fn a_tick_back_on_its_floor_starts_the_run_again() {
    let mut runner = past_countdown();
    let seat = standing(&runner);
    let mut watcher = Watcher::new(&runner.sim.config);
    let stood = runner.sim.state.seats[seat].pos;
    let lifted = stood + Vec3::new(0.0, 2.0, 0.0);
    runner.sim.state.seats[seat].pos = lifted;
    for _ in 1..OFF_FLOOR_TICKS {
        watcher.watch(&runner.sim);
    }
    runner.sim.state.seats[seat].pos = stood;
    assert!(of(&watcher.watch(&runner.sim), Kind::OffFloor, seat).is_empty());
    runner.sim.state.seats[seat].pos = lifted;
    for _ in 1..OFF_FLOOR_TICKS {
        assert!(of(&watcher.watch(&runner.sim), Kind::OffFloor, seat).is_empty());
    }
    assert_eq!(
        of(&watcher.watch(&runner.sim), Kind::OffFloor, seat).len(),
        1
    );
}

#[test]
fn a_seat_outside_her_decks_tells_every_tick_its_run_counted() {
    let mut runner = past_countdown();
    let seat = standing(&runner);
    let mut watcher = Watcher::new(&runner.sim.config);
    let hull = watcher.hull();
    let stood = runner.sim.state.seats[seat].pos;
    let end = hull.end();
    runner.sim.state.seats[seat].pos = Vec3::new(end.x + 5.0, stood.y, end.y + 5.0);
    let runs = |found: Vec<Finding>| -> Vec<(i32, String)> {
        of(&found, Kind::OutsideHull, seat)
            .iter()
            .map(|f| match f.what {
                What::OutsideHull { metres, run, .. } => (run, format!("{metres:.2}")),
                _ => unreachable!(),
            })
            .collect()
    };
    let five = |run| vec![(run, "5.00".to_owned())];
    assert_eq!(runs(watcher.watch(&runner.sim)), five(1));
    assert_eq!(runs(watcher.watch(&runner.sim)), five(2));
    runner.sim.state.seats[seat].pos = stood;
    assert!(runs(watcher.watch(&runner.sim)).is_empty());
    runner.sim.state.seats[seat].pos = Vec3::new(end.x + 5.0, stood.y, end.y + 5.0);
    let again = watcher.watch(&runner.sim);
    assert_eq!(runs(again.clone()), five(1), "a new run");
    let f = &of(&again, Kind::OutsideHull, seat)[0];
    assert_eq!(f.severity(), Severity::Hard);
    assert!(f.detail().starts_with("5.00 m outside her hull, pos=("));
}

#[test]
fn nothing_of_a_seat_is_told_in_the_countdown() {
    let mut runner = tug();
    runner.step();
    assert_eq!(runner.sim.state.phase, MatchPhase::Countdown);
    let seat = standing(&runner);
    let mut watcher = Watcher::new(&runner.sim.config);
    let stood = runner.sim.state.seats[seat].pos;
    let end = watcher.hull().end();
    runner.sim.state.seats[seat].pos = Vec3::new(end.x + 5.0, stood.y + 2.0, end.y + 5.0);
    assert!(!watcher.in_play(&runner.sim, &runner.sim.state.seats[seat]));
    for _ in 0..2 * OFF_FLOOR_TICKS {
        let found = watcher.watch(&runner.sim);
        assert!(found.is_empty(), "{:?}", found[0].what);
    }
    runner.sim.state.phase = MatchPhase::Live;
    assert!(watcher.in_play(&runner.sim, &runner.sim.state.seats[seat]));
    let mut found = Vec::new();
    for _ in 0..OFF_FLOOR_TICKS {
        found.extend(watcher.watch(&runner.sim));
    }
    assert_eq!(
        of(&found, Kind::OutsideHull, seat).len(),
        OFF_FLOOR_TICKS as usize
    );
    assert_eq!(
        of(&found, Kind::OffFloor, seat).len(),
        1,
        "counted from live"
    );
}

#[test]
fn only_the_eye_in_her_solids_is_soft() {
    let kinds = [
        Kind::NonFinite,
        Kind::LeftWorld,
        Kind::OutsideHull,
        Kind::OffFloor,
        Kind::EyeInSolid,
        Kind::Knockouts,
        Kind::Epilogue,
    ];
    let soft: Vec<&str> = kinds
        .iter()
        .filter(|k| k.severity() == Severity::Soft)
        .map(|k| k.name())
        .collect();
    assert_eq!(soft, ["eye_in_solid"]);
}

#[test]
fn an_out_seat_stays_out_its_tick_and_place_sound() {
    let mut runner = past_countdown();
    let seat = standing(&runner);
    let mut watcher = Watcher::new(&runner.sim.config);
    let tick = runner.sim.state.tick - 1;
    let mut told = |body, out_tick, place| -> Vec<String> {
        let p = &mut runner.sim.state.seats[seat];
        (p.body, p.out_tick, p.place) = (body, out_tick, place);
        let found = watcher.watch(&runner.sim);
        let mine = of(&found, Kind::Knockouts, seat);
        mine.iter().map(Finding::detail).collect()
    };
    let (out, up) = (PlayerBody::Out, PlayerBody::Grounded);
    assert!(told(out, tick, 4).is_empty());
    assert!(told(out, tick, 4).is_empty());
    let moved = format!("out_tick moved from {tick} to {}", tick - 1);
    assert_eq!(told(out, tick - 1, 4), [moved], "told once");
    assert!(told(out, tick - 1, 4).is_empty());
    assert_eq!(told(up, -1, 0), ["came back from out"]);
    assert!(told(up, -1, 0).is_empty());
    for (at, place) in [(-1, 4), (tick + 1, 4), (tick, 0), (tick, 5)] {
        let words = format!("out with out_tick={at} place={place}");
        assert_eq!(told(out, at, place), [words]);
        told(up, -1, 0);
    }
}

#[test]
fn a_seat_far_off_her_has_left_the_world_and_nothing_else() {
    let mut runner = past_countdown();
    let seat = standing(&runner);
    let mut watcher = Watcher::new(&runner.sim.config);
    runner.sim.state.seats[seat].pos = Vec3::new(5000.0, 0.0, 0.0);
    assert!(!watcher.in_play(&runner.sim, &runner.sim.state.seats[seat]));
    let found = watcher.watch(&runner.sim);
    let mine: Vec<Kind> = found
        .iter()
        .filter(|f| f.seat == seat as i32)
        .map(Finding::kind)
        .collect();
    assert_eq!(mine, [Kind::LeftWorld]);
}
