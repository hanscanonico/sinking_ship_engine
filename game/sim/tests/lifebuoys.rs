//! C#'s LifebuoysTests, test for test (from the Godot tests/unit/core/test_lifebuoys.gd).
//! Lifebuoys (#273): hung on her side railings at the start, taken by a Grab press, carried at a
//! cost, knocked loose only by a charged shove, and in the sea a slower cold drain — never none.
//! Nothing brings one back once it is lost.

mod common;

use common::{bots, deck, matches, sims, sinking};
use indexmap::IndexMap;
use sim::input_frame::InputFrame;
use sim::match_sim::MatchSim;
use sim::match_state::MatchPhase;
use sim::match_transcript::MatchTranscript;
use sim::player_state::{PlayerAction, PlayerBody};
use sim::prop_kind::PropKind;
use sim::prop_kinds::PropKinds;
use sim::prop_state::PropBody;
use sim::ship_layout::ShipLayout;
use sim::sim_event::{EventKind, SimEvent};
use sim::sim_math::SimMath;
use sim::sink_event::{EventKind as SinkEventKind, SinkEvent};
use sim::sink_scenario::SinkScenario;
use sim::snapshot_digest::SnapshotDigest;
use sim::ticks::Ticks;
use sim::vec2::Vec2;
use sim::vec3::Vec3;
use sims::within;
use std::sync::Arc;

const GRAB: i32 = InputFrame::GRAB;
const SHOVE: i32 = InputFrame::SHOVE;
const BRACE: i32 = InputFrame::BRACE;

/// The flat deck's port railing span aft of its gap, and where along it a ring hangs.
const SPAN: i32 = 0;
const STATION: Vec3 = Vec3::new(-6.0, 0.0, -4.0);

fn ring() -> Arc<PropKind> {
    PropKinds::new(&matches::root())
        .named("lifebuoy")
        .expect("the lifebuoy kind")
}

fn near(got: Vec3, expected: Vec3, tolerance: f64, what: &str) {
    within(got.x, expected.x, tolerance, what);
    within(got.y, expected.y, tolerance, what);
    within(got.z, expected.z, tolerance, what);
}

/// The flat deck — its one platform called "deck" — with a ring hung at STATION on SPAN.
fn hung_deck() -> ShipLayout {
    let mut layout = deck::crated(vec![deck::lifebuoy(STATION, SPAN)], None);
    let mut platform = layout.platforms[0].copy();
    platform.name = "deck".into();
    layout.platforms = vec![platform];
    layout
}

fn hung_sim(seats: i32, sinking: Option<SinkScenario>) -> MatchSim {
    sims::sim(seats, sinking, Some(hung_deck()))
}

fn grabbing(seat: i32) -> InputFrame {
    sims::frame(seat, Vec2::ZERO, GRAB, f64::NAN)
}

fn idle(seat: i32) -> InputFrame {
    sims::frame(seat, Vec2::ZERO, 0, f64::NAN)
}

#[test]
fn a_ring_hangs_on_its_span_until_a_grab_takes_it_off() {
    let mut sim = hung_sim(1, Some(sims::tilted(0.0, 30.0)));
    assert_eq!(
        sim.state.props[0].body,
        PropBody::Hung,
        "hung from the start"
    );
    sims::place(&mut sim, 0, Vec3::new(-6.0, 0.0, -3.4), -90.0);
    sims::step_frame(
        &mut sim,
        sims::frame(0, Vec2::ZERO, BRACE, f64::NAN),
        Ticks::RATE,
    );
    assert_eq!(
        sim.state.props[0].pos, STATION,
        "her list does not move a hung ring"
    );
    assert_eq!(sim.state.props[0].body, PropBody::Hung);
    sims::step_frame(&mut sim, grabbing(0), 1);
    assert_eq!(
        sim.state.props[0].holder, 0,
        "taken off its span from the deck"
    );
}

