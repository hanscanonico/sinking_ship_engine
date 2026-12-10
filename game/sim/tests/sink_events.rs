//! SinkEventsTests' match-played half (Godot tests/unit/core/test_sink_events.gd): an authored
//! sinking's lurches, collapses, failing railings and plunge as a match's bodies meet them, none
//! of them snapshot state. The schedule's half is sink_schedule.rs'.

use crate::common;

use common::{deck, matches, sims, sinking, snapshots};
use sim::input_frame::InputFrame;
use sim::match_sim::MatchSim;
use sim::player_state::{Cause, PlayerBody};
use sim::ship_layout::ShipLayout;
use sim::ship_pose::ShipPose;
use sim::sim_event::{EventKind, SimEvent};
use sim::sim_math::SimMath;
use sim::sink_event::{EventKind as SinkKind, SinkEvent};
use sim::surfaces::RailBody;
use sim::surfaces::Surfaces;
use sim::ticks::Ticks;
use sim::vec2::Vec2;
use sim::vec3::Vec3;
use std::sync::Arc;

/// The kinds of some events, in order.
fn kinds(events: &[SimEvent]) -> Vec<EventKind> {
    events.iter().map(|event| event.kind).collect()
}

/// C#'s TestData.Lurch with its defaults: three seconds' swing, a second's warning.
fn lurch(at: f64, heel_deg: f64) -> SinkEvent {
    sinking::lurch(at, heel_deg, 3.0, 1.0)
}

fn frame(seat: i32, move_: Vec2, buttons: i32) -> InputFrame {
    sims::frame(seat, move_, buttons, f64::NAN)
}

/// Steps a sim with no frames so many ticks.
fn idle(sim: &mut MatchSim, ticks: i32) -> Vec<SimEvent> {
    sims::step(sim, None, ticks)
}

fn under(sim: &MatchSim, at: Vec3) -> i32 {
    sim.surfaces
        .borrow()
        .under(at.held(), matches::rules().step_height, Surfaces::NONE)
}

fn wheelhouse(layout: &ShipLayout) -> i32 {
    layout
        .rooms
        .iter()
        .position(|room| room.name == "wheelhouse")
        .map_or(-1, |index| index as i32)
}

/// The last Landed among some steps' events.
fn landed_within(sim: &mut MatchSim, ticks: i32) -> Option<SimEvent> {
    let mut landed = None;
    for _ in 0..ticks {
        for event in idle(sim, 1) {
            if event.kind == EventKind::Landed {
                landed = Some(event);
            }
        }
    }

    landed
}

/// Steps a sim with an empty frame until a seat is grounded again; returns the highest its feet
/// went.
fn land(sim: &mut MatchSim, seat: usize) -> f64 {
    let mut apex = sim.state.seats[seat].pos.y;
    let mut ticks = 0;
    while sim.state.seats[seat].body == PlayerBody::Airborne && ticks < 2 * Ticks::RATE {
        idle(sim, 1);
        apex = SimMath::max(apex, sim.state.seats[seat].pos.y);
        ticks += 1;
    }

    apex
}

#[test]
fn lurch_slides_bodies_downhill() {
    // The pose swings, nothing pushes: an idle body slides toward the side the lurch puts
    // down, whichever that is, and a braced one holds.
    for heel in [20.0, -20.0] {
        let lifted = sims::tilted(2.0, 0.0);
        let mut sim = sims::sim(
            2,
            Some(sinking::with_events(lifted, vec![lurch(2.0, heel)])),
            None,
        );
        sims::place(&mut sim, 0, Vec3::new(-8.0, 0.0, 0.0), 0.0);
        sims::place(&mut sim, 1, Vec3::new(8.0, 0.0, 0.0), 0.0);
        let brace = frame(1, Vec2::ZERO, InputFrame::BRACE);
        sims::step_frame(&mut sim, brace, Ticks::from_seconds(2.0));
        assert_eq!(
            sim.state.seats[0].pos.z, 0.0,
            "nothing moves during the telegraph"
        );
        sims::step_frame(&mut sim, brace, Ticks::from_seconds(3.0));
        let low = ShipPose::low_side(heel).y;
        assert!(
            sim.state.seats[0].pos.z * low > 0.3,
            "heel {heel}: slid to the low side"
        );
        sims::within(
            sim.state.seats[1].pos.z,
            0.0,
            0.0001,
            &format!("heel {heel}: the brace held"),
        );
    }
}

