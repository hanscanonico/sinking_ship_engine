//! HitstopTests, from the Godot tests/unit/core/test_hitstop.gd, test for test.

mod common;

use std::collections::HashSet;

use common::{deck, sims, snapshots};
use indexmap::IndexMap;
use sim::brawl_rules::BrawlRules;
use sim::player_state::PlayerAction;
use sim::sim_event::{EventKind, SimEvent};
use sim::sim_math::SimMath;
use sim::{InputFrame, MatchSim, Ticks, Vec2, Vec3};

const SHOVE: i32 = InputFrame::SHOVE;
const BRACE: i32 = InputFrame::BRACE;

type Frames = IndexMap<i32, InputFrame>;

fn rules() -> BrawlRules {
    deck::rules()
}

/// The gap between two bodies' centres that leaves 0.3 m of reach between them.
fn apart() -> f64 {
    (rules().body_radius * 2.0) + 0.3
}

fn frame(seat: i32, move_: Vec2, buttons: i32) -> InputFrame {
    sims::frame(seat, move_, buttons, f64::NAN)
}

fn idle(seat: i32) -> InputFrame {
    frame(seat, Vec2::ZERO, 0)
}

fn step(sim: &mut MatchSim, frames: &Frames, ticks: i32) -> Vec<SimEvent> {
    sims::step(sim, Some(frames), ticks)
}

/// Seat 0 at the origin facing the bow, seat 1 in reach in front of it facing back, and any other
/// seats well clear.
fn duel(seats: i32) -> MatchSim {
    let mut sim = sims::sim(seats, None, None);
    sims::place(&mut sim, 0, Vec3::ZERO, 0.0);
    sims::place(&mut sim, 1, Vec3::new(apart(), 0.0, 0.0), 180.0);
    for seat in 2..seats {
        sims::place(
            &mut sim,
            seat,
            Vec3::new(-8.0, 0.0, (2.0 * seat as f64) - 6.0),
            0.0,
        );
    }

    sim
}

/// Some seats' frames with seat 0's put among them.
fn with(others: Option<&Frames>, mine: InputFrame) -> Frames {
    let mut frames = others.cloned().unwrap_or_default();
    frames.insert(mine.seat, mine);
    frames
}

fn landings(events: &[SimEvent]) -> Vec<SimEvent> {
    sims::of(events, EventKind::ShoveLanded)
}

/// Seat 0 taps a quick shove, the others sending their frames all along; steps through the tick
/// it lands on, and returns that tick's landings.
fn land(sim: &mut MatchSim, others: Option<&Frames>) -> Vec<SimEvent> {
    step(sim, &with(others, frame(0, Vec2::ZERO, SHOVE)), 1);
    let after = with(others, idle(0));
    step(sim, &after, Ticks::from_seconds(rules().shove_windup) - 1);
    let landed = landings(&step(sim, &after, 1));
    assert!(!landed.is_empty(), "the shove lands");
    landed
}

