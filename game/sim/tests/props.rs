//! PropsTests (Godot tests/unit/core/test_props.gd).

use crate::common;

use common::{deck, matches, sims, sinking, snapshots};
use sim::brawl_rules::BrawlRules;
use sim::input_frame::InputFrame;
use sim::match_config::MatchConfig;
use sim::match_sim::MatchSim;
use sim::match_transcript::MatchTranscript;
use sim::player_state::PlayerBody;
use sim::prop_state::{PropBody, PropState};
use sim::rect2::Rect2;
use sim::ship_blocker::ShipBlocker;
use sim::ship_layout::ShipLayout;
use sim::ship_platform::ShipPlatform;
use sim::ship_prop::ShipProp;
use sim::sim_event::{EventKind, SimEvent};
use sim::sim_math::SimMath;
use sim::sink_scenario::SinkScenario;
use sim::snapshot_field::Snapshot;
use sim::surfaces::ObstacleBody;
use sim::surfaces::Surfaces;
use sim::ticks::Ticks;
use sim::vec2::Vec2;
use sim::vec3::Vec3;
use sims::within;
use std::sync::Arc;

const SHOVE: i32 = InputFrame::SHOVE;
const BRACE: i32 = InputFrame::BRACE;
const JUMP: i32 = InputFrame::JUMP;

/// Clear of the flat deck's railing gaps on either side.
const RAILED_X: f64 = -8.0;

fn rules() -> BrawlRules {
    matches::rules()
}

fn steamer_crate() -> ShipProp {
    deck::layout("steamer").props[0].clone()
}

fn flat_deck() -> ShipLayout {
    deck::layout("flat_deck")
}

fn idle(seat: i32) -> InputFrame {
    sims::frame(seat, Vec2::ZERO, 0, f64::NAN)
}

fn step(sim: &mut MatchSim) -> Vec<SimEvent> {
    sims::step_ticks(sim, 1)
}

fn crate0(sim: &MatchSim) -> &PropState {
    &sim.state.props[0]
}

fn one_crate(
    seats: i32,
    at: Vec3,
    sinking: Option<SinkScenario>,
    layout: Option<ShipLayout>,
) -> MatchSim {
    sims::sim(
        seats,
        sinking,
        Some(deck::crated(vec![deck::crate_at(at)], layout)),
    )
}

#[test]
fn the_steamer_s_crates_stand_clear_by_the_hatch() {
    let layout = Arc::new(deck::layout("steamer"));
    let rules = rules();
    let surfaces = deck::surfaces(&layout);

    // Her cargo: the props of hers that are crates, not her lifebuoys (#273).
    let cargo: Vec<usize> = (0..layout.props.len())
        .filter(|&index| layout.props[index].kind == "cargo")
        .collect();
    assert_eq!(cargo.len(), 4, "the hatch carries four crates");
    let hatch = Rect2::from_xywh(4.0, -1.0, 4.0, 2.0);
    let mut on_the_lid = 0;
    for index in cargo {
        let prop = &layout.props[index];
        let under = surfaces.under(prop.pos, rules.step_height, Surfaces::NONE);
        assert_ne!(under, Surfaces::NONE, "crate {index} stands on something");
        within(
            surfaces.height_at(under, prop.pos),
            prop.pos.y,
            0.0001,
            "its height",
        );
        let contacts = surfaces.obstacle_contacts(
            &ObstacleBody {
                ship_point: prop.pos,
                radius: prop.radius,
                body_height: prop.height,
                step: rules.step_height,
                except_prop: Surfaces::NONE,
                crawl_height: f64::INFINITY,
                crawl_reach: -1.0,
                there: false,
            },
            None,
        );
        assert!(contacts.is_empty(), "crate {index} is clear of everything");
        if hatch.has_point(Vec2::new(prop.pos.x, prop.pos.z)) {
            on_the_lid += 1;
        } else {
            assert!(
                prop.pos.z < hatch.position.y,
                "crate {index} stowed to port"
            );
            assert!(prop.pos.x > hatch.end().x, "forward of the hatch");
        }

        assert!(prop.problems().is_empty());
    }

    assert_eq!(on_the_lid, 2, "two on the hatch's lid");
}

#[test]
fn a_crate_draft_as_tall_as_a_crate_is_refused() {
    let mut rules = rules();
    let crate_def = steamer_crate();
    let config = sims::config(1, None, 1, Some(deck::layout("steamer")));
    assert!(
        config.problems().is_empty(),
        "the shipped rules float her crates"
    );
    rules.crate_draft = crate_def.height;
    let config = MatchConfig::new(
        &matches::root(),
        1,
        1,
        Arc::new(rules),
        Arc::new(deck::layout("steamer")),
        Arc::new(sinking::calm()),
        0,
    );
    assert!(
        config
            .problems()
            .contains(&"match: crate_draft must be below every crate's height".to_string()),
        "a crate floats with its top out of the water"
    );
    let mut rules = matches::rules();
    rules.crate_float_drag = 1.5;
    rules.crate_float_pull = 1.5;
    rules.crate_adrift_depth = rules.crate_lift_depth;
    assert_eq!(
        rules.problems(),
        vec![
            "brawl rules: crate_float_drag must not exceed 1".to_string(),
            "brawl rules: crate_float_pull must not exceed 1".to_string(),
            "brawl rules: crate_adrift_depth must be more than crate_lift_depth".to_string(),
        ]
    );
    rules.crate_draft = 0.0;
    rules.crate_float_pull = 0.0;
    assert!(rules
        .problems()
        .contains(&"brawl rules: crate_draft must be positive".to_string()));
    assert!(rules
        .problems()
        .contains(&"brawl rules: crate_float_pull must be positive".to_string()));
}

