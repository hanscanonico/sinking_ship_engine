//! Bots and lifebuoys, through their delayed view.

use crate::common;

use std::sync::Arc;

use common::bots::{self, BotMatch};
use common::{deck, sims, sinking};
use sim::ai::{BotInputSource, BotProfile};
use sim::exact_math::ExactMath;
use sim::sim_event::{EventKind, SimEvent};
use sim::sim_math::SimMath;
use sim::sink_scenario::SinkScenario;
use sim::{InputFrame, MatchSim, ShipProp, Ticks, Vec2, Vec3};

const SEED: i64 = 1701;

/// The flat deck's port railing span aft of its gap.
const SPAN: i32 = 0;

fn station() -> Vec3 {
    Vec3::new(-6.0, 0.0, -4.0)
}

fn tier(name: &str) -> Arc<BotProfile> {
    let mut profile = bots::tier(name);
    profile.mistake_rate = 0.0;
    Arc::new(profile)
}

/// By the head, the sea over her middle, her aft end with the rings still dry.
fn going_under() -> SinkScenario {
    under_by(5.0)
}

fn under_by(trim: f64) -> SinkScenario {
    sinking::scenario_of(
        &[[
            0.0,
            3.0 + (2.0 * ExactMath::sin(SimMath::deg_to_rad(trim))),
            trim,
            0.0,
        ]],
        0.0,
    )
}

fn sim_of(seats: i32, props: Vec<ShipProp>, sinking: SinkScenario) -> MatchSim {
    MatchSim::create(&Arc::new(sims::config(
        seats,
        Some(sinking),
        SEED,
        Some(deck::crated(props, None)),
    )))
}

fn move_of(frame: Option<InputFrame>) -> Vec2 {
    let move_ = frame.expect("a frame").move_;
    Vec2::new(move_.x as f64, move_.y as f64)
}

fn shown(sim: &mut MatchSim, profile: Arc<BotProfile>) -> BotInputSource {
    let mut source = BotInputSource::new(0, profile, Arc::clone(&sim.config), None);
    let snapshot = sim.snapshot();
    source.observe(&snapshot, &sim.pose());
    source
}

fn knocked_loose(events: &[SimEvent], by: Option<i32>) -> Vec<SimEvent> {
    events
        .iter()
        .filter(|event| {
            event.kind == EventKind::KnockedLoose && by.is_none_or(|by| event.credit == by)
        })
        .cloned()
        .collect()
}

#[test]
fn a_bot_takes_a_ring_off_its_span_as_her_decks_go_under() {
    let cases = [
        (going_under(), true, "her decks going under"),
        (sinking::calm(), false, "dry"),
    ];
    for (sinking, takes, told) in cases {
        let mut sim = sim_of(2, vec![deck::lifebuoy(station(), SPAN)], sinking);
        sims::place(&mut sim, 0, Vec3::new(-11.0, 0.0, 1.0), 0.0);
        sims::place(&mut sim, 1, Vec3::new(-13.0, 0.0, 3.0), 0.0);
        let mut duel = BotMatch::new(sim, tier("normal"));
        let took = duel.until(8.0, |sim| sim.state.props[0].holder == 0);
        assert_eq!(took, takes, "{told}");
    }
}

#[test]
fn a_hard_bot_charges_a_ring_from_its_holder_and_takes_it() {
    for name in ["hard", "easy"] {
        let mut sim = sim_of(
            2,
            vec![deck::lifebuoy(Vec3::new(-9.0, 0.0, 0.0), -1)],
            going_under(),
        );
        sims::place(&mut sim, 0, Vec3::new(-12.0, 0.0, 0.0), 0.0);
        sims::place(&mut sim, 1, Vec3::new(-9.0, 0.0, 0.0), 180.0);
        sims::hand(&mut sim, 1, 0);
        let mut duel = BotMatch::new(sim, tier(name));
        let mut loosened = Vec::new();
        let took = duel.until(8.0, |sim| {
            loosened.extend(knocked_loose(&sim.state.events, Some(0)));
            sim.state.props[0].holder == 0
        });
        if name == "hard" {
            assert!(
                !loosened.is_empty(),
                "hard: its charge knocks the ring loose"
            );
            assert!(took, "and it takes the ring");
        } else {
            assert!(loosened.is_empty(), "easy: it never charges for a ring");
            assert_eq!(duel.sim.state.props[0].holder, 1);
        }
    }
}