#[test]
fn hitstop_freezes_both_and_resumes() {
    let rules = rules();
    let stop = Ticks::from_seconds(rules.hitstop);
    assert_eq!(stop, 3, "a quick shove stops for about a tenth of a second");
    let mut sim = duel(2);
    land(&mut sim, None);
    assert_eq!(
        [sim.state.seats[0].hitstop, sim.state.seats[1].hitstop],
        [stop, stop],
        "both frozen"
    );
    let shover_at = sim.state.seats[0].pos;
    let target_at = sim.state.seats[1].pos;
    let action_ticks = sim.state.seats[0].action_ticks;
    let stagger = sim.state.seats[1].stagger_ticks;
    for frozen in 0..stop {
        assert!(
            sim.state.seats[0].is_frozen() && sim.state.seats[1].is_frozen(),
            "frozen tick {frozen}"
        );

        // The shover pushes on with the stick, and still nothing moves.
        step(
            &mut sim,
            &sims::frames(&[frame(0, Vec2::RIGHT, 0), idle(1)]),
            1,
        );
        let shover = &sim.state.seats[0];
        let target = &sim.state.seats[1];
        assert_eq!(shover.pos, shover_at, "the shover holds still");
        assert_eq!(target.pos, target_at, "the target holds still");
        assert_eq!(shover.action, PlayerAction::Active);
        assert_eq!(shover.action_ticks, action_ticks, "its shove waits");
        assert_eq!(target.stagger_ticks, stagger, "its stagger waits");
    }

    let shover = &sim.state.seats[0];
    let target = &sim.state.seats[1];
    assert!(
        !(shover.is_frozen() || target.is_frozen()),
        "the stop is over"
    );
    assert!(
        (target.vel.x - rules.knockback).abs() <= 0.0001,
        "the knockback, held back till now"
    );
    assert!(
        (shover.vel.x + rules.recoil).abs() <= 0.0001,
        "and the recoil"
    );
    sims::step_frame(&mut sim, idle(0), 1);
    let shover = &sim.state.seats[0];
    let target = &sim.state.seats[1];
    assert!(target.pos.x > target_at.x, "the target slides away");
    assert!(shover.pos.x < shover_at.x, "the shover rocks back");
    assert_eq!(
        shover.action_ticks,
        action_ticks + 1,
        "its shove goes on where it stopped"
    );
    assert_eq!(target.stagger_ticks, stagger - 1);
}

#[test]
fn hitstop_does_not_freeze_others() {
    let stop = Ticks::from_seconds(rules().hitstop);
    let mut sim = duel(4);
    let walk = frame(2, Vec2::RIGHT, 0);
    land(&mut sim, Some(&sims::frames(&[walk, idle(3)])));
    let frames = sims::frames(&[walk, frame(3, Vec2::ZERO, SHOVE)]);
    for frozen in 0..stop {
        assert!(sim.state.seats[0].is_frozen() && sim.state.seats[1].is_frozen());
        let walked_from = sim.state.seats[2].pos;
        step(&mut sim, &frames, 1);
        assert!(
            sim.state.seats[2].pos.x > walked_from.x,
            "frozen tick {frozen}: the walker walks on"
        );
        assert!(!(sim.state.seats[2].is_frozen() || sim.state.seats[3].is_frozen()));
    }

    let shover = &sim.state.seats[3];
    assert_eq!(
        shover.action,
        PlayerAction::Windup,
        "a third seat's press is read"
    );
    assert_eq!(shover.action_ticks, stop - 1, "and its windup runs on");
}

/// The frames of the continuation test's five seats on a tick.
fn script(tick: i32) -> Vec<Option<InputFrame>> {
    vec![
        Some(sims::frame(
            0,
            Vec2::ZERO,
            if tick == 0 { SHOVE } else { 0 },
            0.0,
        )),
        Some(sims::frame(1, Vec2::ZERO, 0, 180.0)),
        Some(sims::frame(
            2,
            Vec2::ZERO,
            if tick == 1 { SHOVE } else { 0 },
            180.0,
        )),
        Some(sims::frame(3, Vec2::ZERO, BRACE, 0.0)),
        Some(sims::frame(
            4,
            Vec2::ZERO,
            if tick == 0 { SHOVE } else { 0 },
            180.0,
        )),
    ]
}

