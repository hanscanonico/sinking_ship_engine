//! JumpTests, from the Godot tests/unit/core/test_jump.gd, test for test. The jump (SH4b, D8): a
//! press from the ground lifts the feet jump_height and gravity brings them down; railings still
//! hold a jumper, a deck overhead stops one, and a shove still reaches one level enough to touch.

mod common;

use std::sync::Arc;

use common::{deck, sims, sinking, snapshots};
use sim::brawl_rules::BrawlRules;
use sim::player_state::{PlayerAction, PlayerBody};
use sim::rect2::Rect2;
use sim::ship_blocker::ShipBlocker;
use sim::sim_event::{EventKind, SimEvent};
use sim::sim_math::SimMath;
use sim::snapshot_field::Snapshot;
use sim::{InputFrame, MatchConfig, MatchSim, ShipLayout, Ticks, Vec2, Vec2i, Vec3};

const JUMP: i32 = InputFrame::JUMP;
const SHOVE: i32 = InputFrame::SHOVE;
const BRACE: i32 = InputFrame::BRACE;
const GROUNDED: PlayerBody = PlayerBody::Grounded;
const AIRBORNE: PlayerBody = PlayerBody::Airborne;

/// Longer than any jump is in the air.
const FLIGHT_LIMIT: i32 = 2 * Ticks::RATE;

fn rules() -> BrawlRules {
    deck::rules()
}

fn planar(vector: Vec3) -> Vec2 {
    Vec2::new(vector.x, vector.z).held()
}

fn frame(seat: i32, move_: Vec2, buttons: i32) -> InputFrame {
    sims::frame(seat, move_, buttons, f64::NAN)
}

fn idle(seat: i32) -> InputFrame {
    frame(seat, Vec2::ZERO, 0)
}

fn rect(x: f64, y: f64, w: f64, h: f64) -> Rect2 {
    Rect2::new(Vec2::new(x, y), Vec2::new(w, h))
}

/// A steamer that never moves, its lower deck dry.
fn steamer_sim(seats: i32) -> MatchSim {
    sims::sim(seats, Some(sinking::calm()), Some(deck::layout("steamer")))
}

/// The flat deck with one box blocker on it, from a bottom up to a top.
fn boxed(area: Rect2, top: f64, bottom: f64) -> ShipLayout {
    let mut layout = deck::layout("flat_deck");
    layout.blockers = vec![ShipBlocker {
        area,
        bottom,
        top,
        ..ShipBlocker::default()
    }];
    layout
}

/// The flat deck with a crate 1.2 m high on it, a perch a body on the deck can still shove someone
/// standing on: x 1…3, z −1…1.
fn crate_sim(seats: i32) -> MatchSim {
    sims::sim(
        seats,
        None,
        Some(boxed(rect(1.0, -1.0, 2.0, 2.0), 1.2, 0.0)),
    )
}

/// Steps a sim, a seat sending a frame every tick and the others repeating theirs, until that seat
/// is back on the ground; returns the highest its feet went and the ticks it was up, counting the
/// press.
fn fly(sim: &mut MatchSim, seat: i32, frame: InputFrame) -> (f64, i32) {
    let s = seat as usize;
    let mut apex = sim.state.seats[s].pos.y;
    let mut ticks = 0;
    let press = InputFrame::new(seat, 0, frame.move_, frame.buttons | JUMP, frame.look_yaw);
    sims::step_frame(sim, press, 1);
    while sim.state.seats[s].body == AIRBORNE && ticks < FLIGHT_LIMIT {
        ticks += 1;
        apex = SimMath::max(apex, sim.state.seats[s].pos.y);
        sims::step_frame(sim, frame, 1);
    }

    (apex, ticks)
}

/// Steps a seat, already in the air, with an empty frame until it lands.
fn fly_on(sim: &mut MatchSim, seat: i32) -> (f64, i32) {
    let s = seat as usize;
    let mut apex = sim.state.seats[s].pos.y;
    let mut ticks = 1;
    while sim.state.seats[s].body == AIRBORNE && ticks < FLIGHT_LIMIT {
        sims::step_frame(sim, idle(seat), 1);
        apex = SimMath::max(apex, sim.state.seats[s].pos.y);
        ticks += 1;
    }

    (apex, ticks)
}

