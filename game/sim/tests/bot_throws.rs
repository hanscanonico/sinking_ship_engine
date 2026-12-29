//! What a bot reads in a fight, held to what the sim's shoves do.

use crate::common;

use std::sync::Arc;

use common::bots::BotMatch;
use common::{bots, deck, sims};
use sim::ai::bot_throws::{Struck, Throw};
use sim::ai::{BotFooting, BotThrows};
use sim::input_frame::InputFrame;
use sim::match_sim::MatchSim;
use sim::player_state::PlayerAction;
use sim::sim_event::{EventKind, SimEvent};
use sim::ticks::Ticks;
use sim::{ShipPose, SimMath, Vec2, Vec3};

const TO_STARBOARD: Vec2 = Vec2 { x: 0.0, y: 1.0 };

fn duel() -> (BotThrows, Arc<ShipPose>) {
    let layout = Arc::new(deck::layout("flat_deck"));
    let graph = bots::graph_of(&layout);
    let surfaces = graph.borrow().surfaces();
    let rules = Arc::new(deck::rules());
    let footing = BotFooting::new(surfaces.clone(), graph, Arc::clone(&rules), 0.8, 0.0);
    let duel = BotThrows::new(0, 0, rules, sim::Shared::new(footing), surfaces);
    (duel, level())
}

fn level() -> Arc<ShipPose> {
    MatchSim::create(&Arc::new(sims::config(2, Some(sims::calm()), 1, None))).pose()
}

fn standing(at: Vec3) -> Struck {
    Struck {
        at,
        surface: 0,
        guarded: false,
    }
}

/// Whether the sim puts seat 1 off the deck, shoved to starboard by a seat a gap behind it.
fn goes_over(at: Vec3, held: i32) -> bool {
    let gap = (deck::rules().body_radius * 2.0) + 0.2;
    let mut sim = MatchSim::create(&Arc::new(sims::config(2, Some(sims::calm()), 1, None)));
    sims::place(&mut sim, 0, at - Vec3::new(0.0, 0.0, gap), 90.0);
    sims::place(&mut sim, 1, at, 0.0);
    for tick in 0..Ticks::RATE * 2 {
        let buttons = if tick < held { InputFrame::SHOVE } else { 0 };
        let mut frame = sims::frame(0, Vec2::ZERO, buttons, 90.0);
        frame.tick = sim.state.tick;
        let events = sim.step(&[Some(frame), None]);
        if events.iter().any(|event| {
            matches!(event.kind, EventKind::Vaulted | EventKind::Fell) && event.seat == 1
        }) {
            return true;
        }
    }

    false
}

#[test]
fn it_reads_a_shove_over_the_side_as_the_sim_throws_it() {
    let (duel, pose) = duel();
    let rules = deck::rules();
    let gap = sims::rail_gap(4.0).x;
    let full = Ticks::from_seconds(rules.charge_full);
    let mut over = [0, 0];
    for x in [-6.0, gap] {
        for step in 0..16 {
            let at = Vec3::new(x, 0.0, 3.4 - (step as f64 * 0.25));
            for (index, (speed, held)) in [(rules.knockback, 1), (rules.charged_knockback, full)]
                .into_iter()
                .enumerate()
            {
                let thrown = goes_over(at, held);
                over[index] += i32::from(thrown);
                assert_eq!(
                    duel.sends(&standing(at), TO_STARBOARD, speed, &pose),
                    thrown,
                    "at {at:?}, {speed} m/s"
                );
            }
        }
    }

    assert!(
        over[0] > 0 && over[1] > over[0],
        "a charge from further off"
    );
}

