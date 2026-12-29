//! A bot held where it walks, fights or swims tries something else, as a player would (ADR 0598).

use crate::common;

use std::sync::Arc;

use common::bots::{self, flooded, goes_at_anyone, tier, BotMatch};
use common::{deck, matches, sims, sinking};
use indexmap::IndexMap;
use sim::ai::bot_chase::BotChase;
use sim::ai::bot_headway::BotHeadway;
use sim::ai::bot_unstick::{BotUnstick, Try};
use sim::ai::{BotRefuge, WalkGraph};
use sim::bonus_state::BonusState;
use sim::player_state::PlayerBody;
use sim::prop_state::PropBody;
use sim::sim_event::EventKind;
use sim::sim_math::SimMath;
use sim::{InputFrame, MatchSim, Surfaces, Ticks, Vec2, Vec3};
use sim::{Rect2, ShipLayout, ShipPlatform, ShipRamp, ShipRoom};

const SEED: i64 = 1701;

/// Seat 0's stick each tick while `hold` puts everybody back where they were.
fn sticks_held(duel: &mut BotMatch, seconds: f64, hold: impl Fn(&mut MatchSim)) -> Vec<Vec2> {
    let mut sticks = Vec::new();
    for _ in 0..Ticks::from_seconds(seconds) {
        hold(&mut duel.sim);
        let frame = duel.bot.next_frame(duel.sim.state.tick);
        let stick = frame.as_ref().map_or(Vec2::ZERO, |frame| {
            Vec2::new(f64::from(frame.move_.x), f64::from(frame.move_.y)).normalized()
        });
        sticks.push(stick);
        duel.sim.step(&[frame, None]);
        let snapshot = duel.sim.snapshot();
        duel.bot.observe(&snapshot, &duel.sim.pose());
    }

    sticks
}

#[test]
fn it_tries_one_thing_after_another_until_it_gets_on() {
    let mut unstick = BotUnstick::new(Arc::new(deck::rules()));
    let here = Vec3::new(1.0, 0.0, 1.0);
    let tried = |unstick: &mut BotUnstick, at: Vec3, seconds: f64| -> Vec<Try> {
        (0..Ticks::from_seconds(seconds))
            .filter_map(|_| unstick.tries(at, true))
            .collect()
    };
    let first = [
        Try::Shove,
        Try::Shove,
        Try::Another,
        Try::Leap,
        Try::BackOut,
    ];
    assert_eq!(tried(&mut unstick, here, 7.0), first);
    let on = here + Vec3::new(2.0, 0.0, 0.0);
    assert_eq!(
        tried(&mut unstick, on, 1.9),
        [],
        "two metres on, it is not stuck"
    );
    assert_eq!(tried(&mut unstick, on, 0.2), [Try::Shove], "then it is");
    for (slope, what) in [(0.0, "a floor"), (0.87, "the ferry's stair")] {
        let mut paces = BotUnstick::new(Arc::new(deck::rules()));
        let to_and_fro = |tick: i32| {
            let off = f64::from((tick % 18 - 9).abs()) * 0.16;
            here + Vec3::new(off, off * slope, 0.0)
        };
        let tried: Vec<Try> = (0..Ticks::from_seconds(7.0))
            .filter_map(|tick| paces.tries(to_and_fro(tick), true))
            .collect();
        assert_eq!(tried, first, "to and fro on {what} is getting nowhere too");
    }

    let mut falls = BotUnstick::new(Arc::new(deck::rules()));
    assert_eq!(tried(&mut falls, here, 1.9), []);
    let under = here + Vec3::new(0.1, -2.5, 0.0);
    assert_eq!(
        tried(&mut falls, under, 1.9),
        [],
        "it fell to another floor"
    );
    let stands = (0..Ticks::from_seconds(20.0)).all(|_| unstick.tries(on, false).is_none());
    assert!(stands, "standing of its own will, it tries nothing");
}

