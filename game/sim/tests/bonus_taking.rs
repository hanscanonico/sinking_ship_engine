//! C#'s BonusTakingTests, test for test (from the Godot tests/unit/core/test_bonus_taking.gd).
//! Taking a bonus (#307, #310): a Grab press takes a bonus in reach before any prop, as it takes
//! a prop — on its feet on her decks, idle, neither staggered nor frozen, within grab reach
//! beyond the body's edge and the bonus's, in front, at a height it reaches, no blocker between
//! — but with the hands full too. It is used up at once: gone from the snapshot and one more
//! among the seat's bonuses, beside any it had, until the seat is out.

mod common;

use common::{deck, matches, sims, snapshots};
use sim::grab_reach::GrabReach;
use sim::input_frame::InputFrame;
use sim::match_sim::MatchSim;
use sim::player_state::{PlayerAction, PlayerBody};
use sim::ship_layout::ShipLayout;
use sim::sim_event::{EventKind, SimEvent};
use sim::ticks::Ticks;
use sim::vec2::Vec2;
use sim::vec3::Vec3;
use std::sync::Arc;

const GRAB: i32 = InputFrame::GRAB;

/// Where BelowDecks' hold has its spot, and a body standing aft of it, facing it, its edge well
/// within grab reach of the bonus's.
fn spot() -> Vec3 {
    Vec3::new(-9.5, -2.0, 0.0).held()
}

fn beside() -> Vec3 {
    Vec3::new(-10.4, -2.0, 0.0).held()
}

fn grabbing(seat: i32) -> InputFrame {
    sims::frame(seat, Vec2::ZERO, GRAB, f64::NAN)
}

fn idle(seat: i32) -> InputFrame {
    sims::frame(seat, Vec2::ZERO, 0, f64::NAN)
}

/// So many seats in BelowDecks' hold — a layout's when given — with a Double life lying at its
/// spot and no plan to bring another, seat 0 beside it facing it.
fn with_a_bonus(seats: i32, layout: Option<ShipLayout>) -> MatchSim {
    let mut sim = sims::bonus_sim(
        Some(matches::bonus_rules_of(600.0, 45.0, 0.0, 2, None)),
        seats,
        layout,
        None,
    );
    sims::bring_aboard(&mut sim, 0, 0);
    sims::place(&mut sim, 0, beside(), 0.0);
    sim
}

fn seat_bonuses(sim: &mut MatchSim, seat: usize) -> Vec<i32> {
    snapshots::seats(&sim.snapshot())[seat]["bonuses"]
        .as_ints()
        .to_vec()
}

fn aboard(sim: &mut MatchSim) -> Arc<Vec<Arc<sim::snapshot_field::Snapshot>>> {
    sim.snapshot()["bonuses"].as_records().clone()
}

#[test]
fn a_grab_press_takes_a_bonus_in_reach() {
    assert_eq!(sims::hold_spot(0).held(), spot(), "the hold's spot");
    assert_eq!(
        sims::by_hold_spot(0).held(),
        beside(),
        "and where a body takes its bonus"
    );
    let mut sim = with_a_bonus(1, None);
    let events = sims::step_frame(&mut sim, grabbing(0), 1);
    assert!(
        sim.state.bonuses.is_empty(),
        "used up at once: no longer aboard"
    );
    assert_eq!(
        sim.state.seats[0].bonuses,
        vec![0],
        "the seat's bonus: a Double life"
    );
    let taken = sims::of(&events, EventKind::BonusTaken);
    assert_eq!(taken.len(), 1, "and says so");
    assert_eq!(taken[0].seat, 0);
    assert_eq!(taken[0].bonus, 0);
    assert_eq!(taken[0].spot, 0);
    assert_eq!(seat_bonuses(&mut sim, 0), vec![0], "the snapshot holds it");
    assert!(aboard(&mut sim).is_empty(), "and the bonus gone");
}

#[test]
fn a_grab_needs_the_bonus_in_reach_in_front_and_at_hand_height() {
    let rules = matches::rules();
    let edge = rules.body_radius + matches::double_life().radius + rules.grab_reach;
    let cone = rules.grab_cone_deg;
    let places = [
        spot() - Vec3::new(edge - 0.01, 0.0, 0.0),
        spot() - Vec3::new(edge + 0.01, 0.0, 0.0),
        spot() - Vec3::new(1.0, 0.0, 0.0),
        spot() - Vec3::new(1.0, 0.0, 0.0),
        spot() - Vec3::new(1.0, 0.0, 0.0),
        Vec3::new(spot().x - 0.8, 0.0, 0.0),
    ];
    let facings = [0.0, 0.0, 180.0, cone - 1.0, cone + 1.0, 0.0];
    let takes = [0, -1, -1, 0, -1, -1];
    let cases = [
        "within grab_reach of both edges",
        "beyond it",
        "behind",
        "inside the cone",
        "outside it",
        "on the deck over it",
    ];
    for index in 0..cases.len() {
        let mut sim = with_a_bonus(1, None);
        sims::place(&mut sim, 0, places[index], facings[index]);
        sims::step_frame(&mut sim, grabbing(0), 1);
        let took: Vec<i32> = if takes[index] != -1 {
            vec![takes[index]]
        } else {
            Vec::new()
        };
        assert_eq!(sim.state.seats[0].bonuses, took, "{}", cases[index]);
        assert_eq!(
            sim.state.bonuses.len(),
            if takes[index] == -1 { 1 } else { 0 },
            "{}",
            cases[index]
        );
    }
}