#[test]
fn collapse_drops_the_bodies_on_it() {
    let layout = deck::layout("steamer");
    let rules = matches::rules();
    let scenario =
        sinking::with_events(sinking::calm(), vec![sinking::collapse(2.0, "bridge", 1.0)]);
    let mut sim = sims::sim(3, Some(scenario), Some(layout.clone()));
    let bridge = deck::platform_named(&layout, "bridge");
    let boat_deck = deck::platform_named(&layout, "boat deck");
    sims::place(&mut sim, 0, Vec3::new(-2.5, 4.7, 0.0), 0.0);
    sims::place(&mut sim, 1, Vec3::new(-2.5, 2.5, 0.6), 0.0);
    sims::place(&mut sim, 2, Vec3::new(-17.0, 1.2, 0.0), 0.0);
    assert_eq!(sim.state.seats[0].surface, bridge);
    let before = idle(&mut sim, Ticks::from_seconds(2.0));
    assert!(
        !kinds(&before).contains(&EventKind::Fell),
        "the bridge stands through its warning"
    );
    assert!(kinds(&before).contains(&EventKind::PlatformCollapsing));
    let events = idle(&mut sim, 1);
    assert_eq!(
        kinds(&events)[0..2],
        [EventKind::PlatformCollapsed, EventKind::Fell]
    );
    assert_eq!(events[1].seat, 0, "the body on the bridge falls");
    assert_eq!(sim.state.seats[0].body, PlayerBody::Airborne);
    assert_eq!(under(&sim, Vec3::new(-2.5, 4.7, 0.0)), Surfaces::NONE);

    // The wheelhouse walls stood flush under the roof; their tops went with it.
    assert_eq!(under(&sim, Vec3::new(-3.9, 4.7, 0.0)), Surfaces::NONE);
    let landed = landed_within(&mut sim, Ticks::RATE).expect("it lands");
    assert_eq!(landed.surface, boat_deck, "on the wheelhouse floor beneath");
    assert_eq!(
        landed.stagger_ticks,
        Ticks::from_seconds(2.2 * rules.fall_stagger_per_m)
    );
    assert_eq!(
        layout.room_at(sim.state.seats[0].pos, rules.step_height),
        wheelhouse(&layout)
    );
    assert!(!sim.state.seats[0].is_out());
    assert_eq!(
        sim.state.seats[1].pos.y, 2.5,
        "the one inside stays on its floor"
    );
    assert!(!sim.state.seats[1].is_out());
}

#[test]
fn a_collapsed_roof_no_longer_caps_a_jump() {
    let layout = deck::layout("steamer");
    let rules = matches::rules();
    let scenario =
        sinking::with_events(sinking::calm(), vec![sinking::collapse(1.0, "bridge", 0.5)]);
    let mut sim = sims::sim(1, Some(scenario), Some(layout));
    sims::place(&mut sim, 0, Vec3::new(-2.5, 2.5, 0.0), 0.0);
    idle(&mut sim, 2 * Ticks::RATE);
    sims::step_frame(&mut sim, frame(0, Vec2::ZERO, InputFrame::JUMP), 1);
    let apex = land(&mut sim, 0);
    sims::within(
        apex,
        2.5 + rules.jump_height,
        0.02,
        "a full jump: no roof overhead",
    );
    assert_eq!(
        sim.state.seats[0].pos.y, 2.5,
        "back on the wheelhouse floor"
    );
}