#[test]
fn a_bot_shoves_the_crate_that_holds_it() {
    let crates = vec![deck::crate_at(Vec3::new(-1.1, 0.0, 0.0))];
    let mut sim = sims::sim(2, None, Some(deck::crated(crates, None)));
    let hold = |sim: &mut MatchSim| {
        sims::place(sim, 0, Vec3::ZERO, 180.0);
        sims::place(sim, 1, Vec3::new(-10.0, 0.0, 0.0), 0.0);
    };
    hold(&mut sim);
    let from = sim.state.props[0].pos.x;
    let mut duel = BotMatch::new(sim, Arc::new(goes_at_anyone(tier("hard"))));
    sticks_held(&mut duel, 1.5, hold);
    let still = duel.sim.state.props[0].pos.x;
    assert!(
        (still - from).abs() < 0.05,
        "not at once: {from} to {still}"
    );
    sticks_held(&mut duel, 2.5, hold);
    let shoved = duel.sim.state.props[0].pos.x;
    assert!(shoved < from - 0.2, "held there, it shoves it: at {shoved}");
}

#[test]
fn a_bot_held_off_a_stair_takes_another() {
    let layout = deck::layout("steamer");
    let mut sim = sims::sim(2, None, Some(layout));
    let hold = |sim: &mut MatchSim| {
        sims::place(sim, 0, Vec3::new(-10.5, 0.0, 2.5), 0.0);
        sims::place(sim, 1, Vec3::new(-2.5, 4.7, 0.0), 0.0);
    };
    hold(&mut sim);
    let mut duel = BotMatch::new(sim, Arc::new(tier("hard")));
    sticks_held(&mut duel, 1.0, hold);
    let (_, _, _, first) = duel.bot.brain.routed();
    let first = first.expect("a way up");
    sticks_held(&mut duel, 4.0, hold);
    let (_, _, _, then) = duel.bot.brain.routed();
    let then = then.expect("another way up");
    assert!(
        first.0.distance_to(then.0) > 1.0,
        "by {first:?}, then by {then:?}"
    );
}

/// Wedged beside a stair, its own way was the way out, and it wriggled aside and back for good.
#[test]
fn a_bot_held_tries_its_own_way_again_between_wriggles() {
    let mut sim = sims::sim(2, None, None);
    let hold = |sim: &mut MatchSim| {
        sims::place(sim, 0, Vec3::ZERO, 180.0);
        sims::place(sim, 1, Vec3::new(-10.0, 0.0, 0.0), 0.0);
    };
    hold(&mut sim);
    let mut duel = BotMatch::new(sim, Arc::new(goes_at_anyone(tier("hard"))));
    let sticks = sticks_held(&mut duel, 5.0, hold);
    let first_aside = sticks.iter().skip(8).position(|stick| stick.x > -0.5);
    let wriggles = 8 + first_aside.expect("it wriggles");
    let own = sticks[wriggles..].iter().filter(|stick| stick.x < -0.9);
    assert!(own.clone().count() >= 25, "{} ticks", own.count());
}

/// Against a wall a seat goes nowhere, and shoved again before it can move it never would.
#[test]
fn a_bot_lets_be_a_seat_its_shoves_do_not_move() {
    let mut sim = sims::sim(2, None, None);
    let hold = |sim: &mut MatchSim| {
        sims::place(sim, 0, Vec3::ZERO, 180.0);
        sims::place(sim, 1, Vec3::new(-1.0, 0.0, 0.0), 180.0);
    };
    hold(&mut sim);
    let mut duel = BotMatch::new(sim, Arc::new(goes_at_anyone(tier("hard"))));
    let mut landed = 0;
    for _ in 0..Ticks::from_seconds(8.0) {
        hold(&mut duel.sim);
        let events = duel.step_events();
        landed += events
            .iter()
            .filter(|event| event.kind == EventKind::ShoveLanded && event.seat == 0)
            .count();
    }

    assert!((2..=5).contains(&landed), "{landed} shoves landed in 8 s");
}

