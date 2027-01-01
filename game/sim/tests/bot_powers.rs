//! Bots using the passive powers of ADR 0109 (ADR 0111).

use crate::common;

use std::sync::Arc;

use common::bots::{self, BotMatch};
use common::{deck, matches, sims};
use sim::ai::BotProfile;
use sim::bonus_kind::BonusKind;
use sim::match_sim::MatchSim;
use sim::player_state::{PlayerAction, PlayerBody};
use sim::sim_event::EventKind;
use sim::ticks::Ticks;
use sim::vec3::Vec3;
use sim::ShipLayout;

fn fighter() -> Arc<BotProfile> {
    let mut profile = bots::goes_at_anyone(bots::tier("normal"));
    profile.mistake_rate = 0.0;
    profile.spar_margin_m = 0.0;
    Arc::new(profile)
}

/// The bot is seat 0.
fn holding(kind: Arc<BonusKind>, copies: usize, layout: ShipLayout) -> MatchSim {
    let rules = matches::bonus_rules_of(600.0, 45.0, 0.0, Some(vec![kind]));
    let mut sim = sims::bonus_sim(Some(rules), 2, Some(layout), None);
    sim.state.seats[0].bonuses = vec![0; copies];
    sim
}

/// Brace held from the press till it lands makes the shove a kick.
#[test]
fn a_bot_holding_brace_kick_kicks() {
    for copies in [1, 0] {
        let mut sim = holding(
            matches::bonus_kind_named("brace_kick"),
            copies,
            deck::layout("flat_deck"),
        );
        sims::place(&mut sim, 0, Vec3::ZERO, 0.0);
        sims::place(&mut sim, 1, Vec3::new(1.2, 0.0, 0.0), 180.0);
        let mut duel = BotMatch::new(sim, fighter());
        let mut kicks = 0;
        let mut landed = 0;
        for _ in 0..Ticks::RATE * 4 {
            let events = duel.step_events();
            kicks += sims::of(&events, EventKind::Kicked).len();
            landed += sims::of(&events, EventKind::ShoveLanded).len();
            if landed > 0 {
                break;
            }
        }

        assert!(landed > 0, "{copies}: it shoves");
        assert_eq!(kicks > 0, copies > 0, "{copies}: a kick with one");
    }
}

#[test]
fn a_swimming_bot_holding_undertow_pulls_a_seat_in() {
    let rules = matches::rules();
    for copies in [1, 0] {
        let mut sim = holding(
            matches::bonus_kind_named("undertow"),
            copies,
            sims::low_deck(0.8),
        );
        let gap = sims::rail_gap(4.0);
        sims::swim(
            &mut sim,
            0,
            Vec3::new(gap.x, 0.0, 4.0 + rules.body_radius + 0.3),
            90.0,
        );
        sims::place(
            &mut sim,
            1,
            Vec3::new(gap.x, 0.0, 4.0 - rules.body_radius - 0.05),
            -90.0,
        );
        let mut duel = BotMatch::new(sim, fighter());
        let mut pulled = 0;
        let mut shoves = 0;
        for _ in 0..Ticks::RATE * 2 {
            let events = duel.step_events();
            pulled += sims::of(&events, EventKind::PulledIn).len();
            if duel.sim.state.seats[0].action != PlayerAction::Idle {
                shoves += 1;
            }
            if pulled > 0 {
                duel.run(Ticks::RATE / 2);
                break;
            }
        }

        if copies > 0 {
            assert_eq!(pulled, 1, "pulled in");
            assert_ne!(duel.sim.state.seats[1].body, PlayerBody::Grounded);
        } else {
            assert_eq!(shoves, 0, "nothing thrown from the water");
        }
    }
}

/// It faced that seat, still, till the cold put it out.
#[test]
fn a_swimming_bot_holding_undertow_swims_on_by_a_seat_behind_a_wall() {
    let rules = matches::rules();
    // Aft of the gap in her rail it climbs out by.
    let aft = sims::rail_gap(4.0).x - 5.0;
    let mut layout = sims::low_deck(rules.climb_reach * 0.5);
    layout.blockers.push(sim::ship_blocker::ShipBlocker {
        area: sim::rect2::Rect2::from_xywh(aft - 3.0, 3.8, 6.0, 0.2),
        bottom: 0.0,
        top: 2.5,
        ..sim::ship_blocker::ShipBlocker::default()
    });
    let mut sim = holding(matches::bonus_kind_named("undertow"), 1, layout);
    let from = Vec3::new(aft, 0.0, 4.0 + rules.body_radius + 0.1);
    sims::swim(&mut sim, 0, from, 90.0);
    let inside = Vec3::new(aft, 0.0, 3.8 - rules.body_radius - 0.05);
    sims::place(&mut sim, 1, inside, -90.0);
    let mut duel = BotMatch::new(sim, fighter());
    duel.run(Ticks::RATE * 3);
    let went = duel.sim.state.seats[0].pos - from;
    let went = went.with_y(0.0).length();
    assert!(went > 1.0, "it swims on: {went} m in 3 s");
}

/// Two Sprints put its hunt past the tackle's pace.
#[test]
fn a_sprinting_tackler_runs_through_its_mark() {
    let kinds = vec![
        matches::bonus_kind_named("sprint"),
        matches::bonus_kind_named("slide_tackle"),
    ];
    let rules = matches::bonus_rules_of(600.0, 45.0, 0.0, Some(kinds));
    let mut sim = sims::bonus_sim(Some(rules), 2, Some(deck::layout("flat_deck")), None);
    sim.state.seats[0].bonuses = vec![0, 0, 1];
    sims::place(&mut sim, 0, Vec3::new(-8.0, 0.0, 0.0), 0.0);
    sims::place(&mut sim, 1, Vec3::new(0.0, 0.0, 0.0), 180.0);
    let mut duel = BotMatch::new(sim, fighter());
    let mut tackled = 0;
    let mut shoves = 0;
    for _ in 0..Ticks::RATE * 4 {
        let events = duel.step_events();
        tackled += sims::of(&events, EventKind::Tackled).len();
        if duel.sim.state.seats[0].action != PlayerAction::Idle {
            shoves += 1;
        }
        if tackled > 0 {
            break;
        }
    }

    assert_eq!(tackled, 1, "tackled");
    assert_eq!(shoves, 0, "no shove");
}