#[test]
fn the_rules_refuse_a_jump_over_a_railing() {
    assert!(rules().problems().is_empty(), "the shipped numbers hold");
    let mut high = rules();
    high.jump_height = high.railing_height;
    assert_eq!(
        high.problems(),
        vec!["brawl rules: jump_height must be below railing_height".to_string()]
    );
    let mut floaty = rules();
    floaty.air_control = 1.5;
    assert_eq!(
        floaty.problems(),
        vec!["brawl rules: air_control must be within 0…1".to_string()]
    );
    let mut dear = rules();
    dear.jump_cost = dear.stamina_max + 1.0;
    assert_eq!(
        dear.problems(),
        vec!["brawl rules: jump_cost must not exceed stamina_max".to_string()]
    );
}

#[test]
fn a_jump_rises_to_its_height_and_lands() {
    let rules = rules();

    // Level, and tilted past the grip angle: the apex is jump_height in ship space either way,
    // measured from the deck the feet left.
    for lean in [Vec2::ZERO, Vec2::new(12.0, 8.0)] {
        let mut sim = sims::sim(1, Some(sims::tilted(lean.x, lean.y)), None);
        sims::place(&mut sim, 0, Vec3::ZERO, 0.0);
        sims::step_frame(&mut sim, frame(0, Vec2::ZERO, JUMP), 1);
        let player = &sim.state.seats[0];
        assert_eq!(
            player.body, AIRBORNE,
            "lean {lean:?}: off the ground on the press"
        );
        assert!(player.vel.y > 0.0, "lean {lean:?}: rising");
        let (apex, ticks) = fly_on(&mut sim, 0);
        let player = &sim.state.seats[0];
        assert!(
            (apex - rules.jump_height).abs() <= 0.02,
            "lean {lean:?}: its height"
        );
        assert_eq!(player.body, GROUNDED, "lean {lean:?}: down again");
        assert_eq!(player.surface, 0);
        assert_eq!(player.pos.y, 0.0);
        assert_eq!(player.vel.y, 0.0);
        assert!(
            (15..=21).contains(&ticks),
            "lean {lean:?}: about 0.6 s in the air"
        );
    }
}

#[test]
fn holding_jump_does_not_hop_again() {
    let mut sim = sims::sim(1, None, None);
    sims::place(&mut sim, 0, Vec3::ZERO, 0.0);
    let mut take_offs = 0;
    let held = frame(0, Vec2::ZERO, JUMP);
    for _ in 0..3 * Ticks::RATE {
        let before = sim.state.seats[0].body;
        sims::step_frame(&mut sim, held, 1);
        if before == GROUNDED && sim.state.seats[0].body == AIRBORNE {
            take_offs += 1;
        }
    }

    assert_eq!(take_offs, 1, "held for three seconds: one jump");
    assert_eq!(sim.state.seats[0].body, GROUNDED);
    sims::step_frame(&mut sim, idle(0), 1);
    sims::step_frame(&mut sim, held, 1);
    assert_eq!(
        sim.state.seats[0].body, AIRBORNE,
        "let go and pressed again: another"
    );
}

#[test]
fn a_jump_does_not_clear_a_railing() {
    let rules = rules();

    // Running at the starboard rail, clear of its gap, and jumping at every distance from it a
    // run-up can: the feet never top the rail, so it holds every one.
    let edge = deck::layout("flat_deck").platforms[0].area.end().y;
    for ticks_before in 0..12 {
        let mut sim = sims::sim(1, None, None);
        sims::place(&mut sim, 0, Vec3::new(-8.0, 0.0, edge - 2.5), 90.0);
        let run = frame(0, Vec2::DOWN, 0);
        sims::step_frame(&mut sim, run, ticks_before);
        let (apex, _) = fly(&mut sim, 0, run);
        let player = &sim.state.seats[0];
        assert!(apex < rules.railing_height, "below the rail's top");
        assert!(
            !player.is_out(),
            "jumping {ticks_before} ticks in: still aboard"
        );
        assert_eq!(
            player.body, GROUNDED,
            "jumping {ticks_before} ticks in: back on deck"
        );
        assert!(
            player.pos.z < edge,
            "jumping {ticks_before} ticks in: inside the rail"
        );
    }
}