#[test]
fn hitstop_survives_snapshot_continuation() {
    let rules = rules();

    // Seat 0 lands a quick shove on seat 1; seat 2, behind seat 1, lands one on it while it is
    // frozen; seat 3 braces against seat 4's quick shove, a short stop.
    let mut sim = sims::sim(5, None, None);
    sims::place(&mut sim, 0, Vec3::ZERO, 0.0);
    sims::place(&mut sim, 1, Vec3::new(apart(), 0.0, 0.0), 180.0);
    sims::place(&mut sim, 2, Vec3::new(2.0 * apart(), 0.0, 0.0), 180.0);
    sims::place(&mut sim, 3, Vec3::new(-8.0, 0.0, 2.0), 0.0);
    sims::place(&mut sim, 4, Vec3::new(-8.0 + apart(), 0.0, 2.0), 180.0);
    let mut played = vec![sim.snapshot()];
    for tick in 0..Ticks::RATE {
        sim.step(&script(tick));
        played.push(sim.snapshot());
    }

    let mut frozen_starts = 0;
    let mut stops: HashSet<i32> = HashSet::new();
    for start in 0..played.len() - 1 {
        let mut frozen = false;
        for entry in snapshots::seats(&played[start]).iter() {
            let hitstop = entry["hitstop"].as_i32();
            if hitstop > 0 {
                frozen = true;
                stops.insert(hitstop);
            }
        }

        if !frozen {
            continue;
        }

        frozen_starts += 1;
        let mut resumed = MatchSim::from_snapshot(&played[start], &sim.config);
        let last = (Ticks::RATE as usize).min(played.len() - 1 - start);
        for offset in 1..last + 1 {
            resumed.step(&script((start + offset - 1) as i32));
            assert!(
                snapshots::same(&resumed.snapshot(), &played[start + offset]),
                "continuation from tick {start} diverged at tick {offset}"
            );
        }
    }

    assert!(frozen_starts > 0, "resumed from inside a stop");
    assert!(
        stops.contains(&Ticks::from_seconds(rules.hitstop_braced)),
        "a braced stop was resumed"
    );
}

#[test]
fn a_frozen_seat_still_turns_its_look() {
    let mut sim = duel(2);
    land(&mut sim, None);
    let aimed = sim.state.seats[0].shove_facing;
    for look_deg in [90.0, -135.0] {
        sims::step_frame(&mut sim, sims::frame(0, Vec2::ZERO, 0, look_deg), 1);
        let shover = &sim.state.seats[0];
        assert!(shover.is_frozen());
        let look = InputFrame::yaw_angle(InputFrame::quantize_yaw(SimMath::deg_to_rad(look_deg)));
        assert_eq!(
            shover.facing, look,
            "frozen, the look turns it to {look_deg}°"
        );
        assert_eq!(shover.pos, Vec3::ZERO, "where it stands");
    }

    assert_eq!(
        sim.state.seats[0].shove_facing, aimed,
        "the shove keeps its aim"
    );
}

#[test]
fn meters_are_frozen_during_the_stop() {
    let rules = rules();
    let stop = Ticks::from_seconds(rules.hitstop_braced);

    // Seat 1 braces facing the shove, so it spends stamina the whole time; seat 0, low on stamina
    // and done waiting, would be regaining it.
    let mut sim = duel(2);
    let brace = frame(1, Vec2::ZERO, BRACE);
    let landed = land(&mut sim, Some(&sims::frames(&[brace])));
    assert_eq!(landed.len(), 1);
    assert!(sim.state.seats[1].bracing, "the brace took it");
    assert_eq!(sim.state.seats[1].hitstop, stop);
    sim.state.seats[0].stamina = rules.stamina_max * 0.5;
    sim.state.seats[0].stamina_wait = 0;
    let meters = |sim: &MatchSim| {
        let shover = &sim.state.seats[0];
        let target = &sim.state.seats[1];
        [
            shover.stamina,
            shover.stamina_wait as f64,
            target.stamina,
            target.stamina_wait as f64,
        ]
    };
    let held = meters(&sim);
    assert!(
        sim.state.seats[1].stamina_wait > 0,
        "the brace has been spending"
    );
    let frames = sims::frames(&[idle(0), brace]);
    step(&mut sim, &frames, stop);
    assert_eq!(meters(&sim), held, "no drain, no regen, no wait counted");
    assert!(sim.state.seats[1].bracing, "and the brace holds");
    step(&mut sim, &frames, 1);
    assert!(
        sim.state.seats[0].stamina > held[0],
        "the shover's stamina comes back"
    );
    assert!(
        sim.state.seats[1].stamina < held[2],
        "the brace spends again"
    );
}