#[test]
fn a_jumper_in_the_air_as_the_bridge_goes_lands_in_the_wheelhouse() {
    let layout = deck::layout("steamer");
    let scenario =
        sinking::with_events(sinking::calm(), vec![sinking::collapse(2.0, "bridge", 1.0)]);
    let mut sim = sims::sim(1, Some(scenario), Some(layout.clone()));
    sims::place(&mut sim, 0, Vec3::new(-2.5, 4.7, 0.0), 0.0);
    idle(&mut sim, Ticks::from_seconds(2.0) - 3);
    sims::step_frame(&mut sim, frame(0, Vec2::ZERO, InputFrame::JUMP), 1);
    sims::step_frame(&mut sim, frame(0, Vec2::ZERO, 0), 2);
    let jumper = &sim.state.seats[0];
    assert_eq!(
        jumper.body,
        PlayerBody::Airborne,
        "in the air as the bridge goes"
    );
    assert!(jumper.vel.y > 0.0, "still rising");
    let landed = landed_within(&mut sim, 2 * Ticks::RATE).expect("it lands");
    assert_eq!(landed.surface, deck::platform_named(&layout, "boat deck"));
    let jumper = &sim.state.seats[0];
    assert_eq!(jumper.pos.y, 2.5, "on the wheelhouse floor");
    assert_eq!(
        layout.room_at(jumper.pos, matches::rules().step_height),
        wheelhouse(&layout)
    );
    assert!(!jumper.is_out());
}

#[test]
fn a_jump_in_a_lurch_keeps_the_downhill_pull() {
    // Mid-swing, past the grip angle: a body that jumps is pulled toward the low side all the
    // way through the air, as on any steep deck.
    for heel in [20.0, -20.0] {
        let lifted = sims::tilted(2.0, 0.0);
        let mut sim = sims::sim(
            1,
            Some(sinking::with_events(lifted, vec![lurch(2.0, heel)])),
            None,
        );
        sims::place(&mut sim, 0, Vec3::ZERO, 0.0);
        let brace = frame(0, Vec2::ZERO, InputFrame::BRACE);
        sims::step_frame(&mut sim, brace, Ticks::from_seconds(3.2));
        let low = ShipPose::low_side(heel).y;
        let took_off = sim.state.seats[0].pos.z;
        sims::step_frame(&mut sim, frame(0, Vec2::ZERO, InputFrame::JUMP), 1);
        assert_eq!(
            sim.state.seats[0].body,
            PlayerBody::Airborne,
            "heel {heel}: off the deck"
        );
        land(&mut sim, 0);
        let jumper = &sim.state.seats[0];
        assert!(
            (jumper.pos.z - took_off) * low > 0.05,
            "heel {heel}: came down downhill"
        );
        assert!(
            jumper.vel.z * low > 0.0,
            "heel {heel}: still sliding that way"
        );
    }
}

#[test]
fn body_frozen_on_a_collapse_falls_when_its_stop_ends() {
    let layout = deck::layout("steamer");
    let scenario =
        sinking::with_events(sinking::calm(), vec![sinking::collapse(1.0, "bridge", 0.5)]);
    let mut sim = sims::sim(2, Some(scenario), Some(layout));
    sims::place(&mut sim, 0, Vec3::new(-2.5, 4.7, 0.0), 0.0);
    sims::place(&mut sim, 1, Vec3::new(-17.0, 1.2, 0.0), 0.0);
    idle(&mut sim, Ticks::RATE);
    sim.state.seats[0].hitstop = 3;
    sim.state.seats[0].held_vel = Vec3::new(0.5, 0.0, 0.0);
    idle(&mut sim, 1);
    assert_eq!(
        sim.state.seats[0].body,
        PlayerBody::Airborne,
        "off the deck as it goes"
    );
    idle(&mut sim, 1);
    sims::within(
        sim.state.seats[0].pos.y,
        4.7,
        0.0001,
        "held where it stood while the stop runs",
    );
    idle(&mut sim, 2);
    assert!(!sim.state.seats[0].is_frozen());
    idle(&mut sim, 1);
    let frozen = &sim.state.seats[0];
    assert!(frozen.pos.y < 4.69, "falling once it ends");
    assert!(frozen.vel.x > 0.0, "with the velocity it held");
}