#[test]
fn a_jump_reaches_the_hatch_top() {
    let rules = rules();

    // The steamer's hatch is 0.8 m high, x 4…8 on the main deck: a walk is stopped at its side,
    // and so is a jump taken a stride short of it — in the air a body steps onto nothing, so the
    // side holds it off until its feet clear it (#472) — but one taken from further back clears
    // the side and lands on top — a hatch as high on the flat deck, as a run-up aft of the
    // steamer's passes under her boat deck.
    let mut walked = steamer_sim(1);
    sims::place(&mut walked, 0, Vec3::new(2.0, 0.0, 0.0), 0.0);
    sims::step_frame(&mut walked, frame(0, Vec2::RIGHT, 0), Ticks::RATE);
    assert!(
        (walked.state.seats[0].pos.x - (4.0 - rules.body_radius)).abs() <= 0.001,
        "held"
    );
    assert_eq!(walked.state.seats[0].pos.y, 0.0);

    let run = frame(0, Vec2::RIGHT, 0);
    let mut short_of = steamer_sim(1);
    sims::place(&mut short_of, 0, Vec3::new(2.0, 0.0, 0.0), 0.0);
    while short_of.state.seats[0].pos.x < 3.0 {
        sims::step_frame(&mut short_of, run, 1);
    }

    fly(&mut short_of, 0, run);
    assert_eq!(
        short_of.state.seats[0].pos.y, 0.0,
        "a stride short: held off, back on the deck"
    );

    let mut sim = sims::sim(1, None, Some(boxed(rect(4.0, -1.0, 4.0, 2.0), 0.8, 0.0)));
    sims::place(&mut sim, 0, Vec3::ZERO, 0.0);
    while sim.state.seats[0].pos.x < 2.0 {
        sims::step_frame(&mut sim, run, 1);
    }

    fly(&mut sim, 0, run);
    let player = &sim.state.seats[0];
    assert_eq!(player.body, GROUNDED);
    assert!((player.pos.y - 0.8).abs() <= 0.0001, "on the hatch top");
    assert!((4.0..=8.0).contains(&player.pos.x));
    assert_eq!(
        player.stagger_ticks, 0,
        "a jump up costs nothing on landing"
    );
}

#[test]
fn a_jump_under_a_low_deck_stops_at_the_ceiling() {
    let rules = rules();

    // The wheelhouse: the boat deck at 2.5 m under the bridge at 4.7 m, 2.2 m of headroom; a full
    // jump would put the head 0.4 m into the bridge.
    let mut sim = steamer_sim(1);
    sims::place(&mut sim, 0, Vec3::new(-2.5, 2.5, 0.0), 0.0);
    let (apex, _) = fly(&mut sim, 0, idle(0));
    let ceiling = 4.7 - rules.body_height;
    assert!(
        (apex - ceiling).abs() <= 0.0001,
        "the head stops at the bridge"
    );
    assert!(apex - 2.5 < rules.jump_height, "short of a full jump");
    let player = &sim.state.seats[0];
    assert_eq!(player.body, GROUNDED);
    assert_eq!(player.pos.y, 2.5, "back on the wheelhouse floor");
    assert_eq!(player.stagger_ticks, 0);

    // Under the main deck, the lower deck's 2.6 m leaves a full jump its room.
    let mut below = steamer_sim(1);
    sims::place(&mut below, 0, Vec3::new(-9.0, -2.6, 0.0), 0.0);
    let (low, _) = fly(&mut below, 0, idle(0));
    assert!(
        low <= -rules.body_height,
        "the head never through the main deck"
    );
    assert!((below.state.seats[0].pos.y + 2.6).abs() <= 0.0001);

    // In a doorway the lintel, 2.1 m up, is the ceiling.
    let mut doorway = steamer_sim(1);
    sims::place(&mut doorway, 0, Vec3::new(-2.5, 2.5, 1.4), 0.0);
    let (door, _) = fly(&mut doorway, 0, idle(0));
    assert!(
        (door - (2.5 + 2.1 - rules.body_height)).abs() <= 0.0001,
        "under the lintel"
    );
}

