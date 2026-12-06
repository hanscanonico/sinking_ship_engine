//! C#'s RestingPropsTests, test for test (from the Godot tests/unit/core/test_resting_props.gd).
//! Crates at rest are passed over (Hazards): stepping one would leave it as it is, so a match
//! plays the same whether they are or not — a laid deck's tables and chairs walked into,
//! shoved, lifted as the water comes, carried downhill as she heels and set down as it falls,
//! among laden crates sliding past their grip — and one continued from a snapshot of it, or
//! reset to one as a predicting client resets, plays on the same (D5). The Godot game's one
//! switch, Hazards.never_rest, is each match's own here (MatchSim::never_rest), and a snapshot
//! held "to the byte" there is held field for field (snapshots::same).
//!
//! C# tells a crate kept by a Restore from one made again by reference (ReferenceEquals);
//! the crates here are values, so MatchSim's hidden `remade` says which the last Restore made.

mod common;

use common::{deck, sims, sinking, snapshots};
use sim::faces::Up;
use sim::match_config::MatchConfig;
use sim::match_jump::MatchJump;
use sim::match_sim::MatchSim;
use sim::match_state::MatchPhase;
use sim::player_state::PlayerBody;
use sim::prop_stands::PropStands;
use sim::prop_state::PropBody;
use sim::rect2::Rect2;
use sim::ship_layout::ShipLayout;
use sim::ship_platform::ShipPlatform;
use sim::ship_prop::ShipProp;
use sim::sink_scenario::SinkScenario;
use sim::sinking::sink_timeline::EventKind as TimelineKind;
use sim::snapshot_field::Snapshot;
use sim::ticks::Ticks;
use sim::vec2::Vec2;
use sim::vec3::Vec3;
use sim::InputFrame;
use std::collections::HashSet;
use std::sync::Arc;

const SHOVE: i32 = InputFrame::SHOVE;

/// How long a match runs: calm, then flooding, heeling and draining.
const SECONDS: f64 = 26.0;

/// The steamer's watertight door in her engine room's after bulkhead: the x of its wall, and
/// the floor of its doorway.
const DOOR_X: f64 = -3.0;
const DOOR_FLOOR: f64 = -2.6;

/// Where seat 0 stands on the weak hull's fore piece once she has parted, between two crates:
/// clear of anything else by a metre and more, along z.
const BETWEEN: Vec3 = Vec3 {
    x: -1.75,
    y: 0.0,
    z: 0.25,
};

/// Two laid tables, a chair at each quarter, and two crates on the flat deck, a bridge 2.5 m
/// over its fore end: she is not gone while it stands out of the water.
fn layout() -> ShipLayout {
    let mut props: Vec<ShipProp> = Vec::new();
    for x in [-6.0, 0.0] {
        props.push(sims::table(Vec3::new(x, 0.0, 0.0)));
        let off = 0.82;
        props.push(sims::chair(Vec3::new(x + off, 0.0, 0.0), 180.0));
        props.push(sims::chair(Vec3::new(x - off, 0.0, 0.0), 0.0));
        props.push(sims::chair(Vec3::new(x, 0.0, off), -90.0));
        props.push(sims::chair(Vec3::new(x, 0.0, -off), 90.0));
    }

    props.push(deck::crate_at(Vec3::new(6.0, 0.0, -2.0)));
    props.push(deck::crate_at(Vec3::new(6.0, 0.0, 2.0)));
    let mut layout = deck::crated(props, None);
    layout.platforms.push(ShipPlatform {
        name: "bridge".into(),
        area: Rect2::from_xywh(11.0, -4.0, 4.0, 8.0),
        height: 2.5,
        ..ShipPlatform::default()
    });
    layout
}

/// Calm for eight seconds; sunk until the deck is 0.65 m under by fourteen, every piece afloat;
/// heeled a little to starboard by twenty, carrying them downhill — short of the sea sweeping
/// any off at her side (crate_adrift_depth); and risen until 0.2 m of water is left, every piece
/// set down again.
fn sinking() -> SinkScenario {
    let edge = deck::layout("flat_deck").freeboard;
    sims::scenario_of(
        &[
            [0.0, 0.0, 0.0, 0.0],
            [8.0, 0.0, 0.0, 0.0],
            [14.0, edge + 0.65, 0.0, 0.0],
            [20.0, edge + 0.65, 0.0, 4.0],
            [SECONDS, edge + 0.2, 0.0, 0.0],
        ],
        0.0,
    )
}