/// Leaning off one edge and then off another took it a stride each way, to the end of the match.
#[test]
fn a_bot_leaning_off_edges_comes_to_stand() {
    let sinking = sims::scenario_of(
        &[[0.0, 0.96, 2.64, 0.0], [sims::HELD, 0.96, 2.64, 0.0]],
        0.0,
    );
    let mut swaying = Vec::new();
    for z in [-1.25, -1.1, -0.95] {
        let layout = deck::layout("barque");
        let mut sim = sims::sim(2, Some(sinking.clone()), Some(layout));
        for (prop, seat) in [(2, 1), (3, 0)] {
            sim.state.props[prop].body = PropBody::Held;
            sim.state.props[prop].holder = seat;
        }

        sims::place(&mut sim, 0, Vec3::new(-16.5, 2.2, z), 180.0);
        let mut hard = tier("hard");
        hard.spar_until = 0.0;
        hard.hunt_weight = 0.0;
        let mut duel = BotMatch::new(sim, Arc::new(hard));
        let mut walked = 0;
        for tick in 0..Ticks::from_seconds(10.0) {
            sims::place(&mut duel.sim, 1, Vec3::new(-20.5, 2.2, 0.3), 0.0);
            duel.step();
            let settled = tick >= Ticks::from_seconds(5.0);
            walked += i32::from(settled && duel.seat().last_move != sim::Vec2i::ZERO);
        }

        swaying.push((z, walked, duel.seat().pos));
    }

    let most = Ticks::RATE;
    assert!(
        swaying.iter().all(|(_, walked, _)| *walked < most),
        "ticks walked of the last five seconds: {swaying:.2?}"
    );
}

/// On the Titanic's C deck, its door leaves a body a lane of 8 cm that no search found.
#[test]
fn a_bot_comes_out_of_a_niche_by_a_door_a_body_just_fits() {
    let sinking = sims::scenario_of(
        &[[0.0, 6.88, -1.41, 0.0], [sims::HELD, 6.88, -1.41, 0.0]],
        0.0,
    );
    let layout = deck::layout("titanic");
    let mut sim = sims::sim(2, Some(sinking), Some(layout));
    let niche = Vec3::new(92.9, 1.5625, 2.8125);
    sims::place(&mut sim, 0, niche, 90.0);
    let mut duel = BotMatch::new(sim, Arc::new(tier("hard")));
    let mut out_at = None;
    for tick in 0..Ticks::from_seconds(20.0) {
        sims::place(&mut duel.sim, 1, Vec3::new(-60.0, 8.375, -9.0), 0.0);
        duel.step();
        let at = duel.seat().pos;
        if out_at.is_none() && at.x < 91.0 {
            out_at = Some(tick);
        }
    }

    let out_at = out_at.map(Ticks::to_seconds);
    assert!(
        out_at.is_some_and(|after| after < 8.0),
        "out of it after {out_at:?} s"
    );
}

/// The shortest way over the deck is through the galley, whose own way back was out by the door.
#[test]
fn a_bot_goes_through_a_room_to_what_lies_on_its_own_deck() {
    let mut sim = sims::sim(2, None, Some(deck::layout("barque")));
    let there = Vec3::new(0.8, 0.0, 2.55);
    sims::place(&mut sim, 0, Vec3::new(-6.6, 0.0, 0.0), 0.0);
    let mut duel = BotMatch::new(sim, Arc::new(goes_at_anyone(tier("hard"))));
    let mut nearest = f64::INFINITY;
    for _ in 0..Ticks::from_seconds(8.0) {
        sims::place(&mut duel.sim, 1, there, 180.0);
        duel.step();
        nearest = SimMath::min(nearest, duel.seat().pos.distance_to(there));
    }

    assert!(nearest < 1.5, "never nearer than {nearest:.2} m");
}

/// The way it found standing on the stair led back over it, and off it a bot was sent up again.
#[test]
fn a_bot_shoved_onto_a_stair_goes_round_it_once_off() {
    let mut stood = Vec::new();
    for (x, z) in [(4.2, -3.1), (3.9, -2.8), (4.4, -3.2)] {
        let mut sim = sims::sim(2, None, Some(deck::layout("trawler")));
        let there = Vec3::new(-5.0, 0.0, 1.2);
        sims::place(&mut sim, 0, Vec3::new(x, (x - 4.6) * 0.815, z), 180.0);
        let mut duel = BotMatch::new(sim, Arc::new(goes_at_anyone(tier("hard"))));
        let mut nearest = f64::INFINITY;
        for _ in 0..Ticks::from_seconds(10.0) {
            sims::place(&mut duel.sim, 1, there, 180.0);
            duel.step();
            nearest = SimMath::min(nearest, duel.seat().pos.distance_to(there));
        }

        stood.push(nearest);
    }

    assert!(
        stood.iter().all(|off| *off < 1.5),
        "never nearer than {stood:.2?} m"
    );
}