/// A head stopped at a slab's underside stays out of it: its feet are a float32, and one that
/// rounded up left the head a hair inside, so the next tick held the body as standing in the slab
/// and threw it out past the slab's nearest edge, metres off, through every wall between (the
/// Titanic's deckhouses, under a 10.8 m slab).
#[test]
fn a_jump_under_a_slab_lands_where_it_rose() {
    let rules = rules();
    for step in 0..11 {
        let underside = rules.body_height + 0.3 + (step as f64 * 0.05);
        let mut sim = sims::sim(
            1,
            None,
            Some(boxed(
                rect(-6.0, -6.0, 12.0, 12.0),
                underside + 0.2,
                underside,
            )),
        );
        sims::place(&mut sim, 0, Vec3::ZERO, 0.0);
        fly(&mut sim, 0, idle(0));
        let player = &sim.state.seats[0];
        assert_eq!(
            planar(player.pos),
            Vec2::ZERO,
            "slab at {underside:.2} m: still under it"
        );
        assert_eq!(player.body, GROUNDED, "slab at {underside:.2} m: landed");
    }
}

#[test]
fn an_exhausted_seat_cannot_jump() {
    let rules = rules();
    let mut sim = sims::sim(1, None, None);
    sims::place(&mut sim, 0, Vec3::ZERO, 0.0);
    sim.state.seats[0].stamina = rules.stamina_max * 0.5;
    sim.state.seats[0].exhausted = true;
    sims::step_frame(&mut sim, frame(0, Vec2::ZERO, JUMP), 1);
    assert_eq!(sim.state.seats[0].body, GROUNDED, "exhausted: no jump");

    let mut short_of = sims::sim(1, None, None);
    sims::place(&mut short_of, 0, Vec3::ZERO, 0.0);
    short_of.state.seats[0].stamina = rules.jump_cost * 0.5;
    sims::step_frame(&mut short_of, frame(0, Vec2::ZERO, JUMP), 1);
    assert_eq!(
        short_of.state.seats[0].body, GROUNDED,
        "short of jump_cost: no jump"
    );
}

#[test]
fn a_jump_costs_stamina() {
    let rules = rules();
    let mut sim = sims::sim(1, None, None);
    sims::place(&mut sim, 0, Vec3::ZERO, 0.0);
    sims::step_frame(&mut sim, frame(0, Vec2::ZERO, JUMP), 1);
    let player = &sim.state.seats[0];
    assert!((player.stamina - (rules.stamina_max - rules.jump_cost)).abs() <= 0.0001);
    assert!(player.stamina_wait > 0, "spending restarts the wait");
    assert!(!player.exhausted);

    // Jump after jump, each pressed as the last lands, until one is refused: about
    // stamina_max / jump_cost of them, and a few more the regen buys back.
    let mut jumps = 1;
    while sim.state.seats[0].body == AIRBORNE && jumps < 30 {
        fly_on(&mut sim, 0);
        sims::step_frame(&mut sim, idle(0), 1);
        sims::step_frame(&mut sim, frame(0, Vec2::ZERO, JUMP), 1);
        if sim.state.seats[0].body == AIRBORNE {
            jumps += 1;
        }
    }

    let from_full = (rules.stamina_max / rules.jump_cost) as i32;
    assert!(
        (from_full..=from_full + 3).contains(&jumps),
        "hop after hop runs out"
    );
    let player = &sim.state.seats[0];
    assert_eq!(player.body, GROUNDED, "the last press is refused");
    assert!(player.stamina < rules.jump_cost);
}

