//! Where a bot in the sea swims (BotSwim).

use crate::common;

use std::sync::Arc;

use common::bots::BotMatch as Duel;
use common::bots::{self, bot, flooded};
use common::{deck, matches, sims, sinking};
use indexmap::IndexMap;
use sim::ai::{BotRefuge, BotSwim, WalkGraph};
use sim::bonus_state::BonusState;
use sim::player_state::PlayerBody;
use sim::seat_rules::SeatRules;
use sim::shared::Shared;
use sim::sim_math::SimMath;
use sim::{MatchSim, Surfaces, Ticks, Vec2, Vec3};

const SEED: i64 = 1701;

/// By the walk graph's way, no climb out being within a swim.
#[test]
fn a_swimmer_in_a_flooded_corridor_swims_out_up_the_stair() {
    let layout = deck::layout("steamer");
    let rules = deck::rules();
    let settled = sinking::scenario_of(&[[0.0, 2.4, 5.0, -1.7]], 0.0);
    let mut sim = MatchSim::create(&Arc::new(sims::config(
        2,
        Some(settled),
        SEED,
        Some(layout),
    )));
    sims::place(&mut sim, 1, Vec3::new(-17.0, 1.2, 0.0), 0.0);
    sims::swim(&mut sim, 0, Vec3::new(-9.0, 0.0, -0.17), 0.0);
    let (pos, cold) = (sim.state.seats[0].pos, sim.state.seats[0].cold);
    let reach = cold * rules.swim_speed;
    assert!(
        sim.surfaces
            .borrow()
            .nearest_climb(pos, &sim.pose(), &rules, reach, rules.climb_reach, 0.0)
            .is_none(),
        "no way out in sight"
    );
    let mut duel = Duel::new(sim, bot());
    let mut dry = false;
    for _ in 0..Ticks::from_seconds(rules.cold_meter + 1.0) {
        duel.step();
        let swimmer = duel.seat();
        if swimmer.body == PlayerBody::Grounded && swimmer.pos.y >= 0.0 {
            dry = true;
            break;
        }
    }

    assert!(!duel.seat().is_out(), "the cold did not take it");
    assert!(dry, "it stood on the main deck: at {:?}", duel.seat().pos);
}

/// Its feet clear on the stair, it turned back down it, and up again at the foot, for minutes.
#[test]
fn a_bot_wading_goes_on_up_a_stair_its_feet_are_clear_on() {
    let layout = deck::layout("steamer");
    let settled = sinking::scenario_of(&[[0.0, 2.0, -5.0, 0.0]], 0.0);
    let sim = sims::sim(2, Some(settled), Some(layout.clone()));
    let pose = Arc::new(sim.pose());
    let surfaces = sim.surfaces;
    let hard = Arc::new(bots::tier("hard"));
    let graph = Shared::new(WalkGraph::new(
        Arc::new(layout),
        surfaces.clone(),
        Arc::new(deck::rules()),
    ));
    let refuges = BotRefuge::new(graph.clone(), Arc::clone(&hard));

    // Her main deck's low end awash, up the after stair to her poop.
    let zone_at = |at: Vec3| {
        let on = surfaces.borrow().under(at, 0.35, Surfaces::NONE);
        (graph.borrow().zone_at(at, on), on)
    };
    let (foot, head) = (Vec3::new(-11.0, 0.0, -3.8), Vec3::new(-14.0, 1.2, -3.8));
    let (up, _) = zone_at(Vec3::new(-14.5, 1.2, -3.8));
    for share in [0.2, 0.3, 0.4] {
        let at = foot.lerp(head, share);
        let (zone, on) = zone_at(at);
        let clear = graph.borrow_mut().floor_height(zone, at, &pose);
        assert!(
            clear >= hard.climb_margin_m,
            "{share}: its feet {clear} m clear"
        );
        let mut found = graph.borrow_mut().search(at, on, &pose, false, false, None);
        let refuge = graph.borrow_mut().highest_in(&mut found, &pose);
        let way = |onward| refuges.wade_out(zone, at, on, &pose, refuge, onward);
        assert!(way(false).is_empty(), "{share}: it sets out on no wade");
        assert_eq!(way(true).last().map(|leg| leg.to_zone), Some(up), "{share}");
    }
}