#[test]
fn a_hung_ring_goes_into_the_sea_with_its_span() {
    let failing = SinkEvent {
        kind: SinkEventKind::RailingFail,
        at: 1.0,
        railing: SPAN,
        ..SinkEvent::default()
    };
    let other = SinkEvent {
        kind: SinkEventKind::RailingFail,
        at: 0.5,
        railing: SPAN + 1,
        ..SinkEvent::default()
    };
    let sinkings = [
        sinking::with_events(sinking::calm(), vec![other, failing]),
        sinking::with_events(sinking::calm(), vec![sinking::collapse(1.0, "deck", 3.0)]),
    ];
    let cases = ["the sinking fails it", "its deck collapses"];
    for (case, sinking) in cases.iter().zip(sinkings) {
        let mut sim = hung_sim(1, Some(sinking));
        sims::place(&mut sim, 0, Vec3::new(10.0, 0.0, 0.0), 0.0);
        sims::step_ticks(&mut sim, Ticks::from_seconds(1.0) - 1);
        assert_eq!(
            sim.state.props[0].body,
            PropBody::Hung,
            "{case}: not before"
        );
        let events = sims::step_ticks(&mut sim, 2);
        assert_eq!(sim.state.props[0].body, PropBody::Lost, "{case}");
        assert_eq!(sims::of(&events, EventKind::PropLost).len(), 1, "{case}");
    }

    let mut broken = hung_sim(1, None);
    sims::place(&mut broken, 0, Vec3::new(10.0, 0.0, 0.0), 0.0);
    broken.state.railing_hp[SPAN as usize] = 0.0;
    sims::step_ticks(&mut broken, 1);
    assert_eq!(
        broken.state.props[0].body,
        PropBody::Lost,
        "the match breaks it"
    );
}

/// So many seats on the flat deck, seat 0 holding a ring taken at the start.
fn carrying(seats: i32) -> MatchSim {
    let mut sim = sims::sim(
        seats,
        None,
        Some(deck::crated(
            vec![deck::lifebuoy(Vec3::new(1.0, 0.0, 0.0), -1)],
            None,
        )),
    );
    sims::place(&mut sim, 0, Vec3::ZERO, 0.0);
    sims::step_frame(&mut sim, grabbing(0), 1);
    sims::step_frame(&mut sim, idle(0), 1);
    assert_eq!(sim.state.props[0].holder, 0, "set up holding its ring");
    sim
}

#[test]
fn carrying_a_ring_slows_the_walk() {
    let mut sim = carrying(1);
    sims::step_frame(
        &mut sim,
        sims::frame(0, Vec2::RIGHT, 0, f64::NAN),
        Ticks::RATE,
    );
    let player = &sim.state.seats[0];
    let walk = Vec2::new(player.vel.x, player.vel.z).held().length();
    within(walk, ring().carry_walk, 0.001, "at carry_walk");
    assert!(walk < matches::rules().walk_speed);
    near(
        sim.state.props[0].pos,
        player.pos,
        0.001,
        "the ring rides at its holder",
    );
}

#[test]
fn carrying_a_ring_bars_the_brace_and_the_charge_but_keeps_the_quick_shove() {
    let rules = matches::rules();
    let mut sim = carrying(1);
    sims::step_frame(&mut sim, sims::frame(0, Vec2::ZERO, BRACE, f64::NAN), 5);
    assert!(!sim.state.seats[0].bracing, "no brace");
    sims::step_frame(&mut sim, idle(0), 1);
    let stamina = sim.state.seats[0].stamina;
    let mut fired = false;
    let ticks = Ticks::from_seconds(rules.charge_full) + 2;
    for _ in 0..ticks {
        sims::step_frame(&mut sim, sims::frame(0, Vec2::ZERO, SHOVE, f64::NAN), 1);
        let action = sim.state.seats[0].action;
        assert_ne!(action, PlayerAction::Charge, "no charge");
        fired = fired || action == PlayerAction::Active;
    }

    assert!(fired, "held, its shove goes off quick");
    assert_eq!(sim.state.seats[0].stamina, stamina, "and costs nothing");
    sims::step_frame(&mut sim, idle(0), Ticks::RATE);
    sims::step_frame(
        &mut sim,
        sims::frame(0, Vec2::ZERO, InputFrame::JUMP, f64::NAN),
        1,
    );
    assert_eq!(
        sim.state.seats[0].body,
        PlayerBody::Airborne,
        "a jump is kept"
    );
}

/// Seat 1 shoves seat 0, who holds a ring and stands in front of it, with so many ticks of the
/// shove held; returns the tick's events of the shove landing on.
fn shoved_for(sim: &mut MatchSim, ticks: i32) -> Vec<SimEvent> {
    sims::place(sim, 1, Vec3::new(-1.5, 0.0, 0.0), 0.0);
    let mut events = Vec::new();
    for _ in 0..ticks {
        events.extend(sims::step_frame(
            sim,
            sims::frame(1, Vec2::ZERO, SHOVE, f64::NAN),
            1,
        ));
    }

    events.extend(sims::step_frame(sim, idle(1), Ticks::RATE));
    events
}