#[test]
fn no_jump_while_bracing_charging_or_staggered() {
    let rules = rules();
    let press = frame(0, Vec2::ZERO, JUMP);

    // Bracing: rooted until the brace is let go.
    let mut braced = sims::sim(1, None, None);
    sims::place(&mut braced, 0, Vec3::ZERO, 0.0);
    sims::step_frame(&mut braced, frame(0, Vec2::ZERO, BRACE), 3);
    assert!(braced.state.seats[0].bracing);
    sims::step_frame(&mut braced, frame(0, Vec2::ZERO, BRACE | JUMP), 1);
    assert_eq!(braced.state.seats[0].body, GROUNDED, "bracing: no jump");
    sims::step_frame(&mut braced, idle(0), 1);
    sims::step_frame(&mut braced, press, 1);
    assert_eq!(
        braced.state.seats[0].body, AIRBORNE,
        "the brace let go: a jump"
    );

    // Charging, winding up, or in the shove's recovery.
    let mut charging = sims::sim(1, None, None);
    sims::place(&mut charging, 0, Vec3::ZERO, 0.0);
    sims::step_frame(
        &mut charging,
        frame(0, Vec2::ZERO, SHOVE),
        Ticks::from_seconds(rules.charge_threshold) + 1,
    );
    assert_eq!(charging.state.seats[0].action, PlayerAction::Charge);
    sims::step_frame(&mut charging, frame(0, Vec2::ZERO, SHOVE | JUMP), 1);
    assert_eq!(charging.state.seats[0].body, GROUNDED, "charging: no jump");

    let mut together = sims::sim(1, None, None);
    sims::place(&mut together, 0, Vec3::ZERO, 0.0);
    sims::step_frame(&mut together, frame(0, Vec2::ZERO, SHOVE | JUMP), 1);
    assert_eq!(
        together.state.seats[0].action,
        PlayerAction::Windup,
        "the shove wins"
    );
    assert_eq!(
        together.state.seats[0].body, GROUNDED,
        "winding up: no jump"
    );

    let mut whiffed = sims::sim(1, None, None);
    sims::place(&mut whiffed, 0, Vec3::ZERO, 0.0);
    sims::step_frame(&mut whiffed, frame(0, Vec2::ZERO, SHOVE), 1);
    while whiffed.state.seats[0].action != PlayerAction::Recovery {
        sims::step_frame(&mut whiffed, idle(0), 1);
    }

    sims::step_frame(&mut whiffed, press, 1);
    assert_eq!(
        whiffed.state.seats[0].body, GROUNDED,
        "a whiff's recovery: no jump"
    );

    // Staggered: the press is not read at all.
    let mut staggered = sims::sim(1, None, None);
    sims::place(&mut staggered, 0, Vec3::ZERO, 0.0);
    staggered.state.seats[0].stagger_ticks = 5;
    sims::step_frame(&mut staggered, press, 4);
    assert_eq!(
        staggered.state.seats[0].body, GROUNDED,
        "staggered: no jump"
    );

    // Frozen in a hit-stop: a press held through it counts as it ends.
    let mut frozen = sims::sim(1, None, None);
    sims::place(&mut frozen, 0, Vec3::ZERO, 0.0);
    frozen.state.seats[0].hitstop = 3;
    sims::step_frame(&mut frozen, press, 3);
    assert_eq!(frozen.state.seats[0].body, GROUNDED, "frozen: no jump");
    sims::step_frame(&mut frozen, press, 1);
    assert_eq!(
        frozen.state.seats[0].body, AIRBORNE,
        "pressed in the stop, held after: a jump"
    );

    // In the air: a press does nothing, and is not saved for the landing.
    let mut falling = sims::sim(1, None, None);
    sims::place(&mut falling, 0, Vec3::ZERO, 0.0);
    sims::step_frame(&mut falling, press, 1);
    sims::step_frame(&mut falling, idle(0), 1);
    let vel_y = falling.state.seats[0].vel.y;
    sims::step_frame(&mut falling, press, 1);
    assert!(
        falling.state.seats[0].vel.y < vel_y,
        "no second jump in the air"
    );
    fly_on(&mut falling, 0);
    assert_eq!(
        falling.state.seats[0].body, GROUNDED,
        "and lands, held or not"
    );
}