/// What each seat sends at a tick: seat 0 walks to and fro through the aft table's chairs and
/// shoves now and then; seat 1 walks into the fore table and back; seat 2 stands by the crates
/// and shoves them; seats 3 and 4 wait on the bridge, so the match goes on as the water takes
/// the others.
fn frames(tick: i32) -> Vec<Option<InputFrame>> {
    let shove = if tick % 45 < 2 { SHOVE } else { 0 };
    let to_and_fro = if (tick / 60) % 2 == 0 { 1.0 } else { -1.0 };
    vec![
        Some(sims::frame(
            0,
            Vec2::new(0.8 * to_and_fro, 0.25 * to_and_fro).held(),
            shove,
            0.0,
        )),
        Some(sims::frame(1, Vec2::new(-to_and_fro, 0.0), 0, 180.0)),
        Some(sims::frame(
            2,
            Vec2::new(0.0, 0.0),
            if tick % 70 < 2 { SHOVE } else { 0 },
            0.0,
        )),
        Some(sims::frame(3, Vec2::ZERO, 0, f64::NAN)),
        Some(sims::frame(4, Vec2::ZERO, 0, f64::NAN)),
    ]
}

fn started() -> MatchSim {
    let mut sim = sims::sim(5, Some(sinking()), Some(layout()));
    sims::place(&mut sim, 0, Vec3::new(-8.0, 0.0, 0.3), 0.0);
    sims::place(&mut sim, 1, Vec3::new(3.0, 0.0, 0.0), 180.0);
    sims::place(&mut sim, 2, Vec3::new(4.6, 0.0, -2.0), 0.0);
    sims::place(&mut sim, 3, Vec3::new(12.0, 2.5, -2.0), 0.0);
    sims::place(&mut sim, 4, Vec3::new(14.0, 2.5, 2.0), 0.0);
    sim
}

/// Every snapshot of the match, from its start, with crates at rest passed over or —
/// stepping — every crate stepped every tick.
fn played(stepping: bool) -> Vec<Arc<Snapshot>> {
    let mut sim = started();
    sim.never_rest = stepping;
    let mut snapshots = vec![sim.snapshot()];
    for tick in 0..Ticks::from_seconds(SECONDS) {
        sim.step(&frames(tick));
        snapshots.push(sim.snapshot());
    }

    snapshots
}

fn props(snapshot: &Snapshot) -> Arc<Vec<Arc<Snapshot>>> {
    snapshot["props"].as_records().clone()
}

/// Fails on the first of two runs' snapshots to part.
fn assert_alike(one: &[Arc<Snapshot>], other: &[Arc<Snapshot>], what: &str) {
    assert_eq!(one.len(), other.len());
    for (tick, (a, b)) in one.iter().zip(other).enumerate() {
        assert!(snapshots::same(a, b), "the two diverged {what} {tick}");
    }
}

#[test]
fn passing_over_crates_at_rest_changes_nothing() {
    let passed_over = played(false);
    let stepped = played(true);
    assert_alike(&passed_over, &stepped, "at tick");

    let mut moved = 0;
    let starts = layout().props;
    for entry in props(passed_over.last().expect("played")).iter() {
        let start = starts[entry["prop"].as_i32() as usize].pos;
        let went = entry["pos"].as_vec3().held().distance_to(start);
        moved += i32::from(Vec2::new(went, 0.0).held().x > 0.5);
        assert_eq!(
            entry["state"].as_i32(),
            PropBody::Grounded as i32,
            "every piece set down again"
        );
    }

    let mut lifted = HashSet::new();
    for snapshot in &passed_over {
        for entry in props(snapshot).iter() {
            if entry["state"].as_i32() == PropBody::Floating as i32 {
                lifted.insert(entry["prop"].as_i32());
            }
        }
    }

    assert!(moved > 5, "the furniture was pushed and carried about");
    assert_eq!(
        lifted.len(),
        starts.len(),
        "and the water lifted every piece"
    );
}

/// The steamer struck by the fast hit, a chair at rest in the doorway of her engine room's
/// after bulkhead, in its leaf's path: every snapshot from a second before the hit to a second
/// after the door is shut, crates at rest passed over or — stepping — every crate stepped
/// every tick.
fn door_shut_on_a_chair(stepping: bool) -> Vec<Arc<Snapshot>> {
    let mut scenario = sinking::scenario("steamer_open_sea");
    scenario.explicit_hit = Some(Arc::new(sinking::hit("fast")));
    let mut layout = deck::layout("steamer");
    layout
        .props
        .push(sims::chair(Vec3::new(DOOR_X + 0.1, DOOR_FLOOR, 0.0), 0.0));
    let mut sim = sims::sim(1, Some(scenario), Some(layout));
    sim.never_rest = stepping;
    sims::place(&mut sim, 0, Vec3::new(-17.0, 1.2, 0.0), 0.0);
    sim.state.tick = sim.schedule.hit_tick() - Ticks::RATE;
    sim.state.phase = MatchPhase::Live;
    let mut snapshots = Vec::new();
    while sim.state.tick < sim.schedule.physics_tick(20.0) + Ticks::RATE {
        sims::step_ticks(&mut sim, 1);
        snapshots.push(sim.snapshot());
    }

    snapshots
}

