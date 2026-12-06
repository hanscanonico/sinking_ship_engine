//! C#'s RailingDamageTests, test for test (from the Godot
//! tests/unit/core/test_railing_damage.gd). Railings take damage (SH10): a vault over a span
//! costs it vault_damage, and a span with no hits left is broken — gone from Surfaces as a
//! failed one is, holding nothing. Crates breaking spans are props.rs'. Where the Godot suite
//! takes a match only for its pose, the pose is a schedule's built as a match builds it
//! (deck::match_pose).

mod common;

use common::{deck, matches, sims};
use sim::input_frame::InputFrame;
use sim::match_sim::MatchSim;
use sim::player_state::{PlayerBody, PlayerState};
use sim::sim_event::{EventKind, SimEvent};
use sim::sim_math::SimMath;
use sim::ticks::Ticks;
use sim::vec2::Vec2;
use sim::vec3::Vec3;
use std::sync::Arc;

/// Clear of the flat deck's railing gaps on either side.
const RAILED_X: f64 = -8.0;

/// The flat deck's starboard span aft of the gap, which RAILED_X stands by.
const SPAN: i32 = 2;

const SHOVE: i32 = InputFrame::SHOVE;

fn starboard_edge() -> f64 {
    deck::layout("flat_deck").platforms[0].area.end().y
}

/// Where a body's centre stands when it is pressed against the starboard rail.
fn pinned_z() -> f64 {
    starboard_edge() - matches::rules().body_radius
}

/// The rail contacts of a body's circle on the deck at a point, as a sim's surfaces have them.
fn contacts_in(sim: &MatchSim, at: Vec3) -> usize {
    let rules = matches::rules();
    sim.surfaces
        .borrow()
        .rail_contacts(
            at,
            rules.body_radius,
            0,
            rules.step_height,
            rules.railing_height,
            None,
            None,
        )
        .len()
}

/// The schedule's failed spans and the match's broken ones are one mask (D7, SH6): both gone,
/// and the others standing.
#[test]
fn a_failed_span_and_a_broken_one_are_both_gone() {
    let rules = matches::rules();
    let layout = Arc::new(deck::layout("flat_deck"));
    let mut surfaces = deck::surfaces(&layout);
    let mut copy = (*deck::match_pose(&layout, None)).clone();
    copy.broken_railings = vec![0];
    let pose = Arc::new(copy);
    surfaces.honour(&pose, Some(&[SPAN]), None, false);
    let radius = rules.body_radius;
    let contacts = |surfaces: &sim::Surfaces, at: Vec3| {
        surfaces
            .rail_contacts(
                at,
                radius,
                0,
                rules.step_height,
                rules.railing_height,
                None,
                None,
            )
            .len()
    };

    // Each a little into its rail.
    let into = pinned_z() + 0.1;
    let port = Vec3::new(RAILED_X, 0.0, -into).held();
    let starboard = Vec3::new(RAILED_X, 0.0, into).held();
    let aft_of_the_gap = Vec3::new(10.0, 0.0, into).held();
    assert_eq!(contacts(&surfaces, port), 0, "the failed span is gone");
    assert_eq!(contacts(&surfaces, starboard), 0, "the broken one too");
    assert_eq!(contacts(&surfaces, aft_of_the_gap), 1, "the rest stand");
    surfaces.honour(&pose, None, None, false);
    assert_eq!(
        contacts(&surfaces, starboard),
        1,
        "honour holds only what it is told"
    );
}

/// The steamer lays a long side's railing as touching spans no longer than
/// tools/gen_steamer.py's RAIL_SECTION, so a break — a crate, or three vaults — opens a stretch
/// of a side, never all of it; and touching spans still hold as one rail.
#[test]
fn a_steamer_span_is_a_stretch_of_a_side() {
    let layout = deck::layout("steamer");
    let mut main_port_aft = 0;
    for railing in &layout.railings {
        assert!(
            railing.from.distance_to(railing.to) <= 3.5,
            "a span is a stretch"
        );
        let along_port =
            SimMath::is_equal_approx(railing.from.y, -5.0) && railing.to.y == railing.from.y;
        if along_port && railing.from.x >= -14.0 && railing.to.x <= 3.5 {
            main_port_aft += 1;
        }
    }

    assert!(
        main_port_aft > 1,
        "the main deck's 17.5 m aft port side is several spans"
    );
}

/// Seat 0 throws one quick shove at seat 1, pinned against the starboard rail at RAILED_X,
/// while seat 2 stands well clear; steps until the vault and returns its tick's events.
fn vault(sim: &mut MatchSim) -> Vec<SimEvent> {
    let rules = matches::rules();
    let target_z = pinned_z();
    sims::place(
        sim,
        0,
        Vec3::new(RAILED_X, 0.0, target_z - (rules.body_radius * 2.0) - 0.3),
        90.0,
    );
    sims::place(sim, 1, Vec3::new(RAILED_X, 0.0, target_z), -90.0);
    sims::place(sim, 2, Vec3::new(RAILED_X - 3.0, 0.0, 0.0), 0.0);
    for tick in 0..Ticks::RATE {
        let buttons = if tick == 0 { SHOVE } else { 0 };
        let events = sims::step_frame(sim, sims::frame(0, Vec2::ZERO, buttons, 90.0), 1);
        if !sims::of(&events, EventKind::Vaulted).is_empty() {
            return events;
        }
    }

    panic!("seat 1 never vaults");
}