#[test]
fn a_shove_misses_feet_above_its_reach_and_hits_a_low_jumper() {
    let rules = rules();

    // A shove reaches a body whose feet are within body_height of its shover's, up or down
    // (ShoveResolver.lands). From the deck a jump never leaves that: the jumper is hit. From a
    // 1.2 m crate it does: the jumper rises out of reach.
    for perch in [0.0, 1.2] {
        let mut sim = if perch > 0.0 {
            crate_sim(2)
        } else {
            sims::sim(2, None, None)
        };
        sims::place(&mut sim, 0, Vec3::new(0.3, 0.0, 0.0), 0.0);
        sims::place(&mut sim, 1, Vec3::new(1.5, perch, 0.0), 180.0);
        sims::step_frame(&mut sim, frame(1, Vec2::ZERO, JUMP), 1);
        sims::step(
            &mut sim,
            Some(&sims::frames(&[frame(0, Vec2::ZERO, SHOVE), idle(1)])),
            1,
        );
        let mut hits: Vec<SimEvent> = Vec::new();
        let mut reached: Vec<f64> = Vec::new();
        for _ in 0..10 {
            let events = sims::step_frame(&mut sim, idle(0), 1);
            hits.extend(sims::of(&events, EventKind::ShoveLanded));
            let shover = &sim.state.seats[0];
            if shover.action == PlayerAction::Active {
                reached.push(sim.state.seats[1].pos.y - shover.pos.y);
            }
        }

        assert!(!reached.is_empty(), "perch {perch}: the shove was thrown");
        reached.sort_by(f64::total_cmp);
        if perch > 0.0 {
            assert!(hits.is_empty(), "jumping off the crate: out of reach");
            assert!(
                reached[0] >= rules.body_height,
                "the feet were above it all window"
            );
        } else {
            assert_eq!(hits.len(), 1, "jumping off the deck: hit in the air");
            assert!(reached[reached.len() - 1] < rules.body_height);
        }
    }

    // Standing on the crate, not jumping, the same shove lands.
    let mut standing = crate_sim(2);
    sims::place(&mut standing, 0, Vec3::new(0.3, 0.0, 0.0), 0.0);
    sims::place(&mut standing, 1, Vec3::new(1.5, 1.2, 0.0), 180.0);
    sims::step_frame(&mut standing, frame(0, Vec2::ZERO, SHOVE), 1);
    let landed = sims::of(
        &sims::step_frame(&mut standing, idle(0), 6),
        EventKind::ShoveLanded,
    );
    assert_eq!(landed.len(), 1, "a body on the crate is in reach");
}

#[test]
fn a_jumper_shoved_in_the_air_flies_with_full_knockback() {
    let rules = rules();
    let mut sim = sims::sim(2, None, None);
    sims::place(&mut sim, 0, Vec3::new(-0.6, 0.0, 0.0), 0.0);
    sims::place(&mut sim, 1, Vec3::new(0.6, 0.0, 0.0), 180.0);

    // The jumper steers back toward the shover all the while: a staggered body has no say in the
    // air.
    let back = frame(1, Vec2::LEFT, 0);
    let both = sims::frames(&[idle(0), back]);
    sims::step_frame(&mut sim, frame(1, Vec2::LEFT, JUMP), 1);
    sims::step(
        &mut sim,
        Some(&sims::frames(&[frame(0, Vec2::ZERO, SHOVE), back])),
        1,
    );
    let mut hit = false;
    while !hit {
        let events = sims::step(&mut sim, Some(&both), 1);
        hit = !sims::of(&events, EventKind::ShoveLanded).is_empty();
    }

    let jumper = &sim.state.seats[1];
    assert_eq!(jumper.body, AIRBORNE, "hit in the air");
    assert!(
        (sims::sent(jumper).x - rules.knockback).abs() <= 0.0001,
        "the full knockback"
    );
    while sim.state.seats[1].is_frozen() {
        sims::step(&mut sim, Some(&both), 1);
    }

    let mut flown = 0;
    while sim.state.seats[1].body == AIRBORNE {
        assert!(
            (planar(sim.state.seats[1].vel).x - rules.knockback).abs() <= 0.0001,
            "no friction in the air"
        );
        sims::step(&mut sim, Some(&both), 1);
        flown += 1;
    }

    assert!(flown > 3, "it flew a while");
    sims::step(&mut sim, Some(&both), 1);
    assert!(
        sim::sim_math::SimMath::round_to_single(planar(sim.state.seats[1].vel).length())
            < rules.knockback,
        "the deck's friction takes over"
    );
}