#[test]
fn it_sends_aside_what_a_straight_shove_would_not_put_over() {
    let (duel, pose) = duel();
    let gap = sims::rail_gap(4.0).x;
    let at = Vec3::new(gap - 1.2, 0.0, 2.9);
    let from = at - Vec3::new(0.7, 0.0, 0.7);
    let straight = Vec2::new(0.7, 0.7).normalized();
    match duel.throw(from, &standing(at), 1.0, false, &pose) {
        Some(Throw::Quick(way)) => {
            let off = SimMath::abs(way.angle_to(straight));
            let rules = deck::rules();
            let sent = duel.sends(&standing(at), way, rules.knockback, &pose);
            assert!(sent, "the way it looks puts it over");
            assert!(off <= SimMath::deg_to_rad(rules.shove_cone_deg), "it lands");
        }
        other => panic!("{other:?}"),
    }

    let amidships = Vec3::new(-6.0, 0.0, 0.0);
    let from = amidships - Vec3::new(1.0, 0.0, 0.0);
    let none = duel.throw(from, &standing(amidships), 1.0, true, &pose);
    assert_eq!(none, None, "nothing amidships to throw it over");
}

#[test]
fn it_steps_off_the_line_of_a_seat_that_could_put_it_over() {
    let (duel, pose) = duel();
    let mut sim = MatchSim::create(&Arc::new(sims::config(2, Some(sims::calm()), 1, None)));
    for (z, exposed) in [(3.0, true), (0.0, false)] {
        let mine = Vec3::new(-6.0, 0.0, z);
        sims::place(&mut sim, 0, mine, -90.0);
        sims::place(&mut sim, 1, mine - Vec3::new(0.0, 0.0, 1.3), 90.0);
        let seen = sim.snapshot();
        let me = bots::seat_of(&seen, 0);
        let step = duel.off_the_line(&seen, &me, mine, 1.6, &pose);
        assert_eq!(step.is_some(), exposed, "{z} m off the middle");
        let inboard = duel.inboard(&me, mine, 8.0, &pose);
        assert_eq!(inboard.y < -0.1, exposed, "in from the side: {inboard:?}");
    }
}

/// Seat 1 stands `off` metres past the bot's edge, by the side a charge would send it over.
fn beside_the_rail(sim: &mut MatchSim, off: f64) {
    let gap = (deck::rules().body_radius * 2.0) + off;
    let at = Vec3::new(-6.0, 0.0, 2.7);
    sims::place(sim, 0, at - Vec3::new(0.0, 0.0, gap), 90.0);
    sims::place(sim, 1, at, -90.0);
}

#[test]
fn it_charges_before_a_seat_is_in_reach_and_lets_go_once_it_is() {
    let mut hard = bots::goes_at_anyone(bots::tier("hard"));
    hard.spar_until = 0.0;
    let most = Ticks::from_seconds(hard.ambush_s);
    let mut sim = MatchSim::create(&Arc::new(sims::config(2, Some(sims::calm()), 1, None)));
    beside_the_rail(&mut sim, 2.2);
    let mut duel = BotMatch::new(sim, Arc::new(hard));
    let full = Ticks::from_seconds(deck::rules().charge_full);
    for _ in 0..full + 20 {
        beside_the_rail(&mut duel.sim, 2.2);
        duel.step();
    }
    assert_eq!(duel.seat().action, PlayerAction::Charge, "it holds one");

    beside_the_rail(&mut duel.sim, 0.5);
    let mut landed = None;
    for tick in 0..most {
        let events = duel.step_events();
        let lands = |event: &SimEvent| event.kind == EventKind::ShoveLanded && event.seat == 0;
        if landed.is_none() && events.iter().any(lands) {
            landed = Some((tick, duel.seat().is_charged()));
        }
        if events.iter().any(|event| {
            event.seat == 1 && matches!(event.kind, EventKind::Vaulted | EventKind::Fell)
        }) {
            let (tick, charged) = landed.expect("sent by a shove");
            assert!(charged && tick <= 10, "a whole charge, at once: {tick}");
            return;
        }
    }

    panic!("nobody went over: landed {landed:?}");
}