#[test]
fn a_charged_shove_knocks_a_ring_loose_at_its_holders_feet() {
    let rules = matches::rules();
    let mut sim = carrying(2);
    let feet = sim.state.seats[0].pos;
    let events = shoved_for(&mut sim, Ticks::from_seconds(rules.charge_full));
    assert_eq!(
        sims::of(&events, EventKind::ShoveLanded).len(),
        1,
        "the charge lands"
    );
    let ring = &sim.state.props[0];
    assert_eq!(ring.holder, -1, "out of its hands");
    assert_eq!(ring.body, PropBody::Grounded, "onto the deck");
    near(ring.pos, feet, 0.001, "at its feet");
    let loose = sims::of(&events, EventKind::KnockedLoose);
    assert_eq!(loose.len(), 1);
    assert_eq!(loose[0].seat, 0);
    assert_eq!(loose[0].prop, 0);
    assert_eq!(loose[0].credit, 1);
    assert!(
        sims::of(&events, EventKind::PropLetGo).is_empty(),
        "knocked, not let go"
    );
    sims::place(&mut sim, 1, feet - Vec3::new(0.8, 0.0, 0.0), 0.0);
    sims::step_frame(&mut sim, grabbing(1), 1);
    assert_eq!(sim.state.props[0].holder, 1, "and the shover takes it");
}

#[test]
fn a_quick_shove_never_knocks_a_ring_loose() {
    let mut sim = carrying(2);
    let events = shoved_for(&mut sim, 1);
    assert_eq!(
        sims::of(&events, EventKind::ShoveLanded).len(),
        1,
        "the tap lands"
    );
    assert_eq!(sim.state.props[0].holder, 0, "and the ring stays held");
    assert!(sims::of(&events, EventKind::KnockedLoose).is_empty());
}

/// Seat 0 swimming off the flat deck's starboard side, a freeboard out of the sea, at z with a
/// ring in its hands.
fn afloat_with_a_ring(freeboard: f64, z: f64) -> MatchSim {
    let layout = deck::crated(
        vec![deck::lifebuoy(Vec3::new(0.0, 0.0, 0.0), -1)],
        Some(sims::low_deck(freeboard)),
    );
    let mut sim = sims::sim(1, None, Some(layout));
    sims::swim(&mut sim, 0, Vec3::new(0.0, 0.0, z), 90.0);
    sims::hand(&mut sim, 0, 0);
    sim
}

#[test]
fn a_ring_in_the_sea_slows_the_cold_but_never_stops_it() {
    let rules = matches::rules();
    let rate = ring().sea_cold_rate;
    assert!(rate > 0.0, "never none: every match still ends");
    let mut sim = afloat_with_a_ring(3.0, 6.0);
    sims::step_ticks(&mut sim, Ticks::RATE);
    within(
        rules.cold_meter - sim.state.seats[0].cold,
        rate,
        0.0001,
        "a second costs rate",
    );
    let lasts = Ticks::from_seconds(rules.cold_meter / rate);
    let events = sims::step_ticks(&mut sim, lasts);
    assert!(sim.state.seats[0].is_out(), "the cold takes it in the end");
    let ring = &sim.state.props[0];
    assert_eq!(ring.body, PropBody::Lost, "and its ring with it");
    assert_eq!(ring.holder, -1);
    assert_eq!(sims::of(&events, EventKind::PropLost).len(), 1);
}

