//! A whole bots' match fed through the HUD, the feed and the results, as the client feeds them.

use shell::knockout_feed::KnockoutFeed;
use shell::match_hud::{self, HudView, MatchHud};
use shell::match_results::{self, ResultsScreen};
use shell::session::{SessionPoints, SessionTally};
use shell::{KeyWords, Language, Seats, Words};
use sim::faces::Up;
use sim::match_args::RunMatch;
use sim::match_jump::MatchJump;
use sim::match_sim::MatchSim;
use sim::match_stats::MatchStats;
use sim::player_state::{Cause, PlayerBody};
use sim::sim_event::{EventKind, SimEvent};
use sim::snapshot_field::field;
use sim::vec3::Vec3;

#[test]
fn a_played_match_is_shown_fed_and_resulted() {
    let config = bots::config("steamer", 1701, 8);
    let mut runner = RunMatch::bots_only(&config);
    let lang = Language::english();
    let keys = KeyWords::keyboard(&lang);
    let seats = Seats::offline();
    let words = Words::new(&lang, &keys, &seats);
    let mut feed = KnockoutFeed::new();
    feed.setup(&words, config.seats);
    let mut hud = MatchHud::new();
    let mut stats = MatchStats::new(config.seats, config.countdown_ticks);
    let mut screen = ResultsScreen::default();
    let mut banners = Vec::new();
    let mut seat_outs = 0;
    let mut fed = 0;
    let mut out_plate = None;
    let max_ticks = 30 * 60 * 15;
    while !runner.is_over() && runner.tick() < max_ticks {
        let events = runner.step();
        stats.add(&events);
        seat_outs += events
            .iter()
            .filter(|e| e.kind == EventKind::SeatOut)
            .count();
        let snapshot = runner.snapshot.clone();
        feed.add(&words, Some(&runner.sim), &snapshot, &events);
        if events.iter().any(|e| e.kind == EventKind::SeatOut) {
            let newest = feed.lines().last().expect("a seat going out is posted");
            assert_eq!(newest.age, 0.0);
            fed += 1;
        }
        feed.tick(1.0 / 30.0);
        let view = HudView {
            eye_seat: 0,
            viewed: 0,
            ..HudView::default()
        };
        let tick = field(&snapshot, "tick").as_i32();
        if MatchHud::shown(&snapshot, &view) {
            let model = hud.model(&words, &runner.sim, &snapshot, &view);
            assert_eq!(model.tick, tick);
            assert!(
                model.seats_left.starts_with("Seats left "),
                "{}",
                model.seats_left
            );
            assert!(model.dials.heel_text.starts_with("Heel "));
            if !model.banner.is_empty() && banners.last() != Some(&model.banner) {
                banners.push(model.banner.clone());
            }
            if tick < config.countdown_ticks {
                assert!(
                    !model.countdown.is_empty()
                        && !model.goal.is_empty()
                        && !model.controls.is_empty()
                );
            }
            let mine_out = field(&field(&snapshot, "seats").as_records()[0], "out").as_bool();
            assert_eq!(
                model.readouts.is_some(),
                !mine_out,
                "the readouts are the eyes' while in"
            );
            for (free, ghost) in [(true, false), (false, true)] {
                let off = HudView {
                    free,
                    ghost,
                    ..view
                };
                let model = MatchHud::new().model(&words, &runner.sim, &snapshot, &off);
                assert!(model.readouts.is_none(), "not of the seat left");
                assert_eq!(model.veil, match_hud::Veil::default());
            }
            assert_eq!(
                !model.spectating.is_empty(),
                mine_out,
                "the line along the bottom once out"
            );
        }
        screen.update(
            tick as f64 / 30.0,
            match_results::out_due(Some(&stats), 0),
            stats.ended,
        );
        if screen.out_up() && out_plate.is_none() {
            out_plate = Some(words.out_plate(&stats, false));
        }
    }
    assert!(runner.is_over(), "the match ends within {max_ticks} ticks");
    assert!(stats.ended);
    assert!(seat_outs >= 7, "every seat but at most one goes out");
    assert!(fed >= 1, "the feed posts the seats going out");
    assert!(!banners.is_empty(), "her sinking's phases are bannered");
    assert!(screen.shown(), "the results are up once it is over");
    let mut session = SessionTally::new(SessionPoints::load(&std::path::PathBuf::from(
        bots::data_root(),
    )));
    session.begin(config.seats, false);
    session.count(&stats, &match_results::session_names(stats.seats.len()));
    session.begin(config.seats, true);
    session.count(&stats, &match_results::session_names(stats.seats.len()));
    let results = words.results(&runner.sim, &stats, Some(&session), false);
    assert!(!results.title.is_empty());
    assert_eq!(results.headings[0], "Place");
    assert_eq!(results.rows.len(), 8);
    assert_eq!(results.rows.iter().filter(|row| row.local).count(), 1);
    assert_eq!(results.rows[0].cells[0], "1st");
    assert!(results.fate.contains("Steamer · "), "{}", results.fate);
    let (title, headings, rows) = results.session.expect("two matches make a session");
    assert_eq!(title, "Session · match 2");
    assert_eq!(headings, ["Rank", "Seat", "Points"]);
    assert_eq!(rows.len(), 8);
    assert_eq!(rows[0].cells[2], "20", "the winner twice");
    if let Some(plate) = out_plate {
        assert!(plate.title.starts_with("Survived "), "{}", plate.title);
    }
}