#[test]
fn a_swimmer_with_a_ring_swims_for_a_way_out_only_it_can_reach() {
    let rules = deck::rules();
    let layout = deck::crated(
        vec![deck::lifebuoy(Vec3::ZERO, -1)],
        Some(sims::low_deck(rules.climb_reach * 0.5)),
    );
    let off = 4.0 + (rules.cold_meter * rules.swim_speed * 1.6);
    for holding in [false, true] {
        let mut sim = MatchSim::create(&Arc::new(sims::config(
            2,
            Some(sinking::calm()),
            SEED,
            Some(layout.clone()),
        )));
        sims::place(&mut sim, 1, Vec3::new(10.0, 0.0, 0.0), 0.0);
        sims::swim(&mut sim, 0, Vec3::new(0.0, 0.0, off), 0.0);
        if holding {
            sims::hand(&mut sim, 0, 0);
        }

        let mut source = shown(&mut sim, tier("normal"));
        let move_ = move_of(source.next_frame(sim.state.tick));
        if holding {
            assert!(move_.y < 0.0, "with a ring: for the deck, {off} m off");
        } else {
            assert_eq!(move_, Vec2::ZERO, "without: nowhere it could reach");
        }
    }
}

#[test]
fn a_bot_sees_a_ring_only_as_old_as_its_view() {
    let profile = tier("normal");
    let mut sim = sim_of(2, vec![deck::lifebuoy(station(), SPAN)], going_under());
    sims::place(&mut sim, 0, Vec3::new(-11.0, 0.0, 1.0), 0.0);
    sims::place(&mut sim, 1, Vec3::new(-6.0, 0.0, -3.4), -90.0);
    let mut source = shown(&mut sim, Arc::clone(&profile));
    sims::step_frame(
        &mut sim,
        sims::frame(1, Vec2::ZERO, InputFrame::GRAB, f64::NAN),
        1,
    );
    assert_eq!(sim.state.props[0].holder, 1, "taken");
    for _ in 0..profile.reaction_ticks - 1 {
        let snapshot = sim.snapshot();
        source.observe(&snapshot, &sim.pose());
        sims::step_ticks(&mut sim, 1);
    }

    let snapshot = sim.snapshot();
    source.observe(&snapshot, &sim.pose());
    let move_ = move_of(source.next_frame(sim.state.tick)).normalized();
    let toward = Vec2::new(station().x + 11.0, station().z - 1.0).normalized();
    assert!(
        move_.dot(toward) > 0.7,
        "it still walks for the ring it saw"
    );
}

/// A ring cannot run into a bot in this slice (#273).
#[test]
fn a_bot_does_not_dodge_a_sliding_ring() {
    let mut walks = Vec::new();
    for ring_vel in [Vec3::ZERO, Vec3::new(-4.0, 0.0, 0.0)] {
        let mut sim = sim_of(
            2,
            vec![deck::lifebuoy(Vec3::new(3.0, 0.0, 0.0), -1)],
            sinking::calm(),
        );
        sims::place(&mut sim, 0, Vec3::new(0.0, 0.0, -0.3), 180.0);
        sims::place(&mut sim, 1, Vec3::new(-10.0, 0.0, 0.0), 0.0);
        sim.state.props[0].vel = ring_vel;
        let mut source = shown(&mut sim, tier("normal"));
        walks.push(move_of(source.next_frame(sim.state.tick)));
    }

    assert_eq!(walks[1], walks[0], "a ring sliding at it changes nothing");
}

/// Only once it would go for a ring itself.
#[test]
fn a_hard_bot_does_not_charge_for_a_ring_on_a_dry_ship() {
    let mut sim = sim_of(
        2,
        vec![deck::lifebuoy(Vec3::new(-9.0, 0.0, 0.0), -1)],
        sinking::calm(),
    );
    sims::place(&mut sim, 0, Vec3::new(-12.0, 0.0, 0.0), 0.0);
    sims::place(&mut sim, 1, Vec3::new(-9.0, 0.0, 0.0), 180.0);
    sims::hand(&mut sim, 1, 0);
    let mut duel = BotMatch::new(sim, tier("hard"));
    let mut loosened = Vec::new();
    for _ in 0..Ticks::from_seconds(6.0) {
        duel.step();
        loosened.extend(knocked_loose(&duel.sim.state.events, None));
    }

    assert!(
        loosened.is_empty(),
        "no charge for a ring it does not want yet"
    );
}