#[test]
fn crate_holds_below_its_grip_angle() {
    let grip = steamer_crate().grip_angle_deg;
    assert!(
        grip < rules().grip_angle_deg,
        "a crate gives before a brawler does"
    );
    let start = Vec3::new(0.0, 0.0, -2.0);
    let mut holding = one_crate(1, start, Some(sims::tilted(0.0, grip - 1.0)), None);
    sims::place(&mut holding, 0, Vec3::new(-10.0, 0.0, 0.0), 0.0);
    sims::step_ticks(&mut holding, 2 * Ticks::RATE);
    let held = crate0(&holding);
    assert_eq!(held.pos, start, "below its grip angle it stays put");
    assert_eq!(held.vel, Vec3::ZERO);

    let mut sliding = one_crate(1, start, Some(sims::tilted(0.0, grip + 2.0)), None);
    sims::place(&mut sliding, 0, Vec3::new(-10.0, 0.0, 0.0), 0.0);
    sims::step_ticks(&mut sliding, Ticks::RATE);
    let slid = crate0(&sliding);
    assert!(
        slid.pos.z > start.z,
        "past it, it slides downhill, to starboard"
    );
    assert!(slid.vel.z > 0.0);
    assert_eq!(slid.body, PropBody::Grounded);
    assert_eq!(
        sliding.state.seats[0].pos,
        Vec3::new(-10.0, 0.0, 0.0),
        "a brawler still holds there"
    );
}

#[test]
fn sliding_crate_staggers_a_brawler() {
    let rules = rules();

    // Steep enough for the crate, not for the brawler, who stands idle in its path.
    let mut sim = one_crate(
        1,
        Vec3::new(0.0, 0.0, -3.5),
        Some(sims::tilted(0.0, 12.0)),
        None,
    );
    sims::place(&mut sim, 0, Vec3::new(0.0, 0.0, 1.5), 0.0);
    let mut hits = Vec::new();
    let mut closing = 0.0;
    for _ in 0..3 * Ticks::RATE {
        closing = crate0(&sim).vel.z;
        hits = sims::of(&step(&mut sim), EventKind::PropHit);
        if !hits.is_empty() {
            break;
        }
    }

    assert_eq!(hits.len(), 1, "the crate runs into the brawler");
    assert_eq!([hits[0].seat, hits[0].prop], [0, 0]);
    assert!(
        closing >= rules.crate_impact_speed,
        "at its impact speed or more"
    );
    let player = &sim.state.seats[0];
    assert_eq!(
        player.stagger_ticks,
        Ticks::from_seconds(rules.stagger),
        "staggered"
    );
    assert_eq!(
        player.hitstop,
        Ticks::from_seconds(rules.hitstop),
        "frozen in a hit-stop"
    );
    within(
        sims::sent(player).y,
        rules.crate_knockback,
        0.0001,
        "knocked on at crate_knockback",
    );
    assert_eq!(player.last_hit_crate, 0, "the crate is what hit it");
    assert!(crate0(&sim).vel.z > 0.0, "and the crate slides on");
}

#[test]
fn shoved_crate_moves_less_than_a_brawler() {
    let rules = rules();
    let apart = (rules.body_radius * 2.0) + 0.3;
    let mut bodies = sims::sim(2, None, None);
    sims::place(&mut bodies, 0, Vec3::ZERO, 0.0);
    sims::place(&mut bodies, 1, Vec3::new(apart, 0.0, 0.0), 180.0);
    let crate_at = Vec3::new(rules.body_radius + steamer_crate().radius + 0.3, 0.0, 0.0).held();
    let mut cargo = one_crate(1, crate_at, None, None);
    sims::place(&mut cargo, 0, Vec3::ZERO, 0.0);
    for sim in [&mut bodies, &mut cargo] {
        sims::step_frame(sim, sims::frame(0, Vec2::ZERO, SHOVE, f64::NAN), 1);
        sims::step_frame(sim, idle(0), 3 * Ticks::RATE);
    }

    let body_went = bodies.state.seats[1].pos.x - apart;
    let crate_ = crate0(&cargo);
    let crate_went = crate_.pos.x - crate_at.x;
    assert!(crate_went > 0.0, "a shove moves a crate");
    assert!(crate_went < body_went, "but less far than a brawler");
    assert_eq!(crate_.vel, Vec3::ZERO, "and it comes to rest");
    assert_eq!(crate_.shoved_by, 0, "it remembers who shoved it");
    assert!(
        cargo.state.seats[0].pos.x > -0.5,
        "the shover rocks back, as off a body"
    );
    assert!(cargo.state.seats[0].pos.x < 0.0);
}

type Scene = dyn Fn(i32) -> Vec<Option<InputFrame>>;