/// The hands may be full: a seat holding a ring takes a bonus in reach and keeps its ring.
#[test]
fn full_hands_take_a_bonus_and_keep_the_prop() {
    let ring = deck::lifebuoy(spot() + Vec3::new(0.0, 0.0, 2.0), -1);
    let mut sim = with_a_bonus(
        1,
        Some(deck::crated(vec![ring], Some(sims::below_decks(1)))),
    );
    sims::hand(&mut sim, 0, 0);
    let events = sims::step_frame(&mut sim, grabbing(0), 1);
    assert_eq!(sim.state.seats[0].bonuses, vec![0], "the bonus taken");
    assert_eq!(sim.state.props[0].holder, 0, "the ring still in its hands");
    assert!(
        sims::of(&events, EventKind::PropLetGo).is_empty(),
        "never let go of"
    );
    sims::step_frame(&mut sim, idle(0), 1);
    let events = sims::step_frame(&mut sim, grabbing(0), 1);
    assert_eq!(
        sim.state.props[0].holder, -1,
        "with no bonus left, a press lets go"
    );
    assert_eq!(sims::of(&events, EventKind::PropLetGo).len(), 1);
}

/// A bonus in reach comes before a prop in reach, even a nearer one: one press does what the
/// trip down was for, and the next takes the prop.
#[test]
fn a_bonus_comes_before_a_prop() {
    let ring = deck::lifebuoy(beside() + Vec3::new(0.75, 0.0, -0.2), -1);
    let mut sim = with_a_bonus(
        1,
        Some(deck::crated(vec![ring], Some(sims::below_decks(1)))),
    );
    let events = sims::step_frame(&mut sim, grabbing(0), 1);
    assert_eq!(sim.state.seats[0].bonuses, vec![0], "the bonus first");
    assert_eq!(sim.state.props[0].holder, -1, "the ring left lying");
    assert!(sims::of(&events, EventKind::PropGrabbed).is_empty());
    sims::step_frame(&mut sim, idle(0), 1);
    sims::step_frame(&mut sim, grabbing(0), 1);
    assert_eq!(sim.state.props[0].holder, 0, "then the ring");
}

/// Two seats pressing Grab at one bonus on one tick: the nearer takes it, the other nothing at
/// all; of two as near, the lower seat.
#[test]
fn the_nearer_brawler_wins_a_tied_bonus_then_the_lower_seat() {
    let mut sim = with_a_bonus(2, None);
    sims::place(&mut sim, 0, spot() - Vec3::new(1.0, 0.0, 0.0), 0.0);
    sims::place(&mut sim, 1, spot() + Vec3::new(0.9, 0.0, 0.0), 180.0);
    let events = sims::step(
        &mut sim,
        Some(&sims::frames(&[grabbing(0), grabbing(1)])),
        1,
    );
    assert!(sim.state.seats[0].bonuses.is_empty(), "the nearer one");
    assert_eq!(sim.state.seats[1].bonuses, vec![0], "the nearer one");
    assert_eq!(
        sims::of(&events, EventKind::BonusTaken).len(),
        1,
        "and only it"
    );

    let mut even = with_a_bonus(2, None);
    sims::place(&mut even, 0, spot() - Vec3::new(1.0, 0.0, 0.0), 0.0);
    sims::place(&mut even, 1, spot() + Vec3::new(1.0, 0.0, 0.0), 180.0);
    sims::step(
        &mut even,
        Some(&sims::frames(&[grabbing(1), grabbing(0)])),
        1,
    );
    assert_eq!(even.state.seats[0].bonuses, vec![0], "the lower seat");
    assert!(even.state.seats[1].bonuses.is_empty(), "the lower seat");
}