#[test]
fn a_ring_in_trapped_air_drains_at_the_lower_rate_not_both() {
    let mut layout = deck::layout("steamer");
    layout
        .props
        .push(deck::lifebuoy(Vec3::new(13.5, 0.0, 0.0), -1));
    let held = layout.props.len() as i32 - 1;
    let mut sim = sims::sim(2, None, Some(layout.clone()));
    let full = vec![1.0];
    let flooded: IndexMap<&str, Vec<f64>> = IndexMap::from([
        ("hold", full.clone()),
        ("hold_bilge", full.clone()),
        ("hold_wing_p", full.clone()),
        ("hold_wing_s", full.clone()),
        ("forepeak", full),
        ("hold_fwd_top", vec![0.2, 0.8]),
        ("engine_room", vec![-1.0]),
    ]);
    bots::hold(&mut sim, &bots::flooded(&layout, 1.0, &flooded));
    sims::place(&mut sim, 1, Vec3::new(-2.5, 4.7, 0.0), 0.0);
    sims::swim(&mut sim, 0, Vec3::new(13.5, 0.0, 0.0), 0.0);
    sims::hand(&mut sim, 0, held);
    sims::step_ticks(&mut sim, Ticks::RATE);
    let rules = matches::rules();
    let swimmer = &sim.state.seats[0];
    let head = (swimmer.pos + (Vec3::UP * rules.head_height())).held();
    assert!(sim.pose().in_pocket(head), "its head in the trapped air");
    let lower = SimMath::min(rules.pocket_cold_rate, ring().sea_cold_rate);
    within(
        rules.cold_meter - swimmer.cold,
        lower,
        0.0001,
        "the lower of the two",
    );
}

#[test]
fn a_ring_is_kept_through_a_climb_out() {
    let rules = matches::rules();
    let mut sim = afloat_with_a_ring(rules.climb_reach * 0.5, 4.3);
    let events = sims::step_frame(
        &mut sim,
        sims::frame(0, Vec2::new(0.0, -1.0), 0, f64::NAN),
        Ticks::RATE,
    );
    assert_eq!(
        sims::of(&events, EventKind::ClimbedOut).len(),
        1,
        "it climbs out"
    );
    assert_eq!(sim.state.seats[0].body, PlayerBody::Grounded);
    assert_eq!(sim.state.props[0].holder, 0, "its ring still in its hands");
}

#[test]
fn a_ring_let_go_in_the_sea_is_lost() {
    let mut sim = afloat_with_a_ring(3.0, 6.0);
    let events = sims::step_frame(&mut sim, grabbing(0), 2);
    assert_eq!(sim.state.props[0].body, PropBody::Lost);
    assert_eq!(sims::of(&events, EventKind::PropLost).len(), 1);
}

/// The frames of the continuation test's plan on a tick.
fn plan(tick: i32) -> IndexMap<i32, InputFrame> {
    if tick == 0 {
        return sims::frames(&[grabbing(0)]);
    }

    if tick < 4 {
        return sims::frames(&[sims::frame(0, (Vec2::RIGHT * 0.3).held(), 0, f64::NAN)]);
    }

    if tick < 4 + Ticks::from_seconds(matches::rules().charge_full) {
        return sims::frames(&[sims::frame(1, (Vec2::RIGHT * 0.3).held(), SHOVE, f64::NAN)]);
    }

    sims::frames(&[
        sims::frame(1, Vec2::RIGHT, 0, f64::NAN),
        sims::frame(0, Vec2::LEFT, 0, f64::NAN),
    ])
}

/// A match resumed from its own snapshot (D5) — mid-carry, a ring knocked loose, a ring in the
/// sea — plays on as the match it was taken from: the same snapshot every tick.
#[test]
fn a_match_with_rings_in_play_continues_from_its_snapshot() {
    let props = vec![
        deck::lifebuoy(Vec3::new(1.0, 0.0, 0.0), -1),
        deck::lifebuoy(STATION, SPAN),
        deck::lifebuoy(Vec3::new(0.0, 0.0, 0.0), -1),
    ];
    let layout = deck::crated(props, Some(sims::low_deck(3.0)));
    let mut sim = sims::sim(3, None, Some(layout));
    sims::place(&mut sim, 0, Vec3::ZERO, 0.0);
    sims::place(&mut sim, 1, Vec3::new(-1.5, 0.0, 0.0), 0.0);
    sims::swim(&mut sim, 2, Vec3::new(0.0, 0.0, 6.0), 0.0);
    sims::hand(&mut sim, 2, 2);
    let ticks = 3 * Ticks::RATE;
    let mut resumed: Option<MatchSim> = None;
    let mut seen: Vec<EventKind> = Vec::new();
    for tick in 0..ticks {
        if tick % 5 == 2 {
            resumed = Some(MatchSim::from_snapshot(&sim.snapshot(), &sim.config));
        }

        let frames = plan(tick);
        sims::step(&mut sim, Some(&frames), 1);
        for event in &sim.state.events {
            if !seen.contains(&event.kind) {
                seen.push(event.kind);
            }
        }

        if let Some(resumed) = resumed.as_mut() {
            sims::step(resumed, Some(&frames), 1);
            assert_eq!(
                SnapshotDigest::quantized(&resumed.snapshot()),
                SnapshotDigest::quantized(&sim.snapshot()),
                "tick {tick}"
            );
        }
    }

    for kind in [EventKind::PropGrabbed, EventKind::KnockedLoose] {
        assert!(seen.contains(&kind), "the match played {kind:?}");
    }
}