/// Shoved into a seat in a lurch, breaking the rail, lost in the sea.
#[test]
fn crate_state_survives_snapshot_continuation() {
    let rules = rules();
    let crates = vec![
        deck::crate_at(Vec3::new(6.0, 0.0, -1.25)),
        deck::crate_at(Vec3::new(RAILED_X, 0.0, 1.0)),
    ];
    let scenario = sinking::with_events(sinking::calm(), vec![sinking::lurch(0.5, 15.0, 3.0, 1.0)]);
    let mut sim = sims::sim(3, Some(scenario), Some(deck::crated(crates, None)));
    sims::place(&mut sim, 0, Vec3::new(6.0, 0.0, -2.4), 90.0);
    sims::place(&mut sim, 1, Vec3::new(6.0, 0.0, 0.2), -90.0);
    sims::place(&mut sim, 2, Vec3::new(-12.0, 0.0, -2.0), 0.0);
    let scene = |tick: i32| -> Vec<Option<InputFrame>> {
        vec![
            Some(sims::frame(
                0,
                Vec2::ZERO,
                if tick == 0 { SHOVE } else { 0 },
                90.0,
            )),
            Some(sims::frame(1, Vec2::ZERO, 0, -90.0)),
            Some(sims::frame(2, Vec2::ZERO, BRACE, 0.0)),
        ]
    };
    let mut played: Vec<Arc<Snapshot>> = vec![sim.snapshot()];
    for tick in 0..5 * Ticks::RATE {
        sim.step(&scene(tick));
        played.push(sim.snapshot());
    }

    let fields = [
        "shoved crate",
        "sliding crate",
        "falling crate",
        "lost crate",
        "damaged railing",
        "crate hit",
    ];
    let mut covered = [false; 6];
    for start in 0..played.len() - 1 {
        let snapshot = &played[start];
        let mut in_flight = [false; 6];
        in_flight[4] = snapshot["railing_hp"].as_amounts()[2] < rules.railing_hp;
        for entry in snapshot["props"].as_records().iter() {
            let vel = entry["vel"].as_vec3();
            let shoved_by = entry["shoved_by"].as_i32();
            let state = entry["state"].as_i32();
            in_flight[0] |= shoved_by != -1 && vel != Vec3::ZERO;
            in_flight[1] |= shoved_by == -1 && vel != Vec3::ZERO;
            in_flight[2] |= state == PropBody::Airborne as i32;
            in_flight[3] |= state == PropBody::Lost as i32;
        }

        for entry in snapshots::seats(snapshot).iter() {
            in_flight[5] |= entry["last_hit_crate"].as_i32() != -1 && entry["hitstop"].as_i32() > 0;
        }

        let mut seen = false;
        for (index, flying) in in_flight.iter().enumerate() {
            if *flying {
                covered[index] = true;
                seen = true;
            }
        }

        if seen {
            continues(&played, start, &sim.config, &scene);
        }
    }

    for (field, was) in fields.iter().zip(covered) {
        assert!(was, "the scene resumes from a {field}");
    }
}

#[test]
fn a_wall_stops_a_crate() {
    let wall = ShipBlocker {
        area: Rect2::from_xywh(2.0, -1.0, 0.2, 2.0),
        top: 2.0,
        ..ShipBlocker::default()
    };
    let mut layout = flat_deck();
    layout.blockers = vec![wall];
    let mut sim = one_crate(
        1,
        Vec3::new(0.0, 0.0, 0.0),
        Some(sims::tilted(12.0, 0.0)),
        Some(layout),
    );
    sims::place(&mut sim, 0, Vec3::new(-10.0, 0.0, -3.0), 0.0);
    sims::step_ticks(&mut sim, 3 * Ticks::RATE);
    let crate_ = crate0(&sim);
    within(
        crate_.pos.x,
        2.0 - steamer_crate().radius,
        0.0001,
        "against the wall",
    );
    within(crate_.vel.x, 0.0, 0.0001, "with no speed into it");
    assert_eq!(crate_.body, PropBody::Grounded);
}

#[test]
fn a_crate_breaks_a_span_and_goes_through_it_into_the_sea() {
    let rules = rules();
    let edge = flat_deck().platforms[0].area.end().y;
    let mut sim = one_crate(1, Vec3::new(RAILED_X, 0.0, edge - 1.5), None, None);
    sims::place(&mut sim, 0, Vec3::new(10.0, 0.0, -2.0), 0.0);
    sim.state.props[0].vel = Vec3::new(0.0, 0.0, 4.0);
    let events = sims::step_ticks(&mut sim, 3 * Ticks::RATE);
    let broke = sims::of(&events, EventKind::RailingBroke);
    assert_eq!(broke.len(), 1, "the span it runs into breaks");
    assert_eq!([broke[0].railing, broke[0].prop, broke[0].seat], [2, 0, -1]);
    assert_eq!(sim.state.railing_hp[2], 0.0);
    assert_eq!(
        sim.state.railing_hp[0], rules.railing_hp,
        "the others stand whole"
    );
    assert_eq!(
        sims::of(&events, EventKind::PropLost).len(),
        1,
        "over the edge and lost to the sea"
    );
    assert_eq!(crate0(&sim).body, PropBody::Lost);
    assert!(crate0(&sim).pos.z > edge);
}

#[test]
fn a_slow_crate_is_held_by_a_span() {
    let rules = rules();
    let edge = flat_deck().platforms[0].area.end().y;
    let radius = steamer_crate().radius;
    let mut sim = one_crate(1, Vec3::new(RAILED_X, 0.0, edge - radius - 0.1), None, None);
    sims::place(&mut sim, 0, Vec3::new(10.0, 0.0, -2.0), 0.0);
    sim.state.props[0].vel = Vec3::new(0.0, 0.0, rules.railing_break_speed - 0.5).held();
    let events = sims::step_ticks(&mut sim, Ticks::RATE);
    assert!(sims::of(&events, EventKind::RailingBroke).is_empty());
    assert_eq!(
        sim.state.railing_hp[2], rules.railing_hp,
        "no damage below the break speed"
    );
    within(
        crate0(&sim).pos.z,
        edge - radius,
        0.0001,
        "held at the rail",
    );
    assert_eq!(crate0(&sim).body, PropBody::Grounded);
}