#[test]
fn a_charge_nobody_comes_to_is_let_go() {
    let mut hard = bots::goes_at_anyone(bots::tier("hard"));
    hard.spar_until = 0.0;
    let most = Ticks::from_seconds(hard.ambush_s);
    let mut sim = MatchSim::create(&Arc::new(sims::config(2, Some(sims::calm()), 1, None)));
    beside_the_rail(&mut sim, 2.2);
    let mut duel = BotMatch::new(sim, Arc::new(hard));
    let (mut run, mut longest) = (0, 0);
    for _ in 0..most * 2 {
        beside_the_rail(&mut duel.sim, 2.2);
        duel.step();
        let holds = duel.seat().action == PlayerAction::Charge;
        run = if holds { run + 1 } else { 0 };
        longest = longest.max(run);
    }

    assert!(
        longest > most / 2 && longest <= most,
        "{longest} ticks of {most}"
    );
}

/// It hears a seat through a wall, and would tell it so by charging at the wall.
#[test]
fn it_charges_at_nobody_behind_a_wall() {
    for (walled, charges) in [(false, true), (true, false)] {
        let mut layout = deck::layout("flat_deck");
        if walled {
            layout.blockers.push(sim::ShipBlocker {
                area: sim::Rect2::from_xywh(-9.0, 1.2, 6.0, 0.2),
                top: 2.4,
                ..sim::ShipBlocker::default()
            });
        }

        let mut hard = bots::goes_at_anyone(bots::tier("hard"));
        hard.spar_until = 0.0;
        let calm = Some(sims::calm());
        let mut sim = MatchSim::create(&Arc::new(sims::config(2, calm, 1, Some(layout))));
        beside_the_rail(&mut sim, 2.2);
        let mut duel = BotMatch::new(sim, Arc::new(hard));
        let mut charged = false;
        for _ in 0..Ticks::RATE * 2 {
            beside_the_rail(&mut duel.sim, 2.2);
            duel.step();
            charged |= duel.seat().action == PlayerAction::Charge;
        }

        assert_eq!(charged, charges, "a wall between: {walled}");
    }
}

#[test]
fn it_keeps_off_an_edge_a_charge_would_reach() {
    let (duel, pose) = duel();
    let rules = deck::rules();
    let mine = Vec3::new(-6.0, 0.0, 1.0);
    let mut sim = MatchSim::create(&Arc::new(sims::config(2, Some(sims::calm()), 1, None)));
    sims::place(&mut sim, 0, mine, -90.0);
    let me = bots::seat_of(&sim.snapshot(), 0);
    let quick = duel.inboard(&me, mine, rules.knockback, &pose);
    let charged = duel.inboard(&me, mine, rules.charged_knockback, &pose);
    assert_eq!(quick, Vec2::ZERO, "no quick shove reaches the side");
    assert!(charged.y < -0.1, "a charge does: {charged:?}");
}

/// Nose to nose with a seat that throws nothing, by a railing no spar shoves at.
#[test]
fn it_does_not_stare_a_seat_down_till_its_stamina_is_gone() {
    let mut longest = Vec::new();
    for lets_go in [true, false] {
        let mut hard = bots::goes_at_anyone(bots::tier("hard"));
        hard.brace_read = 1.0;
        if !lets_go {
            hard.brace_most_s = 0.0;
        }

        let most = Ticks::from_seconds(hard.brace_most_s);
        let mut sim = MatchSim::create(&Arc::new(sims::config(2, Some(sims::calm()), 1, None)));
        sims::place(&mut sim, 0, Vec3::new(-6.0, 0.0, 1.7), 90.0);
        sims::place(&mut sim, 1, Vec3::new(-6.0, 0.0, 3.0), -90.0);
        let mut duel = BotMatch::new(sim, Arc::new(hard));
        let (mut run, mut most_run) = (0, 0);
        for _ in 0..Ticks::RATE * 5 {
            duel.step();
            run = if duel.seat().bracing { run + 1 } else { 0 };
            most_run = most_run.max(run);
        }

        longest.push(most_run);
        if lets_go {
            assert!(most_run <= most + 2, "{most_run} ticks braced on end");
        }
    }

    assert!(longest[1] > longest[0] * 2, "without: {longest:?}");
}