#[test]
fn a_jump_goes_up_the_worlds_up() {
    let rules = rules();

    // A jump rises along the world's up, not the deck's (D8, SH32): from rest on a deck past the
    // grip angle it comes down where it left — the deck's pull across it in the air undoes the
    // lean of its take-off — while the body beside it that stayed slid on downhill; a jump never
    // carries a body uphill.
    let mut sim = sims::sim(2, Some(sims::tilted(rules.grip_angle_deg + 8.0, 0.0)), None);
    sims::place(&mut sim, 0, Vec3::new(0.0, 0.0, -2.0), 0.0);
    sims::place(&mut sim, 1, Vec3::new(0.0, 0.0, 2.0), 0.0);
    let downhill = planar(sim.pose().ship_gravity(rules.gravity))
        .normalized()
        .held();
    sims::step_frame(&mut sim, frame(1, Vec2::ZERO, JUMP), 1);
    assert!(
        planar(sim.state.seats[1].vel).dot(downhill) < 0.0,
        "it leaves leaning up the deck"
    );
    let mut flown = 1;
    let both = sims::frames(&[idle(0), idle(1)]);
    while sim.state.seats[1].body == AIRBORNE {
        sims::step(&mut sim, Some(&both), 1);
        flown += 1;
    }

    let slid = planar((sim.state.seats[0].pos - Vec3::new(0.0, 0.0, -2.0)).held()).dot(downhill);
    let flew = planar((sim.state.seats[1].pos - Vec3::new(0.0, 0.0, 2.0)).held()).dot(downhill);
    assert!(flown > 3, "it flew a while");
    assert!(slid > 0.1, "the idle body slid");
    assert!(
        flew.abs() <= 0.15,
        "the jumper came down where it left, to a tick"
    );
}

#[test]
fn a_jump_landing_does_not_stagger() {
    let rules = rules();
    let mut sim = sims::sim(1, None, None);
    sims::place(&mut sim, 0, Vec3::ZERO, 0.0);
    let mut events = sims::step_frame(&mut sim, frame(0, Vec2::ZERO, JUMP), 1);
    while sim.state.seats[0].body == AIRBORNE {
        events.extend(sims::step_frame(&mut sim, idle(0), 1));
    }

    let landed = sims::of(&events, EventKind::Landed);
    assert_eq!(landed.len(), 1);
    assert_eq!(landed[0].stagger_ticks, 0, "a jump in place lands clean");
    assert_eq!(sim.state.seats[0].stagger_ticks, 0);

    // Off the hatch, a jump costs what stepping off would: the drop below its take-off. At a walk,
    // short of the forecastle's ladder ahead, which a run's jump comes down on.
    let mut off = steamer_sim(1);
    sims::place(&mut off, 0, Vec3::new(5.0, 0.8, 0.0), 0.0);
    let walk = (Vec2::RIGHT * 0.4).held();
    let run = frame(0, walk, 0);
    while off.state.seats[0].pos.x < 7.2 {
        sims::step_frame(&mut off, run, 1);
    }

    let mut down = sims::step_frame(&mut off, frame(0, walk, JUMP), 1);
    while off.state.seats[0].body == AIRBORNE {
        down.extend(sims::step_frame(&mut off, run, 1));
    }

    let thud = sims::of(&down, EventKind::Landed);
    assert_eq!(thud.len(), 1);
    assert_eq!(off.state.seats[0].pos.y, 0.0, "down on the main deck");
    assert_eq!(
        thud[0].stagger_ticks,
        Ticks::from_seconds(0.8 * rules.fall_stagger_per_m)
    );
}

#[test]
fn air_control_is_limited() {
    let rules = rules();

    // From a standstill, pushing forward the whole jump steers it a little — never the walk a body
    // on the deck reaches in the same time.
    let mut sim = sims::sim(2, None, None);
    sims::place(&mut sim, 0, Vec3::new(0.0, 0.0, -2.0), 0.0);
    sims::place(&mut sim, 1, Vec3::new(0.0, 0.0, 2.0), 0.0);
    let forward = Vec2::RIGHT;
    sims::step(
        &mut sim,
        Some(&sims::frames(&[
            frame(0, forward, JUMP),
            frame(1, forward, 0),
        ])),
        1,
    );
    let mut airborne = 1;
    let both = sims::frames(&[frame(0, forward, 0), frame(1, forward, 0)]);
    while sim.state.seats[0].body == AIRBORNE {
        sims::step(&mut sim, Some(&both), 1);
        airborne += 1;
    }

    // Steered every tick it was up, the take-off's and the landing's too.
    let steered = planar(sim.state.seats[0].vel).x;
    let most = rules.ground_accel * rules.air_control * Ticks::to_seconds(airborne);
    assert!(steered > 0.0, "the air steers");
    assert!(steered <= most + 0.0001, "at air_control of ground_accel");
    assert!(steered < rules.walk_speed * 0.5, "far from a walk");
    assert!(
        (planar(sim.state.seats[1].vel).x - rules.walk_speed).abs() <= 0.0001,
        "the walker is at full pace"
    );

    // Running and letting go in the air: the speed is kept, not braked.
    let mut runner = sims::sim(1, None, None);
    sims::place(&mut runner, 0, Vec3::new(-8.0, 0.0, 0.0), 0.0);
    sims::step_frame(&mut runner, frame(0, forward, 0), Ticks::RATE);
    sims::step_frame(&mut runner, frame(0, forward, JUMP), 1);
    while runner.state.seats[0].body == AIRBORNE {
        sims::step_frame(&mut runner, idle(0), 1);
        let running = &runner.state.seats[0];
        if running.body == AIRBORNE {
            assert!(
                (planar(running.vel).x - rules.walk_speed).abs() <= 0.0001,
                "kept"
            );
        }
    }
}