/// It waits until its meter is down to what the swim to the boat deck costs.
#[test]
fn bot_waits_in_a_pocket_then_swims_on() {
    let layout = deck::layout("steamer");
    let rules = deck::rules();
    let mut sim = MatchSim::create(&Arc::new(sims::config(2, None, SEED, Some(layout.clone()))));
    let mut rooms: IndexMap<&str, Vec<f64>> = IndexMap::new();
    for room in ["deckhouse_hall", "saloon", "deckhouse_cabins"] {
        rooms.insert(room, vec![2.25, 0.15]);
    }

    // Open to the main deck by the inner stair and to each other by open watertight doors.
    for room in ["engine_room", "aft_cabins", "hold"] {
        rooms.insert(room, vec![2.4]);
    }

    bots::hold(&mut sim, &flooded(&layout, 2.4, &rooms));
    sims::place(&mut sim, 1, Vec3::new(-2.5, 4.7, 0.0), 0.0);
    sims::swim(&mut sim, 0, Vec3::new(1.5, 0.0, 1.5), 0.0);

    // Afloat under the ceiling, its head in the air.
    let swimmer = &mut sim.state.seats[0];
    swimmer.pos = swimmer.pos.with_y(0.79).held();
    let saloon = layout.structure.as_ref().unwrap().cell_named("saloon");
    let mut duel = Duel::new(sim, bot());
    let mut waited = 0;
    let mut left_with = -1.0;
    for _ in 0..Ticks::from_seconds(rules.cold_meter / rules.pocket_cold_rate) {
        duel.step();
        let pose = duel.sim.pose();
        let swimmer = duel.seat();
        let head = swimmer.pos + (Vec3::UP * rules.head_height());
        let in_saloon = pose.in_pocket(head) && pose.cell_at(head) == saloon;
        if in_saloon && left_with < 0.0 {
            waited += 1;
        } else if left_with < 0.0 {
            left_with = swimmer.cold;
        }

        if swimmer.body == PlayerBody::Grounded || swimmer.is_out() {
            break;
        }
    }

    let waited_s = waited as f64 * Ticks::SECONDS_PER_TICK;
    assert!(
        waited_s > rules.cold_meter,
        "it waited in the pocket past a whole meter: {waited_s} s"
    );
    assert!(
        (0.0..=rules.cold_meter * 0.75).contains(&left_with),
        "and left with its meter down"
    );
    let swimmer = duel.seat();
    assert!(!swimmer.is_out(), "the cold did not take it");
    assert_eq!(
        swimmer.body,
        PlayerBody::Grounded,
        "it climbed out: at {:?}",
        swimmer.pos
    );
    assert!(swimmer.pos.y >= 2.4, "onto dry footing over the sea");
}

#[test]
fn a_bot_put_off_its_route_searches_a_fresh_one() {
    // Set down where its route does not go, it searches afresh, and counts it.
    let layout = deck::layout("steamer");
    let bridge = deck::platform_named(&layout, "bridge");
    let bridge_height = layout.platforms[bridge as usize].height;
    let mut sim = sims::sim(2, None, Some(layout));
    sims::place(&mut sim, 0, Vec3::new(-10.5, 0.0, 2.5), 0.0);
    sims::place(&mut sim, 1, Vec3::new(-2.5, bridge_height, 0.0), 0.0);
    let mut steady = (*bot()).clone();
    steady.mistake_rate = 0.0;
    let mut duel = Duel::new(sim, Arc::new(steady));
    duel.run(Ticks::from_seconds(1.0));
    let on_route = duel.bot.brain.replans();
    duel.run(Ticks::from_seconds(1.0));
    assert_eq!(
        duel.bot.brain.replans(),
        on_route,
        "on its way: no fresh search"
    );
    sims::place(&mut duel.sim, 0, Vec3::new(-17.0, 1.2, 0.0), 0.0);
    duel.run(Ticks::from_seconds(1.0));
    assert!(
        duel.bot.brain.replans() > on_route,
        "put off its route: a fresh search"
    );
}

/// Seed 21's seat 7.
#[test]
fn a_bot_trapped_below_deck_wades_out() {
    let layout = deck::layout("steamer");
    let settled = sinking::scenario_of(&[[0.0, 1.55, -5.0, 0.0]], 0.0);
    let mut sim = sims::sim(2, Some(settled), Some(layout.clone()));
    sims::place(&mut sim, 0, Vec3::new(3.5, -2.6, 2.4), 0.0);
    sims::place(&mut sim, 1, Vec3::new(-2.5, 4.7, 0.0), 0.0);
    let mut graph = WalkGraph::new(
        Arc::new(layout),
        sim.surfaces.clone(),
        Arc::new(deck::rules()),
    );
    let (pos, surface) = (sim.state.seats[0].pos, sim.state.seats[0].surface);
    let start = graph.zone_at(pos, surface);
    let pose = sim.pose();
    let mut found = graph.search(pos, surface, &pose, false, false, None);
    assert_eq!(
        graph.highest_in(&mut found, &pose),
        start,
        "no dry way leads anywhere higher"
    );
    let mut duel = Duel::new(sim, bot());
    let mut highest = f64::NEG_INFINITY;
    for _ in 0..15 * Ticks::RATE {
        duel.step();
        let seat = duel.seat();
        if seat.is_out() {
            break;
        }

        highest = SimMath::max(highest, seat.pos.y);
        if highest >= 0.0 && !duel.sim.surfaces.borrow().is_ramp(seat.surface) {
            break;
        }
    }

    assert!(!duel.seat().is_out(), "it was not taken by the sea");
    assert!(
        highest >= 0.0,
        "it got up to the main deck: at {:?}",
        duel.seat().pos
    );
}