/// Two crates sliding into a span too slowly to break it.
#[test]
fn a_crate_meets_another_where_a_railing_held_it() {
    let rules = rules();
    let edge = flat_deck().platforms[0].area.end().y;
    let radius = steamer_crate().radius;
    let first_at = Vec3::new(RAILED_X, 0.0, edge - radius - 0.03).held();
    let crates = vec![
        deck::crate_at(first_at),
        deck::crate_at((first_at - Vec3::new(0.0, 0.0, radius * 2.0).held()).held()),
    ];
    let mut sim = sims::sim(1, None, Some(deck::crated(crates, None)));
    sims::place(&mut sim, 0, Vec3::new(10.0, 0.0, -2.0), 0.0);

    // A tick at rest first: a crate meets its deck's railings once it stands on the deck.
    step(&mut sim);
    let slide = Vec3::new(0.0, 0.0, rules.railing_break_speed - 0.5).held();
    assert!(
        slide.z * Ticks::SECONDS_PER_TICK > 0.03,
        "a tick's slide takes the first past the rail"
    );
    for crate_ in sim.state.props.iter_mut() {
        crate_.vel = slide;
    }

    step(&mut sim);
    let first = &sim.state.props[0];
    let second = &sim.state.props[1];
    within(
        first.pos.z,
        edge - radius,
        0.0001,
        "the railing holds the first",
    );
    within(
        second.pos.z,
        first.pos.z - (radius * 2.0),
        0.0001,
        "the second meets it there",
    );
}

/// MatchSim.Restore after the span broke, as a client's prediction does every snapshot.
#[test]
fn a_restored_crate_meets_the_spans_its_snapshot_has() {
    let rules = rules();
    let edge = flat_deck().platforms[0].area.end().y;
    let radius = steamer_crate().radius;
    let mut used = one_crate(1, Vec3::new(RAILED_X, 0.0, edge - radius - 0.1), None, None);
    sims::place(&mut used, 0, Vec3::new(10.0, 0.0, -2.0), 0.0);
    used.state.props[0].vel = Vec3::new(0.0, 0.0, rules.railing_break_speed - 0.5).held();
    let whole = used.snapshot();
    used.state.props[0].vel = Vec3::new(0.0, 0.0, 4.0);
    let events = sims::step_ticks(&mut used, Ticks::RATE);
    assert_eq!(
        sims::of(&events, EventKind::RailingBroke).len(),
        1,
        "the used sim's crate broke it"
    );
    used.restore(&whole);
    let mut rebuilt = MatchSim::from_snapshot(&whole, &used.config);
    for tick in 0..Ticks::RATE {
        step(&mut used);
        step(&mut rebuilt);
        assert!(
            snapshots::same(&used.snapshot(), &rebuilt.snapshot()),
            "the reset sim left the rebuilt one {} ticks after the reset",
            tick + 1
        );
    }

    let crate_ = crate0(&used);
    within(crate_.pos.z, edge - radius, 0.0001, "held at the span");
    assert_eq!(crate_.body, PropBody::Grounded);
}

#[test]
fn a_brace_halves_a_crate_s_knockback_but_does_not_stop_it() {
    let rules = rules();
    let mut sent = Vec::new();
    let mut stops = Vec::new();
    for braced in [false, true] {
        let mut sim = one_crate(1, Vec3::new(0.0, 0.0, -1.0), None, None);
        sims::place(&mut sim, 0, Vec3::new(0.0, 0.0, 0.5), -90.0);
        sim.state.props[0].vel = Vec3::new(0.0, 0.0, 4.0);
        let frame = sims::frame(0, Vec2::ZERO, if braced { BRACE } else { 0 }, f64::NAN);
        let mut hits = Vec::new();
        for _ in 0..Ticks::RATE {
            hits = sims::of(&sims::step_frame(&mut sim, frame, 1), EventKind::PropHit);
            if !hits.is_empty() {
                break;
            }
        }

        assert_eq!(hits.len(), 1, "braced: {braced}, hit");
        let player = &sim.state.seats[0];
        assert!(
            player.is_staggered(),
            "braced: {braced}, staggered all the same"
        );
        assert!(!player.bracing, "a hit takes the brace");
        sent.push(sims::sent(player).y);
        stops.push(player.hitstop);
    }

    within(
        sent[1],
        sent[0] * (1.0 - rules.crate_brace_reduction),
        0.0001,
        "the brace's share",
    );
    assert_eq!(stops[0], Ticks::from_seconds(rules.hitstop));
    assert_eq!(stops[1], Ticks::from_seconds(rules.hitstop_braced));
}

#[test]
fn a_crate_hit_freezes_the_brawler_and_the_crate_keeps_moving() {
    let rules = rules();
    let mut sim = one_crate(1, Vec3::new(0.0, 0.0, -1.0), None, None);
    sims::place(&mut sim, 0, Vec3::new(0.0, 0.0, 0.5), 0.0);
    sim.state.props[0].vel = Vec3::new(0.0, 0.0, 4.0);
    let mut hits = Vec::new();
    for _ in 0..Ticks::RATE {
        hits = sims::of(&step(&mut sim), EventKind::PropHit);
        if !hits.is_empty() {
            break;
        }
    }

    assert_eq!(hits.len(), 1, "the crate runs into the brawler");
    let stop = Ticks::from_seconds(rules.hitstop);
    let player = &sim.state.seats[0];
    let held = player.held_vel;
    assert_eq!(player.hitstop, stop);
    assert_eq!(player.vel, Vec3::ZERO, "the brawler holds still");
    assert!(
        held.z > crate0(&sim).vel.z,
        "holding back more speed than the crate keeps"
    );
    let mut crate_at = crate0(&sim).pos;
    for frozen in 0..stop {
        let player_at = sim.state.seats[0].pos;
        step(&mut sim);
        assert_eq!(
            sim.state.seats[0].pos.x, player_at.x,
            "frozen tick {frozen}: still"
        );
        assert!(
            crate0(&sim).pos.z > crate_at.z,
            "frozen tick {frozen}: the crate moves on"
        );
        crate_at = crate0(&sim).pos;
    }

    let player = &sim.state.seats[0];
    assert!(!player.is_frozen());
    assert_eq!(player.vel, held, "the knockback, held back till now");
}