#[test]
fn a_press_during_the_stop_counts_as_it_ends() {
    let stop = Ticks::from_seconds(rules().hitstop_braced);

    // Seat 1, braced, is not staggered: only the stop stands between its press and a windup. Held
    // through the stop, the press is read the tick the stop is over.
    let mut sim = duel(2);
    let brace = frame(1, Vec2::ZERO, BRACE);
    land(&mut sim, Some(&sims::frames(&[brace])));
    assert!(!sim.state.seats[1].is_staggered());
    let press = frame(1, Vec2::ZERO, SHOVE);
    step(&mut sim, &sims::frames(&[idle(0), press]), stop);
    let target = &sim.state.seats[1];
    assert_eq!(
        target.action,
        PlayerAction::Idle,
        "nothing moves on inside the stop"
    );
    assert!(!target.is_frozen());
    step(&mut sim, &sims::frames(&[idle(0), press]), 1);
    let target = &sim.state.seats[1];
    assert_eq!(
        target.action,
        PlayerAction::Windup,
        "pressed in the stop, held after: read"
    );
    assert_eq!(target.action_ticks, 0, "on the first tick after it");

    // Pressed and let go inside the stop, it never happened.
    let mut tapped = duel(2);
    land(&mut tapped, Some(&sims::frames(&[brace])));
    step(&mut tapped, &sims::frames(&[idle(0), press]), 1);
    step(&mut tapped, &sims::frames(&[idle(0), brace]), stop);
    let tapper = &tapped.state.seats[1];
    assert_eq!(
        tapper.action,
        PlayerAction::Idle,
        "a tap inside the stop: nothing"
    );
    assert!(tapper.bracing, "and the brace it never let go of holds");
}

#[test]
fn a_third_seat_hitting_a_frozen_seat_lands_and_the_longer_stop_wins() {
    let rules = rules();
    let quick = Ticks::from_seconds(rules.hitstop);

    // Seat 2 stands behind seat 1 and taps one tick after seat 0: its shove lands on seat 1 while
    // seat 0's stop holds it.
    let mut sim = duel(3);
    sims::place(&mut sim, 2, Vec3::new(2.0 * apart(), 0.0, 0.0), 180.0);
    step(
        &mut sim,
        &sims::frames(&[frame(0, Vec2::ZERO, SHOVE), idle(2)]),
        1,
    );
    let mut frames = sims::frames(&[idle(0), frame(2, Vec2::ZERO, SHOVE)]);
    step(&mut sim, &frames, 1);
    frames.insert(2, idle(2));
    step(
        &mut sim,
        &frames,
        Ticks::from_seconds(rules.shove_windup) - 2,
    );
    assert_eq!(
        landings(&step(&mut sim, &frames, 1)).len(),
        1,
        "seat 0's lands"
    );
    assert_eq!(sim.state.seats[1].hitstop, quick);
    let landed = landings(&step(&mut sim, &frames, 1));
    assert_eq!(landed.len(), 1, "seat 2's lands on the frozen seat");
    assert_eq!(landed[0].seat, 2);
    assert_eq!(landed[0].target, 1);
    let target = &sim.state.seats[1];
    assert_eq!(target.hitstop, quick, "a fresh stop outlasts the one left");
    assert_eq!(
        sim.state.seats[0].hitstop,
        quick - 1,
        "seat 0's own stop runs on"
    );
    assert_eq!(target.last_hit_by, 2);
    assert!(
        (sims::sent(target).x + rules.knockback * rules.restagger_mult).abs() <= 0.0001,
        "the new hit sends it back, a combo on a staggered body"
    );
    step(&mut sim, &frames, quick);
    let target = &sim.state.seats[1];
    assert!(!target.is_frozen());
    assert!((target.vel.x + rules.knockback * rules.restagger_mult).abs() <= 0.0001);

    // A stop with more left than a new hit's keeps it: a full charge, then a tap.
    let full = Ticks::from_seconds(rules.charge_full);
    let windup = Ticks::from_seconds(rules.shove_windup);
    let mut longer = duel(3);
    sims::place(&mut longer, 2, Vec3::new(2.0 * apart(), 0.0, 0.0), 180.0);
    let tap_at = full + 1 - windup;
    for tick in 0..full + 2 {
        let hold = if tick < full { SHOVE } else { 0 };
        let tap = if tick == tap_at { SHOVE } else { 0 };
        step(
            &mut longer,
            &sims::frames(&[frame(0, Vec2::ZERO, hold), frame(2, Vec2::ZERO, tap)]),
            1,
        );
    }

    assert_eq!(
        longer.state.seats[2].hitstop, quick,
        "the tap landed on the frozen seat"
    );
    assert_eq!(
        longer.state.seats[1].hitstop,
        Ticks::from_seconds(rules.hitstop_charged) - 1,
        "the charge's longer stop is kept"
    );
}