/// Taking a bonus is never a way out of a hit, a swim or a shove.
#[test]
fn no_bonus_while_staggered_frozen_in_the_air_swimming_climbing_or_shoving() {
    let whats = [
        "staggered",
        "frozen",
        "in the air",
        "swimming",
        "climbing",
        "winding up",
        "recovering",
    ];
    for what in whats {
        let mut sim = with_a_bonus(1, None);
        let player = &mut sim.state.seats[0];
        match what {
            "staggered" => player.stagger_ticks = 5,
            "frozen" => player.hitstop = 5,
            "in the air" => player.body = PlayerBody::Airborne,
            "swimming" => player.body = PlayerBody::Swimming,
            "climbing" => {
                player.body = PlayerBody::Swimming;
                player.climb_left = 5;
            }
            "winding up" => player.action = PlayerAction::Windup,
            "recovering" => player.action = PlayerAction::Recovery,
            _ => unreachable!(),
        }

        sims::step_frame(&mut sim, grabbing(0), 1);
        assert!(sim.state.seats[0].bonuses.is_empty(), "{what}");
        assert_eq!(sim.state.bonuses.len(), 1, "{what}: still aboard");
    }
}

/// A bonus taken adds to those the seat has, replacing none: one of another kind beside them,
/// and a second of a kind beside the first, kept in their kinds' order whatever order they
/// were taken in — in the snapshot too.
#[test]
fn a_bonus_taken_adds_to_those_the_seat_has() {
    let kinds = vec![matches::double_life(), Arc::new(matches::plain_kind())];
    let rules = matches::bonus_rules_of(600.0, 45.0, 0.0, 2, Some(kinds));
    let mut sim = sims::bonus_sim(Some(rules), 1, Some(sims::below_decks(2)), None);
    sims::bring_aboard(&mut sim, 0, 1);
    sims::bring_aboard(&mut sim, 1, 0);
    sims::place(&mut sim, 0, beside(), 0.0);
    sim.state.seats[0].bonuses = vec![0];
    sims::step_frame(&mut sim, grabbing(0), 1);
    assert_eq!(
        sim.state.seats[0].bonuses,
        vec![0, 1],
        "the other kind beside it"
    );
    sims::place(&mut sim, 0, sims::by_hold_spot(1), 0.0);
    sims::step_frame(&mut sim, idle(0), 1);
    sims::step_frame(&mut sim, grabbing(0), 1);
    assert_eq!(
        sim.state.seats[0].bonuses,
        vec![0, 0, 1],
        "and a second Double life"
    );
    assert_eq!(
        seat_bonuses(&mut sim, 0),
        vec![0, 0, 1],
        "as the snapshot has them"
    );
    assert!(sim.state.bonuses.is_empty());
}

/// A seat takes any number of a kind: a press takes one more of a kind it has, however many it
/// has — a third, and a tenth.
#[test]
fn a_seat_takes_any_number_of_a_kind() {
    for held in [2, 9] {
        let mut sim = with_a_bonus(1, None);
        let mut had = vec![0; held];
        sim.state.seats[0].bonuses = had.clone();
        let events = sims::step_frame(&mut sim, grabbing(0), 1);
        had.push(0);
        assert_eq!(
            sim.state.seats[0].bonuses, had,
            "{held} Double lives, and one more"
        );
        assert!(sim.state.bonuses.is_empty(), "taken: none left aboard");
        assert_eq!(sims::of(&events, EventKind::BonusTaken).len(), 1);
    }
}

/// Nothing of an out seat's plays on after it: its bonus goes with it. The C# adds a second
/// kind, never drawn, to the made match's rules; its rules here carry it from the start.
#[test]
fn an_out_seat_loses_its_bonus() {
    let mut rules = matches::bonus_rules_of(600.0, 45.0, 0.0, 2, None);
    rules.kinds.push(Arc::new(matches::plain_kind()));
    rules.odds.push(0.0);
    let mut sim = sims::bonus_sim(Some(rules), 2, None, None);
    sims::place(&mut sim, 1, Vec3::new(10.0, 0.0, 0.0), 0.0);
    sims::swim(&mut sim, 0, Vec3::new(0.0, 0.0, 6.0), 0.0);
    sim.state.seats[0].bonuses = vec![1];
    sim.state.seats[0].cold = 0.1;
    sims::step_ticks(&mut sim, Ticks::RATE);
    assert!(sim.state.seats[0].is_out(), "the cold takes it");
    assert!(
        sim.state.seats[0].bonuses.is_empty(),
        "and its bonus with it"
    );
    assert!(seat_bonuses(&mut sim, 0).is_empty());
}