#[test]
fn a_slow_crate_pushes_a_brawler_without_staggering_it() {
    let rules = rules();
    let mut sim = one_crate(1, Vec3::new(0.0, 0.0, -1.0), None, None);
    sims::place(&mut sim, 0, Vec3::new(0.0, 0.0, 0.0), 0.0);
    sim.state.props[0].vel = Vec3::new(0.0, 0.0, rules.crate_impact_speed - 0.5).held();
    let mut events = Vec::new();
    for _ in 0..Ticks::RATE {
        events.extend(step(&mut sim));
        if sim.state.seats[0].pos.z > 0.0 {
            break;
        }
    }

    let player = &sim.state.seats[0];
    assert!(player.pos.z > 0.0, "pushed along");
    assert_eq!(player.last_hit_crate, 0, "by the crate");
    assert!(player.vel.z > 0.0, "at the speed they share");
    within(
        player.vel.z,
        crate0(&sim).vel.z,
        0.0001,
        "the speed they share",
    );
    events.extend(sims::step_ticks(&mut sim, Ticks::RATE));
    let player = &sim.state.seats[0];
    assert!(
        sims::of(&events, EventKind::PropHit).is_empty(),
        "no impact"
    );
    assert!(!player.is_staggered());
    assert!(!player.is_frozen());
    assert!(
        player.pos.z - crate0(&sim).pos.z >= rules.body_radius + steamer_crate().radius - 0.0001,
        "and out of the crate"
    );
}

/// Within credit_window of seat 1's shove; past it, the crate is credited.
#[test]
fn a_push_takes_no_credit_from_a_fresh_shove() {
    let rules = rules();
    let window = Ticks::from_seconds(rules.credit_window);
    for since in [0, window] {
        let mut sim = one_crate(2, Vec3::new(0.0, 0.0, -1.0), None, None);
        sims::place(&mut sim, 0, Vec3::ZERO, 0.0);
        sims::place(&mut sim, 1, Vec3::new(-10.0, 0.0, 0.0), 0.0);
        let now = sim.state.tick;
        {
            let player = &mut sim.state.seats[0];
            player.stagger_ticks = Ticks::from_seconds(rules.stagger);
            player.last_hit_by = 1;
            player.last_hit_at = now - since;
        }
        sim.state.props[0].vel = Vec3::new(0.0, 0.0, rules.crate_impact_speed - 0.5).held();
        for _ in 0..Ticks::RATE {
            step(&mut sim);
            if sim.state.seats[0].pos.z > 0.0 {
                break;
            }
        }

        let player = &sim.state.seats[0];
        assert!(player.pos.z > 0.0, "pushed along");
        let credit = [player.last_hit_by, player.last_hit_crate];
        if since < window {
            assert_eq!(credit, [1, -1], "still seat 1's shove");
        } else {
            assert_eq!(credit, [-1, 0], "past the window, the crate's push");
        }
    }
}

/// The shove is past credit_window, but the crate's hit on seat 0 is within it.
#[test]
fn a_push_keeps_its_crate_s_fresh_shover_credit() {
    let rules = rules();
    let window = Ticks::from_seconds(rules.credit_window);
    for since in [0, window] {
        let mut sim = one_crate(2, Vec3::new(0.0, 0.0, -1.0), None, None);
        sims::place(&mut sim, 0, Vec3::ZERO, 0.0);
        sims::place(&mut sim, 1, Vec3::new(-10.0, 0.0, 0.0), 0.0);
        let now = sim.state.tick;
        {
            let player = &mut sim.state.seats[0];
            player.stagger_ticks = Ticks::from_seconds(rules.stagger);
            player.last_hit_by = 1;
            player.last_hit_crate = 0;
            player.last_hit_at = now - since;
        }
        {
            let crate_ = &mut sim.state.props[0];
            crate_.shoved_by = 1;
            crate_.shoved_at = now - window;
            crate_.vel = Vec3::new(0.0, 0.0, rules.crate_impact_speed - 0.5).held();
        }
        for _ in 0..Ticks::RATE {
            step(&mut sim);
            if sim.state.seats[0].pos.z > 0.0 {
                break;
            }
        }

        let player = &sim.state.seats[0];
        assert!(player.pos.z > 0.0, "pushed along");
        let credit = [player.last_hit_by, player.last_hit_crate];
        if since < window {
            assert_eq!(credit, [1, 0], "the crate's hit, still seat 1's");
        } else {
            assert_eq!(credit, [-1, 0], "past the window, the crate's push alone");
        }
    }
}

#[test]
fn a_seat_struck_by_the_crate_it_shoved_is_nobodys_knockout() {
    let rules = rules();
    for shover in [0, 1] {
        let mut sim = one_crate(2, Vec3::new(0.0, 0.0, -1.0), None, None);
        sims::place(&mut sim, 0, Vec3::ZERO, 0.0);
        sims::place(&mut sim, 1, Vec3::new(-10.0, 0.0, 0.0), 0.0);
        let now = sim.state.tick;
        let crate_ = &mut sim.state.props[0];
        crate_.shoved_by = shover;
        crate_.shoved_at = now;
        crate_.vel = Vec3::new(0.0, 0.0, rules.crate_impact_speed + 1.0).held();
        for _ in 0..Ticks::RATE {
            step(&mut sim);
            if sim.state.seats[0].last_hit_crate == 0 {
                break;
            }
        }
        let player = &sim.state.seats[0];
        let by = if shover == 1 { 1 } else { -1 };
        assert_eq!([player.last_hit_by, player.last_hit_crate], [by, 0]);
    }
}