#[test]
fn a_charged_hit_stops_longer_than_a_quick_one() {
    let rules = rules();
    let quick = Ticks::from_seconds(rules.hitstop);
    let charged = Ticks::from_seconds(rules.hitstop_charged);
    let braced = Ticks::from_seconds(rules.hitstop_braced);
    assert!(charged > quick);
    assert!(braced < quick);
    let mut sim = duel(2);
    land(&mut sim, None);
    assert_eq!(sim.state.seats[1].hitstop, quick, "a quick shove");

    let mut full = duel(2);
    sims::step_frame(
        &mut full,
        frame(0, Vec2::ZERO, SHOVE),
        Ticks::from_seconds(rules.charge_full),
    );
    assert_eq!(landings(&sims::step_frame(&mut full, idle(0), 1)).len(), 1);
    assert_eq!(
        [full.state.seats[0].hitstop, full.state.seats[1].hitstop],
        [charged, charged],
        "a full charge stops both longer"
    );

    let mut clang = duel(2);
    land(
        &mut clang,
        Some(&sims::frames(&[frame(1, Vec2::ZERO, BRACE)])),
    );
    assert_eq!(
        [clang.state.seats[0].hitstop, clang.state.seats[1].hitstop],
        [braced, braced],
        "a braced hit, briefly"
    );
}

#[test]
fn recoil_is_applied_once_when_a_shove_lands_on_two_bodies() {
    let rules = rules();

    // Two bodies 35° either side of the look: outside autoaim, so the shove goes straight ahead,
    // and inside its cone, so it lands on both.
    let mut sim = sims::sim(3, None, None);
    sims::place(&mut sim, 0, Vec3::ZERO, 0.0);
    for (seat, angle) in [(1, 35.0), (2, -35.0)] {
        let along = (Vec2::from_angle(SimMath::deg_to_rad(angle)).held()
            * SimMath::round_to_single(apart() - 0.1))
        .held();
        sims::place(&mut sim, seat, Vec3::new(along.x, 0.0, along.y), 180.0);
    }

    let landed = land(&mut sim, None);
    assert_eq!(landed.len(), 2, "one shove, two bodies");
    assert!(
        (sims::sent(&sim.state.seats[0]).length() - rules.recoil).abs() <= 0.0001,
        "rocked back once"
    );
    let stop = sim.state.seats[0].hitstop;
    sims::step_frame(&mut sim, idle(0), stop);
    let shover = &sim.state.seats[0];
    assert!((Vec2::new(shover.vel.x, shover.vel.z).length() - rules.recoil).abs() <= 0.0001);
}
