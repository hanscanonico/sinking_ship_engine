//! MatchEndTests, from the Godot tests/unit/core/test_match_end.gd: every match ends (§5b.1).
//! There is no cap on a match: it ends by the brawl or, once she is gone, by the cold, and every
//! match's hit sinks her. So every match ending comes to three things, and none of them plays a
//! match that lasts hours (§5b.4): every match hit founders within the bake's cap — bakes alone,
//! MustSinkTests'; a match on an explicit fast hit ends by the brawl or the cold; a body inside
//! her as she goes is out with her; and a match follows her past any attitude (SH32), standing on
//! whichever of her faces turn up.

mod common;

use std::sync::Arc;

use common::{deck, matches, sims, sinking};
use sim::faces::{Faces, Up};
use sim::match_args::RunMatch;
use sim::match_state::MatchPhase;
use sim::match_transcript::MatchTranscript;
use sim::player_state::{Cause, PlayerBody};
use sim::sim_event::{EventKind, SimEvent};
use sim::sinking::cell_map::CellMap;
use sim::sinking::sink_pacing::SinkPacing;
use sim::{MatchConfig, MatchSim, Ticks, Vec3};

const SEATS: i32 = 8;

/// Once she is gone and everyone swims, the cold meter (4 s) settles it: well within this many
/// seconds.
const SETTLED_WITHIN: f64 = 30.0;

/// The default match on a seed, struck by an explicit hit of the fixtures — the fast one unless
/// told; "steep" is a wide gash forward: by the head she stands past 45° a minute and more before
/// she is gone.
fn fast_config(seed: i64, hit: &str) -> MatchConfig {
    let mut config =
        MatchConfig::from_rules(&matches::match_rules("default"), seed, SEATS, "", None);
    let mut given = (*config.scenario).clone();
    given.explicit_hit = Some(Arc::new(sinking::hit(hit)));
    config.scenario = Arc::new(given);
    config
}

#[test]
fn match_always_ends() {
    let config = Arc::new(fast_config(1, "fast"));
    let mut runner = RunMatch::bots_only(&config);
    let schedule = &runner.sim.schedule;
    let gone = schedule.gone_tick();
    let gone_at = schedule.timeline().expect("a timeline").gone_at;
    assert!(
        (0.0..=300.0).contains(&gone_at),
        "the fast hit: gone in 5 min of physics"
    );
    let paced = SinkPacing::load_default(&deck::root()).expect("the pacing");
    assert!(
        (0..=Ticks::from_seconds(paced.length * 1.5)).contains(&(gone - schedule.hit_tick())),
        "played within half again her paced length"
    );
    let mut ended: Option<SimEvent> = None;
    let bound = gone + Ticks::from_seconds(SETTLED_WITHIN);
    while !runner.is_over() && runner.tick() <= bound {
        for event in runner.step() {
            if event.kind == EventKind::MatchEnded {
                ended = Some(event);
            }
        }
    }

    let ended = ended.expect("the match on the fast hit ends");
    assert!(
        ended.tick <= bound,
        "by the brawl, or by the cold once she is gone"
    );
}