#[test]
fn an_exit_a_crate_causes_credits_the_crate_and_its_shover() {
    let gap = sims::rail_gap(flat_deck().platforms[0].area.end().y);
    let crate_at = Vec3::new(gap.x, 0.0, -2.5);
    for shoved in [false, true] {
        let mut sim = one_crate(2, crate_at, Some(sims::tilted(0.0, 12.0)), None);
        let shover_z = crate_at.z - rules().body_radius - steamer_crate().radius - 0.3;
        sims::place(&mut sim, 0, Vec3::new(gap.x, 0.0, shover_z), 90.0);
        sims::place(&mut sim, 1, Vec3::new(gap.x, 0.0, gap.y - 0.7), 0.0);
        let mut told = MatchTranscript::new();
        let mut outs = Vec::new();
        let ticks = sims::to_the_cold();
        for tick in 0..ticks {
            let buttons = if shoved && tick == 0 { SHOVE } else { 0 };
            let events =
                sims::step_frame(&mut sim, sims::frame(0, Vec2::ZERO, buttons, f64::NAN), 1);
            told.add(&events);
            outs.extend(sims::of(&events, EventKind::SeatOut));
            if sim.is_over() {
                break;
            }
        }

        assert_eq!(outs.len(), 1, "shoved: {shoved}, the crate puts seat 1 out");
        assert_eq!(
            [outs[0].seat, outs[0].prop],
            [1, 0],
            "credited to the crate"
        );
        assert_eq!(
            outs[0].credit,
            if shoved { 0 } else { -1 },
            "and to its shover, if any"
        );
        let line = if shoved {
            "credit crate 0 shoved by seat 0"
        } else {
            "credit crate 0"
        };
        assert!(told.text().contains(line), "{line}");
    }
}

/// Then held, or back down to the deck's edge from `falls_at` to `falls_by` when given.
fn rising(metres: f64, seconds: f64, falls_at: f64, falls_by: f64) -> SinkScenario {
    let edge = flat_deck().freeboard;
    let mut rows = vec![[0.0, edge, 0.0, 0.0], [seconds, edge + metres, 0.0, 0.0]];
    if falls_at >= 0.0 {
        rows.push([falls_at, edge + metres, 0.0, 0.0]);
        rows.push([falls_by, edge, 0.0, 0.0]);
    }

    sims::scenario_of(&rows, 0.0)
}

fn water(sim: &MatchSim, point: Vec3) -> f64 {
    sim.schedule.pose_at(sim.state.tick - 1).water_height(point)
}

/// Test data: a negative `roof` is none.
fn roofed(at: Vec3, roof: f64) -> ShipLayout {
    let mut layout = deck::crated(vec![deck::crate_at(at)], None);
    if roof >= 0.0 {
        layout.platforms.push(ShipPlatform {
            name: "roof".into(),
            area: Rect2::from_xywh(-2.0, -4.0, 4.0, 8.0),
            height: roof,
            ..ShipPlatform::default()
        });
    }

    layout
}

fn until(sim: &mut MatchSim, body: PropBody, ticks: i32) -> Vec<SimEvent> {
    let mut events = Vec::new();
    for _ in 0..ticks {
        events.extend(step(sim));
        if sim.state.props[0].body == body {
            break;
        }
    }

    events
}

#[test]
fn the_water_floats_a_standing_crate_off_its_floor_and_it_rises_with_it() {
    let rules = rules();
    let at = Vec3::new(0.0, 0.0, 0.0);
    let mut sim = sims::sim(
        1,
        Some(rising(0.9, 3.0, -1.0, -1.0)),
        Some(roofed(at, -1.0)),
    );
    sims::place(&mut sim, 0, Vec3::new(-10.0, 0.0, 0.0), 0.0);
    let events = until(&mut sim, PropBody::Floating, 3 * Ticks::RATE);
    let afloat = sims::of(&events, EventKind::PropAfloat);
    assert_eq!(afloat.len(), 1, "the water lifts it off its floor");
    assert_eq!(afloat[0].prop, 0);
    assert_eq!(crate0(&sim).body, PropBody::Floating);
    let depth = water(&sim, crate0(&sim).pos);
    assert!(
        depth >= rules.crate_lift_depth,
        "once crate_lift_depth stands over its floor"
    );
    assert_eq!(
        crate0(&sim).pos.y,
        SimMath::max(depth - rules.crate_draft, 0.0),
        "crate_draft deep, on its floor"
    );
    let risen_from = crate0(&sim).pos.y;
    let events = sims::step_ticks(&mut sim, 3 * Ticks::RATE);
    let crate_ = crate0(&sim);
    let depth = water(&sim, crate_.pos);
    within(depth, 0.9, 0.0001, "the sea held 0.9 m over the deck");
    assert_eq!(
        crate_.body,
        PropBody::Floating,
        "short of crate_adrift_depth: still aboard"
    );
    within(
        crate_.pos.y,
        depth - rules.crate_draft,
        0.0001,
        "riding crate_draft deep in the water",
    );
    assert!(crate_.pos.y > risen_from, "risen with it");
    assert_eq!(
        Vec2::new(crate_.pos.x, crate_.pos.z).held(),
        Vec2::new(at.x, at.z),
        "where it lifted"
    );
    assert_eq!(crate_.surface, 0, "over the deck it stood on");
    assert!(
        sims::of(&events, EventKind::PropAfloat).is_empty(),
        "lifted once"
    );
    assert!(sims::of(&events, EventKind::PropLost).is_empty());
}