/// Up a dry stair onto a deck awash, it swam at its ladder over the stairwell and fell back in.
#[test]
fn a_swimmer_on_its_route_goes_round_a_dry_stairwell() {
    let layout = deck::layout("barque");
    for sink in [0.9, 1.1, 1.3, 1.5] {
        let mut sim =
            MatchSim::create(&Arc::new(sims::config(2, None, SEED, Some(layout.clone()))));
        bots::hold(&mut sim, &flooded(&layout, sink, &IndexMap::new()));
        sims::place(&mut sim, 1, Vec3::new(18.0, 2.2, 0.0), 0.0);
        sims::place(&mut sim, 0, Vec3::new(-7.61, -0.175, -2.87), 0.0);
        let mut duel = Duel::new(sim, Arc::new(bots::tier("hard")));
        let mut dips = 0;
        let mut was = PlayerBody::Grounded;
        for _ in 0..Ticks::from_seconds(15.0) {
            duel.step();
            let now = duel.seat().body;
            dips += i32::from(now == PlayerBody::Swimming && was != now);
            was = now;
        }

        let at = duel.seat().pos;
        assert!(
            dips <= 2 && at.y > 2.0,
            "{sink} m down: {dips} dips, then at {at:?}"
        );
    }
}

/// Seen from one stroke and hidden from the next, it swam to and fro between them for 45 s.
#[test]
fn a_swimmer_holds_to_a_way_out_hidden_a_stroke_on() {
    let rules = Arc::new(deck::rules());
    let mine = Arc::new(SeatRules::of(&rules, None, None));
    let layout = deck::layout("ferry");
    let settled = sinking::scenario_of(&[[0.0, 2.35, -5.2, 6.5]], 0.0);
    let sim = sims::sim(2, Some(settled), Some(layout.clone()));
    let pose = Arc::new(sim.pose());
    let graph = Shared::new(WalkGraph::new(
        Arc::new(layout),
        sim.surfaces,
        Arc::clone(&rules),
    ));
    let profile = Arc::new(bots::tier("hard"));
    let swimmer = || BotSwim::new(graph.clone(), Arc::clone(&rules), Arc::clone(&profile));
    let afloat = |x: f64, z: f64| {
        let at = Vec3::new(x, 0.0, z);
        at.with_y(pose.water_height(at) - rules.swim_depth)
    };
    let straight = |at: Vec3| {
        let mut swim = swimmer();
        swim.find(rules.cold_meter, at, &pose, &mine);
        let aim = swim.way_out.map(|climb| climb.aim);
        aim.filter(|_| swim.via == Vec3::INF)
    };
    let mut held = 0;
    for step in 0..16 {
        let here = afloat(-30.0 + (f64::from(step) * 0.4), 7.0);
        let Some(aim) = straight(here) else { continue };
        let stroke = Vec2::new(aim.x - here.x, aim.z - here.z).normalized() * 0.3;
        let on = afloat(here.x + stroke.x, here.z + stroke.y);
        if straight(on).is_some() {
            continue;
        }

        let mut swim = swimmer();
        swim.gets_nowhere(here, 1, true);
        swim.find(rules.cold_meter, here, &pose, &mine);
        swim.gets_nowhere(on, 2, true);
        swim.find(rules.cold_meter, on, &pose, &mine);
        assert_eq!(swim.goal(), aim, "a stroke on from {here:?}");
        swim.lets_be(3);
        swim.find(rules.cold_meter, on, &pose, &mine);
        assert_ne!(swim.goal(), aim, "held off it, it lets it be: {on:?}");
        held += 1;
    }

    assert!(held > 0, "no way out was hidden a stroke on");
}