#[test]
fn a_body_inside_her_as_she_goes_is_out_with_her() {
    let mut config = fast_config(2, "fast");
    config.seats = 3;
    let config = Arc::new(config);
    let mut sim = MatchSim::create(&config);
    let gone = sim.schedule.gone_tick();
    let layout = Arc::clone(&config.ship);

    // The tick before she goes: one in the saloon, two swimming clear of her on the sea.
    sim.state.tick = gone - 1;
    sim.state.phase = MatchPhase::Live;
    sims::place(&mut sim, 0, Vec3::new(1.5, 0.0, 0.0), 0.0);
    sims::swim(&mut sim, 1, Vec3::new(0.0, 0.0, 12.0), 0.0);
    sims::swim(&mut sim, 2, Vec3::new(0.0, 0.0, -12.0), 0.0);
    assert_ne!(
        sim.pose().cell_at(sim.state.seats[0].pos),
        CellMap::NONE,
        "seat 0 is inside her"
    );
    let events = sims::step_ticks(&mut sim, 2);
    let outs: Vec<i32> = events
        .iter()
        .filter(|event| event.kind == EventKind::SeatOut)
        .map(|event| event.seat)
        .collect();
    let causes: Vec<Cause> = events
        .iter()
        .filter(|event| event.kind == EventKind::SeatOut)
        .map(|event| event.cause)
        .collect();
    assert_eq!(
        outs,
        vec![0],
        "the one inside goes with her, the swimmers swim on"
    );
    assert_eq!(sim.state.seats[0].out_tick, gone, "on the tick she goes");

    // However dry it stands — a sealed hold can keep its air all the way down — it is not the
    // cold that puts it out, and nothing may say so.
    assert_eq!(
        causes,
        vec![Cause::WithHer],
        "out with her, not by the cold"
    );
    assert_eq!(sim.state.seats[0].out_cause, Cause::WithHer);
    let mut told = MatchTranscript::new();
    told.add(&events);
    assert!(
        told.text().contains(" seat 0 out · with her · place "),
        "and told so"
    );
    assert_eq!(
        sim.pose().cell_at(Vec3::new(1.5, 0.0, 0.0)),
        layout
            .structure
            .as_ref()
            .expect("her structure")
            .cell_named("saloon")
    );
}

#[test]
fn the_match_follows_her_onto_another_face() {
    // SH27's interim rule is gone (SH32): past 45° nobody goes out — the match stands on
    // whichever of her faces turn up, and her bodies fall onto them.
    let mut config = fast_config(3, "steep");
    config.seats = 3;
    let config = Arc::new(config);
    let mut sim = MatchSim::create(&config);
    let rules = Arc::clone(&config.rules);
    let mut turned = -1;
    for tick in sim.schedule.hit_tick()..sim.schedule.gone_tick() {
        let up = Faces::up_after(
            &sim.schedule.pose_at(tick),
            Up::Deck as i32,
            rules.brace_holds_to,
        );
        if up != Up::Deck as i32 {
            turned = tick;
            break;
        }
    }

    assert!(
        turned > 0,
        "the steep hit stands her past the band before she is gone"
    );
    sim.state.tick = turned - 1;
    sim.state.phase = MatchPhase::Live;
    for seat in 0..3 {
        sims::place(
            &mut sim,
            seat,
            Vec3::new(-2.0 + (seat as f64 * 2.0), 2.5, 0.0),
            0.0,
        );
    }

    let events = sims::step_ticks(&mut sim, 2);
    assert_ne!(
        sim.state.up[0],
        Up::Deck as i32,
        "the match stands on another face of her"
    );
    for event in &events {
        assert_ne!(
            event.kind,
            EventKind::SeatOut,
            "nobody goes out as she turns"
        );
    }

    for (seat, body) in sim.state.seats.iter().enumerate() {
        assert_ne!(
            body.body,
            PlayerBody::Grounded,
            "off the deck it stood on, falling"
        );

        // Upright about its middle in the new frame: half a body's height off, at most.
        let stood = Vec3::new(-2.0 + (seat as f64 * 2.0), 2.5, 0.0);
        assert!(
            body.pos.distance_to(stood) < rules.body_height,
            "where it stood"
        );
    }
}

#[test]
fn a_lone_seat_match_runs_until_it_goes_out() {
    let mut config = fast_config(4, "fast");
    config.seats = 1;
    let mut sim = MatchSim::create(&Arc::new(config));
    let bound = sim.schedule.gone_tick() + Ticks::from_seconds(SETTLED_WITHIN);
    let mut events = sims::step_ticks(&mut sim, 1);
    assert!(!sim.is_over(), "one seat left is not a match won");
    while !sim.is_over() && sim.state.tick <= bound {
        events.extend(sims::step_ticks(&mut sim, 1));
    }

    let ended = sims::of(&events, EventKind::MatchEnded);
    assert!(
        sim.is_over(),
        "the lone seat goes out, at the latest by the cold"
    );
    assert_eq!(sim.state.phase, MatchPhase::Ended);
    assert_eq!(ended.len(), 1, "the match ends once");
    assert_eq!(
        ended[0].tick, sim.state.seats[0].out_tick,
        "on the tick it goes out"
    );
    assert_eq!(ended[0].seat, -1, "with nobody left to win");
    assert_eq!(sim.state.winner(), -1);
}