#[test]
fn pacing_round_one_place_is_no_headway() {
    let mut headway = BotHeadway::new(Arc::new(deck::rules()));
    let second = Ticks::RATE;
    // A metre and back, a step of 0.16 m a tick.
    let at = |tick: i32| Vec3::new(f64::from((tick % 12 - 6).abs()) * 0.16, 0.0, 0.0);
    for tick in 0..second * 4 {
        headway.saw(at(tick), true, tick);
        let held = headway.stalled_for(tick) >= second;
        assert_eq!(held, tick >= second * 3, "tick {tick}");
    }

    headway.goes_round(second * 4);
    assert!(
        headway.stalled_for(second * 4 + 1) < second,
        "it tries anew"
    );
    let mut walks = BotHeadway::new(Arc::new(deck::rules()));
    for tick in 0..second * 4 {
        walks.saw(Vec3::new(f64::from(tick) * 0.16, 0.0, 0.0), true, tick);
        assert!(walks.stalled_for(tick) < second, "a walk is headway");
    }
}

#[test]
fn a_swimmer_held_off_a_ledge_swims_for_another() {
    let mut sim = sims::sim(2, None, Some(sims::low_deck(0.4)));
    let at = Vec3::new(0.0, 0.0, 5.5);
    let hold = |sim: &mut MatchSim| {
        sims::place(sim, 1, Vec3::new(-10.0, 0.0, 0.0), 0.0);
        let cold = sim.config.rules.cold_meter;
        sims::swim(sim, 0, at, 0.0);
        sim.state.seats[0].cold = cold;
    };
    hold(&mut sim);
    let mut duel = BotMatch::new(sim, Arc::new(tier("hard")));
    let sticks = sticks_held(&mut duel, 3.0, hold);
    let straight = sticks[10];
    assert!(straight.y < -0.9, "for her side: {straight:?}");
    let aside = sticks.iter().any(|stick| stick.dot(straight) < 0.8);
    assert!(aside, "held off it a second, elsewhere along it");
}

#[test]
fn a_swimmer_held_off_a_bonus_lets_it_be() {
    let layout = sims::low_deck(deck::rules().climb_reach * 0.5);
    let mut sim = sims::bonus_sim(
        Some(matches::bonus_rules_of(600.0, 45.0, 0.0, None)),
        2,
        Some(layout),
        None,
    );
    let hold = |sim: &mut MatchSim| {
        sims::place(sim, 1, Vec3::new(10.0, 0.0, 0.0), 0.0);
        let cold = sim.config.rules.cold_meter;
        sims::swim(sim, 0, Vec3::new(0.0, 0.0, 6.0), 0.0);
        sim.state.seats[0].cold = cold;
    };
    hold(&mut sim);
    let at = Vec3::new(0.0, 0.0, 9.0);
    let (sea, id) = (sim.pose().water_height(at), sim.state.next_bonus_id());
    let afloat = BonusState::loose(0, id, 0, at.with_y(sea), true);
    sim.state.bonuses.push(afloat);
    let mut duel = BotMatch::new(sim, Arc::new(tier("hard")));
    let sticks = sticks_held(&mut duel, 2.0, hold);
    assert!(sticks[10].y > 0.9, "out to it: {:?}", sticks[10]);
    let last = sticks.last().expect("a stick");
    assert!(last.y < 0.0, "held off it, for the deck: {last:?}");
}

/// Keeping off the others it leans on the rail behind it a second, then turns to face them.
#[test]
fn a_bot_that_keeps_off_stands_where_a_rail_holds_it() {
    let mut sim = sims::sim(2, None, None);
    let hold = |sim: &mut MatchSim| {
        sims::place(sim, 0, Vec3::new(-7.0, 0.0, -3.5), 0.0);
        sims::place(sim, 1, Vec3::new(-7.0, 0.0, -1.0), 0.0);
    };
    hold(&mut sim);
    let mut profile = tier("hard");
    profile.keep_off_m = 5.0;
    let mut duel = BotMatch::new(sim, Arc::new(profile));
    let sticks = sticks_held(&mut duel, 4.0, hold);
    let still = |of: &[Vec2]| of.iter().filter(|stick| **stick == Vec2::ZERO).count();
    let (early, late) = (still(&sticks[5..25]), still(&sticks[60..]));
    assert!(early < 5, "first it backs off: still {early} ticks of 20");
    assert!(
        late > 50,
        "then it stands: still {late} ticks of {}",
        sticks.len() - 60
    );
}