/// A bonus comes aboard as its tick ends, every press of that tick done: a press on the tick it
/// comes takes none — no snapshot has shown it yet — and the next press takes it, as the
/// snapshot that tick leaves shows it (D13).
#[test]
fn a_bonus_comes_as_its_tick_ends() {
    let mut sim = sims::bonus_sim(
        Some(matches::bonus_rules_of(1.0, 45.0, 0.0, 2, None)),
        1,
        None,
        None,
    );
    sims::place(&mut sim, 0, beside(), 0.0);
    sims::step_frame(&mut sim, idle(0), Ticks::RATE);
    let events = sims::step_frame(&mut sim, grabbing(0), 1);
    assert_eq!(
        sims::of(&events, EventKind::BonusCame).len(),
        1,
        "it came on that tick"
    );
    assert!(
        sims::of(&events, EventKind::BonusTaken).is_empty(),
        "the press on it took none"
    );
    assert_eq!(aboard(&mut sim).len(), 1, "the snapshot it leaves shows it");
    sims::step_frame(&mut sim, idle(0), 1);
    sims::step_frame(&mut sim, grabbing(0), 1);
    assert_eq!(
        sim.state.seats[0].bonuses,
        vec![0],
        "and the next press takes it"
    );
}

/// The spot a bonus was taken from is open again: a later planned bonus may come there.
#[test]
fn a_taken_bonus_s_spot_opens_again() {
    let mut sim = sims::bonus_sim(
        Some(matches::bonus_rules_of(1.0, 2.0, 0.0, 2, None)),
        1,
        None,
        None,
    );
    sims::place(&mut sim, 0, beside(), 0.0);
    sims::step_ticks(&mut sim, Ticks::from_seconds(1.5));
    assert_eq!(sim.state.bonuses.len(), 1, "the first came");
    sims::step_frame(&mut sim, grabbing(0), 1);
    assert_eq!(sim.state.seats[0].bonuses, vec![0], "and was taken");
    let events = sims::step_frame(&mut sim, idle(0), Ticks::from_seconds(2.0));
    assert_eq!(
        sims::of(&events, EventKind::BonusCame).len(),
        1,
        "the next comes to its spot"
    );
    assert_eq!(sim.state.bonuses.len(), 1);
}

/// What events say of their one event of a kind: a field of it; -1 with none.
fn named(events: &[SimEvent], kind: EventKind, field: impl Fn(&SimEvent) -> i32) -> i32 {
    sims::of(events, kind).first().map_or(-1, field)
}

/// The HUD's prompt asks GrabReach.WouldPress of the snapshot it draws, the one question the
/// sim's press asks (D13): what it names — the bonus taken, the ring grabbed or the ring let go
/// of — is what the next press does, wherever the seat stands and whatever it holds.
#[test]
fn the_reach_query_names_what_the_next_press_does() {
    let rules = Arc::new(matches::rules());

    // where, facing, holding the ring, what a press does
    let places = [
        beside(),
        beside(),
        beside(),
        beside(),
        sims::hold_spot(1) + Vec3::new(0.9, 0.0, 0.3),
        Vec3::ZERO,
    ];
    let facings = [0.0, 180.0, 0.0, 180.0, 180.0, 0.0];
    let holding = [false, false, true, true, false, false];
    let cases = [
        "takes the bonus in front, the ring behind",
        "grabs the ring in front, the bonus behind",
        "takes the bonus with the ring in its hands",
        "lets go of the ring, the bonus behind",
        "the other hold's",
        "on deck: nothing",
    ];
    for index in 0..cases.len() {
        let ring = deck::lifebuoy(beside() - Vec3::new(0.75, 0.0, 0.0), -1);
        let layout = deck::crated(vec![ring], Some(sims::below_decks(2)));
        let mut sim = sims::bonus_sim(
            Some(matches::bonus_rules_of(600.0, 45.0, 0.0, 2, None)),
            1,
            Some(layout.clone()),
            None,
        );
        sims::bring_aboard(&mut sim, 0, 0);
        sims::bring_aboard(&mut sim, 1, 0);
        sims::place(&mut sim, 0, places[index], facings[index]);
        if holding[index] {
            sims::hand(&mut sim, 0, 0);
        }

        sims::step_frame(&mut sim, idle(0), 1);
        let on_board = aboard(&mut sim);
        let reach = GrabReach::new(
            Arc::new(layout),
            Arc::clone(&rules),
            sim.config.bonus_rules.clone(),
        );
        let said = reach.would_press(&sim.snapshot(), 0, &sim.surfaces.borrow());
        let events = sims::step_frame(&mut sim, grabbing(0), 1);
        let spot = if said.aboard != -1 {
            on_board[said.aboard as usize]["spot"].as_i32()
        } else {
            -1
        };
        assert_eq!(
            spot,
            named(&events, EventKind::BonusTaken, |event| event.spot),
            "{}",
            cases[index]
        );
        assert_eq!(
            said.let_go,
            named(&events, EventKind::PropLetGo, |event| event.prop),
            "{}",
            cases[index]
        );
        assert_eq!(
            said.prop,
            named(&events, EventKind::PropGrabbed, |event| event.prop),
            "{}",
            cases[index]
        );
    }
}