#[test]
fn an_open_deck_s_crate_is_swept_away_at_crate_adrift_depth() {
    let rules = rules();
    let mut sim = sims::sim(
        1,
        Some(rising(4.0, 2.0, -1.0, -1.0)),
        Some(roofed(Vec3::ZERO, -1.0)),
    );
    sims::place(&mut sim, 0, Vec3::new(-10.0, 0.0, 0.0), 0.0);
    let mut events = until(&mut sim, PropBody::Floating, 2 * Ticks::RATE);
    let mut depth = 0.0;
    for _ in 0..2 * Ticks::RATE {
        depth = water(&sim, crate0(&sim).pos);
        events.extend(step(&mut sim));
        if crate0(&sim).is_lost() {
            break;
        }
    }

    assert_eq!(
        sims::of(&events, EventKind::PropAfloat).len(),
        1,
        "afloat first"
    );
    let lost = sims::of(&events, EventKind::PropLost);
    assert_eq!(lost.len(), 1, "then the sea sweeps it away");
    assert_eq!(lost[0].prop, 0);
    assert!(
        depth < rules.crate_adrift_depth,
        "not while the water was shallower"
    );
    assert!(
        water(&sim, crate0(&sim).pos) >= rules.crate_adrift_depth,
        "but at it"
    );
    let feet = Vec3::new(0.0, 0.0, 0.0);
    assert!(
        sim.surfaces
            .borrow()
            .obstacle_contacts(
                &ObstacleBody {
                    ship_point: feet,
                    radius: rules.body_radius,
                    body_height: rules.body_height,
                    step: 0.0,
                    except_prop: Surfaces::NONE,
                    crawl_height: f64::INFINITY,
                    crawl_reach: -1.0,
                    there: false
                },
                None
            )
            .is_empty(),
        "and nothing stands where it was"
    );
}

#[test]
fn a_roofed_crate_is_lost_as_its_top_meets_the_ceiling() {
    let rules = rules();
    let roof = 2.0;
    let height = steamer_crate().height;
    assert!(
        roof - height + rules.crate_draft > rules.crate_adrift_depth,
        "deeper than the open deck's"
    );
    let mut sim = sims::sim(
        1,
        Some(rising(4.0, 2.0, -1.0, -1.0)),
        Some(roofed(Vec3::ZERO, roof)),
    );
    sims::place(&mut sim, 0, Vec3::new(-10.0, 0.0, 0.0), 0.0);
    let mut events = until(&mut sim, PropBody::Floating, 2 * Ticks::RATE);
    let mut top = 0.0;
    for _ in 0..2 * Ticks::RATE {
        top = crate0(&sim).pos.y + height;
        events.extend(step(&mut sim));
        if crate0(&sim).is_lost() {
            break;
        }
    }

    assert_eq!(
        sims::of(&events, EventKind::PropLost).len(),
        1,
        "lost under its roof"
    );
    assert!(top < roof, "not while its top was under the ceiling");
    assert!(crate0(&sim).pos.y + height >= roof, "but once it met it");
    assert!(
        water(&sim, crate0(&sim).pos) > rules.crate_adrift_depth,
        "past the open deck's depth"
    );
}

#[test]
fn a_floating_crate_still_stops_a_body_walking_into_it() {
    let rules = rules();
    let crate_def = steamer_crate();

    // The sea floats the crate while a body on the quay, 0.5 m up, wades in 0.1 m of it.
    let mut layout = roofed(Vec3::ZERO, -1.0);
    layout.platforms.push(ShipPlatform {
        name: "quay".into(),
        area: Rect2::from_xywh(-12.0, -4.0, 11.4, 8.0),
        height: 0.5,
        ..ShipPlatform::default()
    });
    let mut sim = sims::sim(1, Some(rising(0.6, 1.0, -1.0, -1.0)), Some(layout));
    let start = -crate_def.radius - rules.body_radius - 1.0;
    sims::place(&mut sim, 0, Vec3::new(start, 0.5, 0.0), 0.0);
    sims::step_ticks(&mut sim, 2 * Ticks::RATE);
    assert_eq!(crate0(&sim).body, PropBody::Floating, "afloat by the quay");
    assert_eq!(
        sim.state.seats[0].body,
        PlayerBody::Grounded,
        "the body wades on the quay"
    );
    sims::step_frame(
        &mut sim,
        sims::frame(0, Vec2::RIGHT, 0, f64::NAN),
        2 * Ticks::RATE,
    );
    let player = &sim.state.seats[0];
    assert_eq!(player.body, PlayerBody::Grounded, "still on the quay");
    assert!(
        player.pos.x - crate0(&sim).pos.x <= -(crate_def.radius + rules.body_radius) + 0.0001,
        "held off the crate as by one standing"
    );
    assert_eq!(crate0(&sim).body, PropBody::Floating);
}

#[test]
fn a_floating_crate_settles_on_its_floor_as_the_water_falls_back() {
    let rules = rules();
    let mut sim = sims::sim(
        1,
        Some(rising(0.6, 1.0, 2.0, 4.0)),
        Some(roofed(Vec3::ZERO, -1.0)),
    );
    sims::place(&mut sim, 0, Vec3::new(-10.0, 0.0, 0.0), 0.0);
    let mut events = until(&mut sim, PropBody::Floating, 2 * Ticks::RATE);
    assert_eq!(crate0(&sim).body, PropBody::Floating);
    events.extend(until(&mut sim, PropBody::Grounded, 4 * Ticks::RATE));
    assert_eq!(crate0(&sim).body, PropBody::Grounded, "set down again");
    assert!(
        water(&sim, crate0(&sim).pos) < rules.crate_lift_depth,
        "as the water fell back"
    );
    assert_eq!(crate0(&sim).pos.y, 0.0, "on its floor");
    assert_eq!(crate0(&sim).surface, 0);
    events.extend(sims::step_ticks(&mut sim, Ticks::RATE));
    assert_eq!(crate0(&sim).body, PropBody::Grounded, "and it stays there");
    assert_eq!(
        sims::of(&events, EventKind::PropAfloat).len(),
        1,
        "lifted once"
    );
    assert!(
        sims::of(&events, EventKind::PropLost).is_empty(),
        "never lost"
    );
}