/// In a corner it stepped off a seat's line into the rail for good, every eight ticks anew.
#[test]
fn a_bot_held_on_a_seats_line_stops_stepping_off_it() {
    let mut sim = sims::sim(2, None, None);
    let hold = |sim: &mut MatchSim| {
        sims::place(sim, 0, Vec3::new(3.0, 0.0, -2.4), 0.0);
        sims::place(sim, 1, Vec3::new(3.0, 0.0, -0.4), 0.0);
    };
    hold(&mut sim);
    let mut profile = tier("hard");
    profile.hunt_weight = 0.0;
    profile.lineup_weight = 0.0;
    // Keeping off nobody farther than this, it walks at nobody and stands where it is.
    profile.keep_off_m = 0.1;
    let mut duel = BotMatch::new(sim, Arc::new(profile));
    let sticks = sticks_held(&mut duel, 5.0, hold);
    let still = |of: &[Vec2]| of.iter().filter(|stick| **stick == Vec2::ZERO).count();
    let (early, late) = (still(&sticks[8..28]), still(&sticks[75..]));
    assert!(
        early < 8,
        "first it steps off it: still {early} ticks of 20"
    );
    assert!(
        late > 60,
        "then it stands: still {late} ticks of {}",
        sticks.len() - 75
    );

    // One that comes and goes is one line: against a wall it began anew each time one swung past.
    let swings = |sim: &mut MatchSim| {
        hold(sim);
        if (sim.state.tick / Ticks::RATE) % 2 == 1 {
            sims::place(sim, 1, Vec3::new(-8.0, 0.0, -0.4), 0.0);
        }
    };
    let sticks = sticks_held(&mut duel, 8.0, swings);
    let late = still(&sticks);
    assert!(late > 200, "it stands: still {late} ticks of 240");
}

/// Pulled inboard off one side, then off the other, it swayed about her middle for good.
#[test]
fn a_bot_between_two_edges_stands() {
    let mut profile = tier("hard");
    profile.hunt_weight = 0.0;
    profile.lineup_weight = 0.0;
    profile.keep_off_m = 0.1;
    profile.spar_margin_m = 0.0;
    let profile = Arc::new(profile);
    for heel in 0..6 {
        let tilt = sims::tilted(-0.7, -f64::from(heel));
        let mut layout = deck::layout("tug");
        layout.railings.clear();
        layout.props.clear();
        let mut sim = sims::sim(2, Some(tilt), Some(layout));
        sims::place(&mut sim, 0, Vec3::new(2.735, 2.4, 2.7), 0.0);
        sims::place(&mut sim, 1, Vec3::new(0.5, 2.4, 0.4), 0.0);
        let mut duel = BotMatch::new(sim, Arc::clone(&profile));
        let sticks = sticks_held(&mut duel, 12.0, |_| ());
        let late = &sticks[Ticks::from_seconds(6.0) as usize..];
        let still = late.iter().filter(|stick| **stick == Vec2::ZERO).count();
        assert!(still * 5 >= late.len() * 4, "heeled {heel}: {still} still");
    }
}

/// The rule that sent it down the stair and the one that called it up it took turns for good.
#[test]
fn called_back_up_twice_it_stays_up_a_while() {
    let (_, graph) = bots::graph_over(&Arc::new(deck::layout("barque")));
    let mut refuge = BotRefuge::new(graph, Arc::new(tier("hard")));
    let at = Ticks::from_seconds;
    refuge.calls_up(at(5.0));
    assert!(!refuge.stays_up(at(5.1)), "once, it may go down again");
    refuge.calls_up(at(20.0));
    assert!(!refuge.stays_up(at(20.1)), "that was another time");
    refuge.calls_up(at(21.0));
    assert!(refuge.stays_up(at(21.1)) && refuge.stays_up(at(28.0)));
    assert!(!refuge.stays_up(at(30.0)), "then it looks again");
}