/// Seat 2 walks to starboard into the span for two seconds.
fn walk_into_the_span(sim: &mut MatchSim) -> PlayerState {
    sims::step_frame(
        sim,
        sims::frame(2, Vec2::DOWN, 0, f64::NAN),
        2 * Ticks::RATE,
    );
    sim.state.seats[2].clone()
}

#[test]
fn vault_damages_the_span() {
    let rules = matches::rules();
    let mut sim = sims::sim(3, None, None);
    assert_eq!(
        sim.state.railing_hp.len(),
        sim.config.ship.railings.len(),
        "one per span"
    );
    let events = vault(&mut sim);
    let span = SPAN as usize;
    assert_eq!(
        sim.state.railing_hp[span],
        rules.railing_hp - rules.vault_damage,
        "one hit off"
    );
    for (index, &hp) in sim.state.railing_hp.iter().enumerate() {
        if index != span {
            assert_eq!(hp, rules.railing_hp, "span {index} untouched");
        }
    }

    assert!(sim.state.railing_hp[span] > 0.0, "not broken by one vault");
    assert!(sims::of(&events, EventKind::RailingBroke).is_empty());
}

#[test]
fn broken_span_lets_bodies_fall() {
    let rules = matches::rules();
    let mut sim = sims::sim(3, None, None);
    sim.state.railing_hp[SPAN as usize] = rules.vault_damage;
    let events = vault(&mut sim);
    let broke = sims::of(&events, EventKind::RailingBroke);
    assert_eq!(broke.len(), 1, "the last hit breaks it");
    assert_eq!(
        [broke[0].railing, broke[0].seat, broke[0].prop],
        [SPAN, 1, -1],
        "by seat 1's vault"
    );
    assert_eq!(sim.state.railing_hp[SPAN as usize], 0.0);
    assert_eq!(sim.state.broken_railings(), vec![SPAN]);
    let at_the_rail = Vec3::new(RAILED_X - 3.0, 0.0, pinned_z() + 0.1).held();
    assert_eq!(
        contacts_in(&sim, at_the_rail),
        0,
        "Surfaces no longer has the span"
    );
    let walker = walk_into_the_span(&mut sim);
    assert!(
        walker.pos.z > starboard_edge(),
        "walked out where the rail was"
    );
    assert_ne!(walker.body, PlayerBody::Grounded, "and over the edge");

    // Broken stays broken through a snapshot: the rebuilt ship has no span there.
    let resumed = MatchSim::from_snapshot(&sim.snapshot(), &sim.config);
    assert_eq!(contacts_in(&resumed, at_the_rail), 0);
}

#[test]
fn unbroken_span_still_holds() {
    let rules = matches::rules();
    let mut sim = sims::sim(3, None, None);
    vault(&mut sim);
    assert!(sim.state.railing_hp[SPAN as usize] > 0.0);
    let walker = walk_into_the_span(&mut sim);
    assert_eq!(walker.body, PlayerBody::Grounded, "still on deck");
    sims::within(walker.pos.z, pinned_z(), 0.0001, "held at the damaged rail");
    assert_eq!(
        sim.state.railing_hp[SPAN as usize],
        rules.railing_hp - rules.vault_damage,
        "walking costs it nothing"
    );
}

/// broken_railings() is worked out once per change of the hits, not per call: a span broken
/// inside a tick, after the tick has asked once, is in the next answer; one written in place
/// outside any tick too; and a match restored from a snapshot answers as the snapshot has its
/// railings. An answer already handed out stays as it was. (C# holds the answer asked again to
/// be the very same list; here each answer is the caller's own copy, held equal.)
#[test]
fn the_broken_railings_follow_every_hit() {
    let rules = matches::rules();
    let mut sim = sims::sim(3, None, None);
    let whole = sim.state.broken_railings();
    assert!(whole.is_empty(), "none broken yet");
    assert_eq!(
        sim.state.broken_railings(),
        whole,
        "asked again, the same answer"
    );
    let before = sim.snapshot();
    sim.state.railing_hp[SPAN as usize] = rules.vault_damage;
    assert!(
        sim.state.broken_railings().is_empty(),
        "a damaged span is not broken"
    );
    vault(&mut sim);
    assert_eq!(sim.state.broken_railings(), vec![SPAN], "broken mid-tick");
    assert!(whole.is_empty(), "the earlier answer is not edited");
    sim.state.railing_hp[0] = 0.0;
    assert_eq!(
        sim.state.broken_railings(),
        vec![0, SPAN],
        "written in place"
    );
    let after = sim.snapshot();
    sim.restore(&before);
    assert!(
        sim.state.broken_railings().is_empty(),
        "restored to whole railings"
    );
    sim.restore(&after);
    assert_eq!(
        sim.state.broken_railings(),
        vec![0, SPAN],
        "and to broken ones"
    );
    sim.state.railing_hp[0] = rules.railing_hp;
    assert_eq!(sim.state.broken_railings(), vec![SPAN], "mended in place");
}