#[test]
fn failed_railing_stops_holding() {
    let flat = deck::layout("flat_deck");
    let fail = SinkEvent {
        kind: SinkKind::RailingFail,
        at: 1.0,
        railing: 0,
        ..SinkEvent::default()
    };
    let mut sim = sims::sim(
        2,
        Some(sinking::with_events(sinking::calm(), vec![fail])),
        Some(flat.clone()),
    );
    let rules = matches::rules();
    let contacts = |sim: &MatchSim, at: Vec3, radius: f64| {
        sim.surfaces
            .borrow()
            .rail_contacts(
                &RailBody {
                    ship_point: at,
                    radius,
                    surface: 0,
                    step: rules.step_height,
                    railing_height: rules.railing_height,
                },
                None,
                None,
            )
            .len()
    };
    let railing = &flat.railings[0];
    let on_it = ((railing.from + railing.to).held() * 0.5).held();
    let near = Vec3::new(on_it.x, 0.0, on_it.y + 0.3).held();
    assert_ne!(contacts(&sim, near, rules.body_radius), 0);
    let events = idle(&mut sim, Ticks::RATE + 1);
    assert!(kinds(&events).contains(&EventKind::RailingBroke));
    assert_eq!(contacts(&sim, near, rules.body_radius), 0, "gone");
    let other = &flat.railings[1];
    let by_other = ((other.from + other.to).held() * 0.5).held();
    assert_ne!(
        contacts(
            &sim,
            Vec3::new(by_other.x, 0.0, by_other.y + 0.3).held(),
            0.4
        ),
        0,
        "the others hold"
    );
}

#[test]
fn the_cold_settles_swimmers_once_every_surface_is_under() {
    let rules = matches::rules();

    // Three swimmers over a deck sunk far under: the lone warmest wins, and the others place by
    // the cold they have left, all on the one tick the cold settles it.
    let under = || sims::scenario_of(&[[0.0, 20.0, 0.0, 0.0]], 0.0);
    let mut sim = sims::sim_over(3, under(), None);
    for seat in 0..3 {
        let at = Vec3::new(-6.0 + (6.0 * f64::from(seat)), 0.0, 0.0);
        sims::swim(&mut sim, seat, at, 0.0);
    }

    sim.state.seats[1].cold = rules.cold_meter - 0.5;
    sim.state.seats[2].cold = rules.cold_meter - 1.0;
    let events = idle(&mut sim, 1);
    assert!(sim.is_over());
    let last = events.last().expect("events");
    assert_eq!(last.kind, EventKind::MatchEnded);
    assert_eq!(last.seat, 0, "the lone warmest wins");
    for seat in [1, 2] {
        let player = &sim.state.seats[seat];
        assert_eq!(player.out_tick, 0);
        assert_eq!(player.out_cause, Cause::Cold);
    }

    assert_eq!(
        [sim.state.seats[1].place, sim.state.seats[2].place],
        [2, 3],
        "warmer places higher"
    );

    // Two swimmers as warm as each other and warmer than the third: a draw.
    let mut tied = sims::sim(3, Some(under()), None);
    for seat in 0..3 {
        let at = Vec3::new(-6.0 + (6.0 * f64::from(seat)), 0.0, 0.0);
        sims::swim(&mut tied, seat, at, 0.0);
    }

    tied.state.seats[2].cold = rules.cold_meter - 1.0;
    let ended = idle(&mut tied, 1);
    assert!(tied.is_over());
    assert_eq!(
        ended.last().expect("events").seat,
        -1,
        "a tie for the warmest is the sea's"
    );
    let places: Vec<i32> = tied.state.seats.iter().map(|player| player.place).collect();
    assert_eq!(places, vec![1, 1, 3]);

    // One still on a deck that stands: nothing settles it.
    let mut standing = sims::sim(3, Some(sinking::calm()), None);
    sims::swim(&mut standing, 1, Vec3::new(0.0, 0.0, 8.0), 0.0);
    sims::swim(&mut standing, 2, Vec3::new(0.0, 0.0, -8.0), 0.0);
    idle(&mut standing, 1);
    assert!(!standing.is_over(), "no cap: the deck's seat is still in");
}