#[test]
fn a_door_shutting_on_furniture_at_rest_pushes_it_as_when_every_crate_steps() {
    let passed_over = door_shut_on_a_chair(false);
    let stepped = door_shut_on_a_chair(true);
    assert_alike(&passed_over, &stepped, "ticks in:");

    let start = Vec3::new(DOOR_X + 0.1, DOOR_FLOOR, 0.0).held();
    let props = props(passed_over.last().expect("played"));
    let chair = props.last().expect("the chair");
    assert!(
        chair["pos"].as_vec3().distance_to(start) > 0.1,
        "the leaf pushed the chair"
    );
}

#[test]
fn a_match_among_furniture_continues_from_any_snapshot() {
    let played = played(false);
    let config = Arc::clone(&started().config);
    for start in [
        Ticks::from_seconds(5.0),
        Ticks::from_seconds(14.0),
        Ticks::from_seconds(21.0),
    ] {
        let mut resumed = MatchSim::from_snapshot(&played[start as usize], &config);
        for tick in start..start + Ticks::RATE {
            resumed.step(&frames(tick));
            assert!(
                snapshots::same(&resumed.snapshot(), &played[tick as usize + 1]),
                "continued from tick {start}, it diverged at tick {tick}"
            );
        }
    }
}

#[test]
fn a_match_reset_to_an_earlier_snapshot_plays_it_again_the_same() {
    let played = played(false);
    let mut sim = started();
    for tick in 0..Ticks::from_seconds(15.0) {
        sim.step(&frames(tick));
    }

    // A predicting client resets its own sim to the host's older snapshot and runs on.
    let start = Ticks::from_seconds(12.0);
    sim.restore(&played[start as usize]);
    for tick in start..start + (2 * Ticks::RATE) {
        sim.step(&frames(tick));
        assert!(
            snapshots::same(&sim.snapshot(), &played[tick as usize + 1]),
            "reset to tick {start}, it diverged at tick {tick}"
        );
    }
}

#[test]
fn a_match_reset_to_its_own_snapshot_keeps_its_crates_as_they_stand() {
    let played = played(false);
    let mut sim = started();
    let start = Ticks::from_seconds(3.0);
    let mut then = None;
    for tick in 0..Ticks::from_seconds(6.0) {
        if tick == start {
            then = Some(sim.snapshot());
        }

        sim.step(&frames(tick));
    }

    let then = then.expect("taken");
    let count = sim.state.props.len();
    sim.restore(&then);
    let mut kept = 0;
    let entries = props(&then);
    for index in 0..count {
        if !sim.remade[index] {
            kept += 1;
        }

        assert!(Arc::ptr_eq(
            &sim.state.props[index].to_dict(),
            &entries[index]
        ));
    }

    assert!(kept > 0, "a crate still as it stood is kept");
    assert!(kept < count, "one moved since is made again");
    for tick in start..start + (2 * Ticks::RATE) {
        sim.step(&frames(tick));
        assert!(
            snapshots::same(&sim.snapshot(), &played[tick as usize + 1]),
            "reset to tick {start}, it diverged at tick {tick}"
        );
    }
}

fn stands(sim: &MatchSim) -> PropStands {
    let faces = sim.pieces.borrow_mut().faces(0);
    let deck = faces.borrow_mut().surfaces(Up::Deck as i32, None);
    let stands = deck.borrow().stands.clone();
    stands
}

/// Reset again and again, out of order, a used match stands its crates on her decks as one made
/// fresh from the same snapshot does — those it kept where they stood, those it made again
/// stood anew (MatchSim::restore) — holds that snapshot to the byte and plays on from it as the
/// fresh one does.
#[test]
fn a_match_reset_out_of_order_stands_and_plays_as_one_made_fresh() {
    let played = played(false);
    let config: Arc<MatchConfig> = Arc::clone(&started().config);
    let mut sim = started();
    for tick in 0..Ticks::from_seconds(15.0) {
        sim.step(&frames(tick));
    }

    let mut kept = 0;
    let mut made = 0;
    for seconds in [14.0, 5.0, 21.0, 12.0, 12.5] {
        let start = Ticks::from_seconds(seconds);
        sim.restore(&played[start as usize]);
        for &anew in &sim.remade {
            kept += i32::from(!anew);
            made += i32::from(anew);
        }

        let mut fresh = MatchSim::from_snapshot(&played[start as usize], &config);
        assert!(
            snapshots::same(&sim.snapshot(), &played[start as usize]),
            "at {start}"
        );
        let stood = stands(&sim);
        let fresh_stood = stands(&fresh);
        assert_eq!(
            stood.feet, fresh_stood.feet,
            "reset to {start}, the crates' feet"
        );
        assert_eq!(stood.gone, fresh_stood.gone, "and which stand, at {start}");
        for tick in start..start + Ticks::RATE {
            sim.step(&frames(tick));
            fresh.step(&frames(tick));
            assert!(
                snapshots::same(&sim.snapshot(), &fresh.snapshot()),
                "reset to tick {start}, it left the fresh one at {tick}"
            );
        }
    }

    assert!(kept > 0, "crates as they stood were kept");
    assert!(made > 0, "and crates moved since made again");
}