/// A room aft, a stair down to a long low deck, and a stair up from its far end to a high one.
fn over_a_low_deck() -> ShipLayout {
    let mut layout = deck::layout("flat_deck");
    layout.railings.clear();
    layout.spawns = vec![Vec3::new(-2.0, 0.0, 0.0), Vec3::new(26.0, 0.6, 0.0)];
    let floors = [(-4.0, 4.0, 0.0), (2.0, 18.0, -1.2), (23.0, 6.0, 0.6)];
    let deck = layout.platforms[0].clone();
    layout.platforms = floors
        .iter()
        .map(|&(from, long, height)| ShipPlatform {
            area: Rect2::new(Vec2::new(from, -4.0), Vec2::new(long, 8.0)),
            height,
            ..deck.clone()
        })
        .collect();
    layout.ramps = [(0.0, 2.0, 0.0, -1.2), (20.0, 3.0, -1.2, 0.6)]
        .iter()
        .map(|&(from, long, start_height, end_height)| ShipRamp {
            area: Rect2::new(Vec2::new(from, -4.0), Vec2::new(long, 8.0)),
            start_height,
            end_height,
            ..ShipRamp::default()
        })
        .collect();
    layout.rooms = vec![ShipRoom {
        name: "aft".into(),
        area: layout.platforms[0].area,
        floor_height: 0.0,
        ..ShipRoom::default()
    }];
    layout.bonus_spots.clear();
    layout
}

/// From the stair its awash foot was shut, and from the room open: it went up and down for good.
#[test]
fn a_stairs_foot_awash_is_open_from_the_stair_too() {
    let layout = over_a_low_deck();
    let awash = sinking::scenario_of(&[[0.0, layout.freeboard - 0.93, -2.0, 0.0]], 0.0);
    let sim = sims::sim(2, Some(awash), Some(layout.clone()));
    let pose = sim.pose();
    let mut graph = WalkGraph::new(
        Arc::new(layout),
        sim.surfaces.clone(),
        Arc::new(deck::rules()),
    );
    let foot = Vec3::new(2.0, -1.2, 0.0);
    let depth = -pose.above_water(foot);
    assert!((0.1..WalkGraph::SHALLOW).contains(&depth), "{depth:.2} m");
    let foot = foot + Vec3::new(0.5, 0.0, 0.0);
    let on = |at: Vec3| sim.surfaces.borrow().under(at, 0.35, Surfaces::NONE);
    let goal = graph.zone_at(foot, on(foot));
    for (from, at) in [
        ("the room", Vec3::new(-1.0, 0.0, 0.0)),
        ("the stair", Vec3::new(0.7, -0.42, 0.0)),
    ] {
        let legs = graph.route(at, on(at), goal, &pose, false);
        assert_eq!(legs.len(), 1, "one stair down from {from}");
        assert_eq!(legs[0].to_zone, goal, "from {from}");
        assert!(graph.open(&legs, &pose), "and that way is kept");
    }
}

/// Two bonuses behind a railing: each time it turned from one to the other its count began again.
#[test]
fn it_gives_up_two_things_it_goes_to_and_fro_between() {
    let profile = tier("hard");
    let mut chase = BotChase::default();
    let mut gave_up = Vec::new();
    for tick in 0..Ticks::from_seconds(profile.bonus_give_up_s * 4.0) {
        let id = 7 + ((tick / Ticks::RATE) % 2);
        if chase.lets_be(id) {
            continue;
        }

        if let Some(until) = chase.gives_up((id, 1.2), true, tick, &profile) {
            chase.let_be(id, until);
            gave_up.push(id);
        }
    }

    gave_up.sort_unstable();
    assert_eq!(gave_up, [7, 8], "it lets both be");
}