#[test]
fn a_seat_the_cold_got_aboard_is_told_frozen_as_the_feed_tells_it() {
    let config = bots::config("steamer", 1701, 3);
    let lang = Language::english();
    let keys = KeyWords::keyboard(&lang);
    let seats = Seats::offline();
    let words = Words::new(&lang, &keys, &seats);
    let view = HudView {
        eye_seat: 1,
        viewed: 1,
        ..HudView::default()
    };
    let mut sim = MatchSim::create(&config);
    let on_deck = sim.state.seats[0].pos;
    let at_sea = Vec3::new(on_deck.x, 0.0, 60.0);
    sim.state.seats[0].body = PlayerBody::Out;
    sim.state.seats[0].out_cause = Cause::Cold;
    let out = SimEvent::seat_out(0, 0, 3, Cause::Cold, -1, -1);
    for (pos, fed, said) in [
        (on_deck, "The cold got you", "Frozen — "),
        (at_sea, "You went into the sea", "Overboard — "),
    ] {
        sim.state.seats[0].pos = pos;
        let snapshot = sim.snapshot();
        let mut feed = KnockoutFeed::new();
        feed.setup(&words, config.seats);
        feed.add(&words, Some(&sim), &snapshot, std::slice::from_ref(&out));
        assert_eq!(feed.lines()[0].text, fed);
        let mut hud = MatchHud::new();
        let line = hud.model(&words, &sim, &snapshot, &view).spectating;
        assert!(line.starts_with(said), "{line}");
        sim.state.seats[0].pos = at_sea;
        let later = sim.snapshot();
        let line = hud.model(&words, &sim, &later, &view).spectating;
        assert!(line.starts_with(said), "as it went out: {line}");
    }
}

/// The trawler's starboard side passage, stove in from the sea; a body before it, one next door.
#[test]
fn a_body_before_a_straining_room_is_told_to_stand_clear() {
    let config = bots::config("trawler", 1, 2);
    let schedule = config.schedule();
    let burst = schedule.bursts().iter();
    let burst = burst
        .filter(|burst| burst.opening.facing() == 2)
        .find(|burst| burst.opening.name == "burst_hold_wing_s_s")
        .expect("her passage bursts");
    let lang = Language::english();
    let keys = KeyWords::keyboard(&lang);
    let seats = Seats::offline();
    let words = Words::new(&lang, &keys, &seats);
    let mut hud = MatchHud::new();
    let mut told = |tick: i32, seat: i32| {
        let jumped = MatchJump::snapshot(&config, tick);
        let mut sim = MatchSim::from_snapshot(&jumped, &config);
        sim.state.seats[0].pos = Vec3::new(1.1, -1.875, 2.85);
        sim.state.seats[1].pos = Vec3::new(1.1, -2.2, 0.0);
        let view = HudView {
            eye_seat: seat,
            viewed: seat,
            ..HudView::default()
        };
        let snapshot = sim.snapshot();
        let model = hud.model(&words, &sim, &snapshot, &view);
        let chip = "PRESSURE — STAND CLEAR";
        model.chips.iter().filter(|said| *said == chip).count()
    };
    assert_eq!(told(burst.warned_at - 1, 0), 0, "nothing strains yet");
    assert_eq!(told(burst.at - 5, 0), 1, "it would be thrown");
    assert_eq!(told(burst.at - 5, 1), 0, "through a wall: safe");
    assert_eq!(told(burst.at, 0), 0, "burst: over");
}

/// The freighter's bow up on end, a body on the after wall of her forecastle house.
#[test]
fn a_body_on_a_wall_of_hers_is_told_to_stand_clear_too() {
    let config = bots::config("freighter", 5, 6);
    let schedule = config.schedule();
    let mut bursts = schedule.bursts().iter();
    let burst = bursts.find(|burst| burst.opening.name == "burst_forecastle_house_up");
    let burst = burst.expect("her forecastle house's deck bursts");
    let jumped = MatchJump::snapshot(&config, burst.at - 5);
    let mut sim = MatchSim::from_snapshot(&jumped, &config);
    sim.state.up[burst.piece as usize] = Up::Bow as i32;
    let seat = &mut sim.state.seats[0];
    seat.piece = burst.piece;
    seat.pos = Vec3::new(75.1, 3.6, 2.1);
    let snapshot = sim.snapshot();
    let entry = &field(&snapshot, "seats").as_records()[0];
    assert!(match_hud::before_a_burst(
        &sim,
        &snapshot,
        entry,
        &sim.pose()
    ));
}