#[test]
fn a_climb_whose_deck_collapses_drops_the_climber_back_in() {
    // The sea 0.4 m under the steamer's bridge, which goes while a swimmer beside it is
    // climbing onto it: it lets go, back into the sea.
    let layout = deck::layout("steamer");
    let rules = matches::rules();
    let sea = 4.7 - 0.4;
    let scenario = sinking::with_events(
        sims::scenario_of(&[[0.0, layout.freeboard + sea, 0.0, 0.0]], 0.0),
        vec![sinking::collapse(0.3, "bridge", 0.2)],
    );
    let mut sim = sims::sim(1, Some(scenario), Some(layout));
    sims::swim(
        &mut sim,
        0,
        Vec3::new(-2.5, 0.0, 1.5 + rules.body_radius + 0.2),
        0.0,
    );
    let press = frame(0, Vec2::new(0.0, -1.0), 0);
    sims::step_frame(&mut sim, press, 2);
    assert!(
        sim.state.seats[0].is_climbing(),
        "it started up onto the bridge"
    );
    let events = sims::step_frame(&mut sim, press, Ticks::RATE);
    let kinds = kinds(&events);
    assert!(
        kinds.contains(&EventKind::PlatformCollapsed),
        "the bridge went"
    );
    assert!(
        !kinds.contains(&EventKind::ClimbedOut),
        "it never stood on it"
    );
    let climber = &sim.state.seats[0];
    assert!(!climber.is_climbing());
    assert_eq!(climber.body, PlayerBody::Swimming, "back in the sea");
    assert!(climber.pos.y < sea, "under the surface's height, afloat");
    assert!(!climber.is_out());
}

/// Resumed from a snapshot taken in a lurch's telegraph, mid-lurch, on the collapse tick and
/// as the bodies fall, a match steps on exactly as the one it came from (D5): nothing of the
/// sinking is in a snapshot, and none of it has to be.
#[test]
fn continues_across_a_lurch_and_a_collapse() {
    let layout = deck::layout("steamer");
    let scenario = sinking::with_events(
        sims::tilted(3.0, 0.0),
        vec![lurch(1.0, 18.0), sinking::collapse(3.0, "bridge", 1.0)],
    );
    let config = Arc::new(sims::config(4, Some(scenario), 3, Some(layout)));
    let mut sim = MatchSim::create(&config);
    sims::place(&mut sim, 0, Vec3::new(-2.5, 4.7, 0.0), 0.0);
    sims::place(&mut sim, 1, Vec3::new(-3.0, 4.7, 1.0), 0.0);
    sims::place(&mut sim, 2, Vec3::new(-4.0, 2.5, 2.5), 0.0);
    sims::place(&mut sim, 3, Vec3::new(-2.5, 2.5, 0.5), 0.0);
    let walk = [
        Some(sims::frame(0, Vec2::ZERO, 0, 0.0)),
        Some(sims::frame(1, Vec2::LEFT, 0, 180.0)),
        Some(sims::frame(2, Vec2::UP, 0, 270.0)),
        Some(sims::frame(3, Vec2::ZERO, InputFrame::BRACE, 0.0)),
    ];
    let mut played = vec![sim.snapshot()];
    for _ in 0..5 * Ticks::RATE {
        sim.step(&walk);
        played.push(sim.snapshot());
    }

    let all = sim.schedule.fired(1 << 30);
    let (lurched, going) = (&all[0], &all[1]);
    let labels = ["telegraph", "mid-lurch", "collapse tick", "falling"];
    let starts = [
        lurched.warned_at + 5,
        (lurched.at + lurched.ends_at) / 2,
        going.at,
        going.at + 2,
    ];
    for (label, start) in labels.into_iter().zip(starts) {
        let start = start as usize;
        assert_eq!(played[start]["tick"].as_i32(), start as i32);
        let mut resumed = MatchSim::from_snapshot(&played[start], &config);
        if start as i32 >= going.at {
            // Asked before its first step — a client drawing what it resumed — the ship
            // already stands as the pose says.
            assert_eq!(
                under(&resumed, Vec3::new(-2.5, 4.7, 0.0)),
                Surfaces::NONE,
                "{label}: resumed without the bridge"
            );
        }

        for tick in start..(start + Ticks::RATE as usize).min(played.len() - 1) {
            resumed.step(&walk);
            assert!(
                snapshots::same(&resumed.snapshot(), &played[tick + 1]),
                "{label}, tick {}",
                tick + 1
            );
        }
    }

    let fell = played.iter().any(|snapshot| {
        snapshots::seats(snapshot)[0]["state"].as_i32() == PlayerBody::Airborne as i32
    });
    assert!(fell, "the bridge's body fell within the window");
}