/// `make match` tells a ring's hands (#273): taken, knocked loose by whom, let go.
#[test]
fn the_transcript_tells_who_took_a_ring_and_who_knocked_it_loose() {
    let rules = matches::rules();
    let mut sim = carrying(2);
    let mut told = MatchTranscript::new();
    told.add(&shoved_for(
        &mut sim,
        Ticks::from_seconds(rules.charge_full),
    ));
    let at = sim.state.props[0].pos - Vec3::new(0.8, 0.0, 0.0);
    sims::place(&mut sim, 1, at, 0.0);
    told.add(&sims::step_frame(&mut sim, grabbing(1), 1));
    sims::step_frame(&mut sim, idle(1), 1);
    told.add(&sims::step_frame(&mut sim, grabbing(1), 1));
    let text = told.text();
    assert!(
        text.contains("seat 0's prop 0 knocked loose by seat 1"),
        "{text}"
    );
    assert!(text.contains("seat 1 grabs prop 0"), "{text}");
    assert!(text.contains("seat 1 lets go of prop 0"), "{text}");
}

/// A ring loose on a deck the water rises over floats as a crate does, but rides in the water
/// no deeper than half its own height: crate_draft is deeper than a ring is tall.
#[test]
fn a_loose_ring_floats_at_the_water_on_a_flooding_deck() {
    let rules = matches::rules();
    let low = sims::low_deck(0.5);
    let rising = sims::scenario_of(&[[0.0, 0.0, 0.0, 0.0], [2.0, 1.0, 0.0, 0.0]], 0.0);
    let layout = deck::crated(
        vec![deck::lifebuoy(Vec3::new(-5.0, 0.0, 0.0), -1)],
        Some(low),
    );
    let mut sim = sims::sim(1, Some(rising), Some(layout));
    sims::place(&mut sim, 0, Vec3::new(10.0, 0.0, 0.0), 0.0);
    let events = sims::step_ticks(&mut sim, Ticks::from_seconds(2.5));
    let ring_state = &sim.state.props[0];
    assert_eq!(ring_state.body, PropBody::Floating, "lifted off the deck");
    assert_eq!(sims::of(&events, EventKind::PropAfloat).len(), 1);
    let water = sim.pose().water_height(ring_state.pos);
    assert!(water - ring_state.pos.y > 0.0, "in the water");
    within(
        water - ring_state.pos.y,
        ring().height * 0.5,
        0.001,
        "half its height under",
    );
    assert!(rules.crate_draft < 1.0);
}

/// The last swim (MatchVerdict.ByTheCold) goes to the most cold left: with every deck under,
/// two swimmers on meters alike, the one holding a ring — its cold coming slower — wins it.
#[test]
fn holding_a_ring_to_the_end_wins_the_last_swim() {
    let layout = deck::crated(vec![deck::lifebuoy(Vec3::ZERO, -1)], None);
    let mut sim = sims::sim(
        2,
        Some(sims::scenario_of(&[[0.0, 5.0, 0.0, 0.0]], 0.0)),
        Some(layout),
    );
    sims::swim(&mut sim, 0, Vec3::new(-6.0, 0.0, 0.0), 0.0);
    sims::swim(&mut sim, 1, Vec3::new(6.0, 0.0, 0.0), 0.0);
    sims::hand(&mut sim, 1, 0);
    for player in &mut sim.state.seats[0..2] {
        player.cold = 2.0;
    }

    sims::step_ticks(&mut sim, 1);
    assert_eq!(
        sim.state.phase,
        MatchPhase::Ended,
        "the last swim is over at once"
    );
    assert_eq!(
        sim.state.winner(),
        1,
        "the ring's holder has the more cold left"
    );
    assert_eq!(sim.state.seats[0].place, 2);
    assert_eq!(sim.state.seats[1].place, 1);
}