/// As one across a railing would, it gets no nearer: the bot leaves it be, then tries again.
#[test]
fn a_bot_held_off_a_ring_lets_it_be_a_while() {
    let profile = tier("normal");
    let mut sim = sim_of(
        2,
        vec![deck::lifebuoy(Vec3::new(-9.0, 0.0, 0.0), -1)],
        going_under(),
    );
    let start = Vec3::new(-12.0, 0.0, 0.0);
    sims::place(&mut sim, 0, start, 0.0);
    sims::place(&mut sim, 1, Vec3::new(-13.0, 0.0, 3.0), 0.0);
    let mut duel = BotMatch::new(sim, Arc::clone(&profile));
    let held = |duel: &mut BotMatch, seconds: f64| {
        for _ in 0..Ticks::from_seconds(seconds) {
            sims::place(&mut duel.sim, 0, start, 0.0);
            duel.step();
        }

        duel.bot.brain.props().buoy
    };
    assert_eq!(held(&mut duel, 1.0), 0, "it goes for it");
    let let_be = held(&mut duel, profile.bonus_give_up_s + 1.0);
    assert_eq!(let_be, -1, "no nearer, it lets it be");
    let again = held(&mut duel, profile.bonus_forsake_s);
    assert_eq!(again, 0, "then goes for it again");
}

/// A shove pressed with Grab would start its windup and leave the press to nothing.
#[test]
fn a_bot_reaching_a_ring_presses_grab_and_not_shove() {
    let mut sim = sim_of(
        2,
        vec![deck::lifebuoy(Vec3::new(1.0, 0.0, 0.0), -1)],
        going_under(),
    );
    sims::place(&mut sim, 0, Vec3::new(-8.0, 0.0, 0.0), 0.0);
    sims::place(&mut sim, 1, Vec3::new(-6.7, 0.0, 0.5), 0.0);
    sim.state.props[0].pos = Vec3::new(-7.0, 0.0, 0.0);
    let mut source = shown(&mut sim, tier("normal"));
    let frame = source.next_frame(sim.state.tick).expect("a frame");
    assert!(frame.is_held(InputFrame::GRAB), "it presses Grab");
    assert!(!frame.is_held(InputFrame::SHOVE), "and not Shove with it");
}

/// It would slide on past it into the sea (ADR 0598).
#[test]
fn a_bot_leaves_a_ring_in_the_water_down_a_deck_that_slides_it() {
    for (trim, buoy) in [(5.0, 0), (deck::rules().grip_angle_deg + 2.0, -1)] {
        let ring = deck::lifebuoy(Vec3::new(5.0, 0.0, 0.0), -1);
        let mut sim = sim_of(2, vec![ring], under_by(trim));
        sims::place(&mut sim, 0, Vec3::new(1.0, 0.0, 0.0), 0.0);
        sims::place(&mut sim, 1, Vec3::new(-13.0, 0.0, 3.0), 0.0);
        let mut source = shown(&mut sim, tier("normal"));
        source.next_frame(sim.state.tick);
        assert_eq!(source.brain.props().buoy, buoy, "at {trim} degrees");
    }
}

#[test]
fn a_bot_does_not_go_down_a_deck_for_a_ring() {
    let layout = deck::layout("steamer");
    let by_the_head = sinking::scenario_of(&[[0.0, 2.5, 4.0, 0.0], [10.0, 2.5, 8.0, 0.0]], 0.0);
    let mut sim = MatchSim::create(&Arc::new(sims::config(
        2,
        Some(by_the_head),
        SEED,
        Some(layout),
    )));
    let mut source = BotInputSource::new(0, tier("normal"), Arc::clone(&sim.config), None);
    sims::place(&mut sim, 0, Vec3::new(-2.0, 2.5, 2.0), 0.0);
    sims::place(&mut sim, 1, Vec3::new(-2.5, 4.7, 0.0), 0.0);
    let snapshot = sim.snapshot();
    source.observe(&snapshot, &sim.pose());
    source.next_frame(sim.state.tick);
    assert_eq!(
        source.brain.props().buoy,
        -1,
        "the main deck's rings are below the boat deck"
    );
}