/// Its only way out is a swim: chilled, it warms up where it stands dry before it goes.
#[test]
fn a_chilled_bot_rests_before_a_swim() {
    let layout = over_a_low_deck();
    let by_the_stern = sinking::scenario_of(&[[0.0, layout.freeboard - 0.3, -5.0, 0.0]], 0.0);
    let goes_in = |cold: f64| {
        let mut sim = sims::sim(2, Some(by_the_stern.clone()), Some(layout.clone()));
        sims::place(&mut sim, 0, Vec3::new(-1.5, 0.0, 0.0), 0.0);
        sims::place(&mut sim, 1, Vec3::new(26.0, 0.6, 0.0), 0.0);
        sim.state.seats[0].cold = cold;
        let above = sim.pose().above_water(sim.state.seats[0].pos);
        assert!(above > 0.1, "it stands dry, {above:.2} m over the water");
        let mut duel = BotMatch::new(sim, Arc::new(tier("hard")));
        let swims = |sim: &MatchSim| sim.state.seats[0].body == PlayerBody::Swimming;
        let mut ticks = 0;
        while !swims(&duel.sim) && ticks < Ticks::from_seconds(20.0) {
            duel.step();
            ticks += 1;
        }

        (f64::from(ticks) * Ticks::SECONDS_PER_TICK, duel.seat().cold)
    };
    let meter = deck::rules().cold_meter;
    let (warm_s, _) = goes_in(meter);
    let (chilled_s, cold) = goes_in(meter * 0.5);
    assert!(warm_s < 6.0, "warm, it goes at once: after {warm_s:.1} s");
    assert!(
        chilled_s > warm_s + 4.0 && cold > meter * 0.9,
        "chilled, it waits: {chilled_s:.1} s, then with {cold:.1} s of cold left"
    );
}

/// The tug's forecastle deck: at 2.4 m to the bit, its feet were in the cabin under it, and dry.
#[test]
fn a_bot_on_a_roof_awash_knows_its_feet_are_wet() {
    let by_the_port_bow = sinking::scenario_of(&[[0.0, 1.15, -13.5, 23.2]], 0.0);
    let layout = deck::layout("tug");
    let mut sim = sims::sim(2, Some(by_the_port_bow), Some(layout.clone()));
    let pose = bots::dry_within(&layout, &sim.pose());
    bots::hold(&mut sim, &pose);
    let at = Vec3::new(-4.55, 2.4, 2.3);
    let depth = sim.pose().water_height(at.held()) - at.y;
    assert!((0.1..0.4).contains(&depth), "{depth:.2} m deep there");
    let hold = |sim: &mut MatchSim| {
        sims::place(sim, 0, at.held(), 0.0);
        sims::place(sim, 1, Vec3::new(3.0, 2.4, -3.0).held(), 0.0);
    };
    hold(&mut sim);
    let mut duel = BotMatch::new(sim, Arc::new(tier("hard")));
    let mut held = 0;
    for _ in 0..Ticks::from_seconds(1.0) {
        hold(&mut duel.sim);
        duel.step();
        let pressed = duel.sim.state.seats[0].last_buttons;
        held += i32::from(pressed & InputFrame::GRAB != 0);
    }

    assert!(
        held > Ticks::RATE / 2,
        "past what wet feet stand on, it goes on hands and feet: {held} ticks of a second"
    );
}

/// Both its ends in the water, no way leads off it: it stood there and slid back into the sea.
#[test]
fn a_bot_on_a_stair_with_both_ends_under_goes_up_it() {
    let layout = deck::layout("steamer");
    let mut sim = MatchSim::create(&Arc::new(sims::config(2, None, SEED, Some(layout.clone()))));
    let foot = IndexMap::from([("forepeak", vec![2.0])]);
    bots::hold(&mut sim, &flooded(&layout, 2.0, &foot));
    let up_it = Vec3::new(15.5, 1.5, 2.05);
    sims::place(&mut sim, 0, up_it, 0.0);
    sims::place(&mut sim, 1, Vec3::new(-2.5, 4.7, 0.0), 0.0);
    let mut duel = BotMatch::new(sim, Arc::new(tier("hard")));
    let sticks = sticks_held(&mut duel, 0.5, |_| {});
    assert!(
        sticks.iter().any(|stick| stick.x < -0.5),
        "up it, toward the forecastle: {:?} at {:?} on {}, {:?}",
        duel.seat().body,
        duel.seat().pos,
        duel.seat().surface,
        duel.bot.brain.routed()
    );
}