/// To and fro over 1.7 m it is off its last place for good, and gets nowhere.
#[test]
fn a_swimmer_lets_be_what_it_paces_round() {
    let rules = Arc::new(deck::rules());
    let layout = deck::layout("ferry");
    let settled = sinking::scenario_of(&[[0.0, 2.35, -5.2, 6.5]], 0.0);
    let sim = sims::sim(2, Some(settled), Some(layout.clone()));
    let graph = Shared::new(WalkGraph::new(
        Arc::new(layout),
        sim.surfaces,
        Arc::clone(&rules),
    ));
    let mut swim = BotSwim::new(graph, Arc::clone(&rules), Arc::new(bots::tier("hard")));
    let to_and_fro = |tick: i32| Vec3::new(-14.0 + (f64::from(tick % 30) * 0.06), 1.57, 7.4);
    let paces = (0..Ticks::from_seconds(4.0))
        .position(|tick| swim.gets_nowhere(to_and_fro(tick), tick, true));
    assert_eq!(paces, Some(Ticks::from_seconds(3.0) as usize));
    let on = |tick: i32| Vec3::new(-14.0 + (f64::from(tick) * 0.07), 1.57, 7.4);
    let mut swim_on = (1000..1400).filter(|tick| swim.gets_nowhere(on(*tick), *tick, true));
    assert_eq!(swim_on.next(), None, "swimming on, it gets somewhere");
}

/// The barque's after stairwell to port: x and z from, then to.
const STAIRWELL: [f64; 4] = [-10.4, -3.1, -7.4, -2.0];

#[test]
fn a_swimmer_swims_round_by_no_dry_stairwell() {
    let rules = Arc::new(deck::rules());
    let mine = Arc::new(SeatRules::of(&rules, None, None));
    let layout = deck::layout("barque");
    let mut sim = sims::sim(2, None, Some(layout.clone()));
    bots::hold(&mut sim, &flooded(&layout, 1.6, &IndexMap::new()));
    let pose = Arc::new(sim.pose());
    let graph = Shared::new(WalkGraph::new(
        Arc::new(layout),
        sim.surfaces.clone(),
        Arc::clone(&rules),
    ));
    let profile = Arc::new(bots::tier("hard"));
    let [west, north, east, south] = STAIRWELL;
    let over = |at: Vec2, by: f64| {
        at.x > west - by && at.x < east + by && at.y > north - by && at.y < south + by
    };
    let (mut round, mut legs) = (0, Vec::new());
    for along in 0..34 {
        for across in 0..16 {
            let at = Vec2::new(
                -12.1 + (f64::from(along) * 0.3),
                -4.8 + (f64::from(across) * 0.3),
            );
            if over(at, rules.body_radius * 2.0) {
                continue;
            }

            let here = Vec3::new(at.x, 0.0, at.y);
            let here = here.with_y(pose.water_height(here) - rules.swim_depth);
            let mut swim = BotSwim::new(graph.clone(), Arc::clone(&rules), Arc::clone(&profile));
            swim.find(rules.cold_meter, here, &pose, &mine);
            if swim.via == Vec3::INF || swim.way_out.is_none() {
                continue;
            }

            round += 1;
            let to = Vec2::new(swim.via.x, swim.via.z);
            if (0..=40).any(|part| over(at.lerp(to, f64::from(part) / 40.0), 0.1)) {
                legs.push((at, to));
            }
        }
    }

    assert!(round > 0, "no swimmer there went round by open water");
    assert!(legs.is_empty(), "over the stairwell: {legs:?}");
}

/// It falls down the stairwell on the way, climbs out and is as far off as before.
#[test]
fn a_swimmer_that_falls_in_short_of_a_bonus_lets_it_be() {
    let layout = deck::layout("barque");
    let rules = matches::bonus_rules_of(600.0, 45.0, 0.0, Some(vec![matches::double_life()]));
    for past in [-11.6, -12.6, -13.6] {
        let mut sim = sims::bonus_sim(Some(rules.clone()), 2, Some(layout.clone()), None);
        bots::hold(&mut sim, &flooded(&layout, 1.3, &IndexMap::new()));
        sims::place(&mut sim, 1, Vec3::new(18.0, 2.2, 0.0), 0.0);
        sims::place(&mut sim, 0, Vec3::new(-7.61, -0.175, -2.55), 0.0);
        let at = Vec3::new(past, 0.0, -2.55);
        let id = sim.state.next_bonus_id();
        let sea = sim.pose().water_height(at);
        let bonus = BonusState::loose(0, id, 0, at.with_y(sea), true);
        sim.state.bonuses.push(bonus);
        let mut duel = Duel::new(sim, Arc::new(bots::tier("hard")));
        let (mut dips, mut was) = (0, PlayerBody::Grounded);
        for _ in 0..Ticks::from_seconds(15.0) {
            duel.step();
            let now = duel.seat().body;
            dips += i32::from(now == PlayerBody::Swimming && was != now);
            was = now;
        }

        let at = duel.seat().pos;
        assert!(
            dips <= 3 && at.y > 2.0,
            "{past}: {dips} dips, then at {at:?}"
        );
    }
}