/// The weak hull's match a second after she parts, seat 0 on her fore piece's deck between two
/// crates at rest gripping it — crate 3 a hair past its reach — and crate 2 sent sliding into
/// it: every snapshot from then on for a second, crates at rest passed over or — stepping —
/// every crate stepped every tick.
fn pushed_into_a_crate_on_a_piece(stepping: bool) -> Vec<Arc<Snapshot>> {
    let match_rules = Arc::new(sinking::match_rules("default"));
    let mut config = MatchConfig::from_rules(
        &match_rules,
        sinking::pinned_seed("breaks_in_two"),
        2,
        "steamer_weak",
        Some(&sinking::fleet()),
    );
    config.countdown_ticks = 0;

    // (Her layout and its props are this config's own, loaded anew, where the Godot test
    // copies them; here the layout is copied before her sinking is asked for.)
    let rules = Arc::clone(&config.rules);
    let reach = config.ship.props[3].radius + rules.body_radius;
    let props = [2usize, 3];
    let spots = [BETWEEN.z - reach - 0.02, BETWEEN.z + reach + 0.005];
    let mut ship = (*config.ship).clone();
    for &prop in &props {
        ship.props[prop].grip_angle_deg = 30.0;
    }

    config.ship = Arc::new(ship);
    let config = Arc::new(config);
    let schedule = config.schedule();
    let mut tick = 0;
    for told in &schedule.timeline().expect("a physical sinking").events {
        if told.kind == TimelineKind::Parted {
            tick = schedule.physics_tick(told.seconds) + Ticks::RATE;
            break;
        }
    }

    let mut sim = MatchSim::from_snapshot(&MatchJump::snapshot(&config, tick), &config);
    sim.never_rest = stepping;
    let fore = sim.pose().standing[1];
    let faces = sim.pieces.borrow_mut().faces(fore);
    let deck = faces.borrow_mut().surfaces(Up::Deck as i32, None);
    let deck = deck.borrow();
    {
        let player = &mut sim.state.seats[0];
        player.piece = fore;
        player.pos = BETWEEN;
        player.vel = Vec3::ZERO;
        player.body = PlayerBody::Grounded;
        player.surface = deck.under(player.pos, rules.step_height, sim::Surfaces::NONE);
    }
    for (index, &prop) in props.iter().enumerate() {
        let crate_ = &mut sim.state.props[prop];
        crate_.pos = Vec3::new(BETWEEN.x, 0.0, spots[index]).held();
        crate_.vel = Vec3::ZERO;
        crate_.body = PropBody::Grounded;
        crate_.surface = deck.under(crate_.pos, rules.step_height, sim::Surfaces::NONE);
    }
    drop(deck);

    let idle = sims::frames(&[
        sims::frame(0, Vec2::ZERO, 0, f64::NAN),
        sims::frame(1, Vec2::ZERO, 0, f64::NAN),
    ]);

    // Two ticks for the two to come to rest where they stand.
    sims::step(&mut sim, Some(&idle), 2);
    sim.state.props[2].vel = Vec3::new(0.0, 0.0, 6.0);
    let mut snapshots = Vec::new();
    for _ in 0..Ticks::RATE {
        sims::step(&mut sim, Some(&idle), 1);
        snapshots.push(sim.snapshot());
    }

    snapshots
}

#[test]
fn a_body_pushed_into_a_crate_at_rest_on_a_piece_of_her_meets_it_that_tick() {
    let passed_over = pushed_into_a_crate_on_a_piece(false);
    let stepped = pushed_into_a_crate_on_a_piece(true);
    assert_alike(&passed_over, &stepped, "ticks in:");

    let first = &passed_over[0];
    assert_eq!(
        snapshots::seats(first)[0]["last_hit_crate"].as_i32(),
        3,
        "the body pushed into crate 3 met it that tick"
    );
    let pushed = props(first)[3]["pos"].as_vec3();
    assert!(pushed.z > BETWEEN.z + 0.86, "and pushed it on");
}