#[test]
fn a_floating_crate_survives_snapshot_continuation() {
    let mut sim = sims::sim(
        1,
        Some(rising(1.5, 3.0, -1.0, -1.0)),
        Some(roofed(Vec3::ZERO, -1.0)),
    );
    sims::place(&mut sim, 0, Vec3::new(-10.0, 0.0, 0.0), 0.0);
    let mut played = vec![sim.snapshot()];
    let mut floating = Vec::new();
    for _ in 0..3 * Ticks::RATE {
        step(&mut sim);
        played.push(sim.snapshot());
        if crate0(&sim).body == PropBody::Floating {
            floating.push(played.len() - 1);
        }
    }

    assert!(floating.len() > 2, "the crate floats a while");
    assert!(crate0(&sim).is_lost(), "and is swept away");

    // As sims::step sends: no frame, the seat repeating its last.
    let starts = [
        floating[0] - 1,
        floating[0],
        floating[floating.len() / 2],
        floating[floating.len() - 1],
    ];
    for start in starts {
        continues(&played, start, &sim.config, &|_| vec![None]);
    }
}

/// From nearer than 1.6 m, the side holds it off till its feet clear the lid too late (#472).
#[test]
fn a_brawler_jumps_onto_a_still_crate_and_drops_off_a_sliding_one() {
    let rules = rules();
    let crate_def = steamer_crate();
    assert!(
        crate_def.height < rules.jump_height,
        "a jump clears a crate's lid"
    );
    let mut sim = one_crate(1, Vec3::ZERO, None, None);
    sims::place(&mut sim, 0, Vec3::new(-1.6, 0.0, 0.0), 0.0);
    sim.state.seats[0].vel = Vec3::new(3.0, 0.0, 0.0);
    sims::step_frame(
        &mut sim,
        sims::frame(0, Vec2::new(0.6, 0.0), JUMP, f64::NAN),
        1,
    );
    sims::step_frame(&mut sim, idle(0), Ticks::RATE);
    let lid = sim.surfaces.borrow().count();
    let player = &sim.state.seats[0];
    assert_eq!(player.body, PlayerBody::Grounded, "landed");
    assert_eq!(player.surface, lid, "on the crate's lid");
    within(
        player.pos.y,
        crate_def.height,
        0.0001,
        "at the lid's height",
    );
    sims::step_frame(&mut sim, idle(0), Ticks::RATE);
    assert_eq!(sim.state.seats[0].surface, lid, "and stays there");

    sim.state.props[0].vel = Vec3::new(0.0, 0.0, 2.0);
    let events = sims::step_frame(&mut sim, idle(0), Ticks::RATE);
    assert_eq!(
        sims::of(&events, EventKind::Fell).len(),
        1,
        "a sliding crate carries nobody"
    );
    let player = &sim.state.seats[0];
    assert_eq!(player.body, PlayerBody::Grounded);
    assert_eq!(player.surface, 0, "down on the deck");
    assert_eq!(player.pos.y, 0.0);
    assert!(
        sims::of(&events, EventKind::PropHit).is_empty(),
        "the lid slid out from under it"
    );
}

#[test]
fn a_crate_goes_down_a_stair_opening() {
    let layout = deck::layout("steamer");
    let bow_down = sims::tilted(12.0, 0.0);
    let mut sim = one_crate(
        1,
        Vec3::new(8.6, 0.0, 1.45),
        Some(bow_down),
        Some(layout.clone()),
    );
    sims::place(&mut sim, 0, Vec3::new(-17.5, 1.2, -2.5), 0.0);
    sims::step_ticks(&mut sim, 4 * Ticks::RATE);
    let crate_ = crate0(&sim);
    assert_eq!(crate_.body, PropBody::Grounded);
    assert_eq!(
        deck::name_of(&layout, crate_.surface),
        "lower deck",
        "down in the hold"
    );
    within(crate_.pos.y, -2.6, 0.0001, "on the lower deck");
}

fn continues(
    snapshots: &[Arc<Snapshot>],
    start: usize,
    config: &Arc<MatchConfig>,
    frames_at: &Scene,
) {
    let mut resumed = MatchSim::from_snapshot(&snapshots[start], config);
    let last = (Ticks::RATE as usize).min(snapshots.len() - 1 - start);
    for offset in 1..last + 1 {
        let tick = start + offset - 1;
        resumed.step(&frames_at(tick as i32));
        assert!(
            snapshots::same(&resumed.snapshot(), &snapshots[start + offset]),
            "continuation from tick {start} diverged at tick {tick}: {}",
            snapshots::differs(&resumed.snapshot(), &snapshots[start + offset])
        );
    }
}

#[test]
fn a_crate_over_the_tear_between_her_pieces_is_lost_to_the_sea() {
    let mut config = sinking::breaking(1, None);
    let schedule = config.schedule();
    let parted = (0..schedule.end_tick())
        .find(|&tick| schedule.pose_at(tick).standing.len() > 1)
        .expect("she parts");
    let fore = schedule.pose_at(parted).standing[1];
    let torn = schedule.span_of(fore).x;
    let stowed = Vec3::new(torn + 4.0, 0.0, 0.0);
    config.ship = Arc::new(deck::crated(
        vec![deck::crate_at(stowed)],
        Some((*config.ship).clone()),
    ));
    let mut sim = MatchSim::create(&Arc::new(config));
    sims::step_ticks(&mut sim, parted + 1);
    assert!(sim.state.props[0].is_loose(), "aboard as she parts");

    let tear = sinking::sea().tear;
    let crate_ = &mut sim.state.props[0];
    crate_.pos = Vec3::new(torn + tear * 0.5, crate_.pos.y, 0.0);
    crate_.vel = Vec3::new(-4.0, 0.0, 0.0);
    crate_.body = PropBody::Airborne;
    let events = sims::step_ticks(&mut sim, 1);
    assert!(
        sim.state.props[0].is_lost(),
        "not hung in the air at her torn end"
    );
    assert_eq!(sims::of(&events, EventKind::PropLost).len(), 1, "told once");
    let events = sims::step_ticks(&mut sim, Ticks::RATE);
    assert!(sims::of(&events, EventKind::PropLost).is_empty());
}