/// The frames of the continuation test's three seats on a tick.
fn script(tick: i32) -> Vec<Option<InputFrame>> {
    let jump = if tick == 0 || tick == Ticks::RATE {
        JUMP
    } else {
        0
    };
    let lead = if tick == 4 { JUMP } else { 0 };
    vec![
        Some(InputFrame::new(0, tick, Vec2i::ZERO, jump, 0)),
        Some(InputFrame::new(
            1,
            tick,
            InputFrame::quantize(Vec2::RIGHT),
            lead,
            0,
        )),
        Some(InputFrame::new(
            2,
            tick,
            Vec2i::ZERO,
            if tick == 2 { JUMP } else { 0 },
            0,
        )),
    ]
}

/// Rebuilds a sim from snapshots at a start and steps it a second on, fed the frames of each tick;
/// fails the test when it leaves the recording.
fn continues(snapshots: &[Arc<Snapshot>], start: usize, config: &Arc<MatchConfig>) {
    let mut resumed = MatchSim::from_snapshot(&snapshots[start], config);
    let last = (Ticks::RATE as usize).min(snapshots.len() - 1 - start);
    for offset in 1..last + 1 {
        resumed.step(&script((start + offset - 1) as i32));
        assert!(
            snapshots::same(&resumed.snapshot(), &snapshots[start + offset]),
            "continuation from tick {start} diverged at tick {}",
            start + offset - 1
        );
    }
}

#[test]
fn a_jump_continues_exactly_from_any_snapshot() {
    // On the steamer: seat 0 jumps under the bridge, its head stopped by it, twice; seat 1 runs
    // out of the saloon and jumps in its doorway, under the lintel, and comes down against the
    // hatch's side; seat 2 jumps in place on the main deck. A sim rebuilt from a snapshot taken
    // rising, at the apex or falling continues as the first did.
    let mut sim = steamer_sim(3);
    sims::place(&mut sim, 0, Vec3::new(-2.5, 2.5, 0.0), 0.0);
    sims::place(&mut sim, 1, Vec3::new(2.0, 0.0, 0.0), 0.0);
    sims::place(&mut sim, 2, Vec3::new(-8.0, 0.0, 3.0), 0.0);
    let mut played = vec![sim.snapshot()];
    for tick in 0..2 * Ticks::RATE {
        sim.step(&script(tick));
        played.push(sim.snapshot());
    }

    let mut covered = [("rising", false), ("apex", false), ("falling", false)];
    for start in 0..played.len() - 1 {
        let mut seen = false;
        for entry in snapshots::seats(&played[start]).iter() {
            if !entry["jumped"].as_bool() {
                continue;
            }

            let rising = entry["vel"].as_vec3().y;
            let moment = if rising > 0.0 {
                0
            } else if rising == 0.0 {
                1
            } else {
                2
            };
            covered[moment].1 = true;
            seen = true;
        }

        if seen {
            continues(&played, start, &sim.config);
        }
    }

    for (moment, seen) in covered {
        assert!(seen, "resumed from a jump {moment}");
    }

    let mut doorway: f64 = 0.0;
    for snapshot in &played {
        doorway = SimMath::max(doorway, snapshots::seats(snapshot)[1]["pos"].as_vec3().y);
    }

    assert!(
        (doorway - (2.1 - rules().body_height)).abs() <= 0.0001,
        "seat 1 met the lintel"
    );
}
