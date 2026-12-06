//! BotSwimTests.cs: BotSwimTests (where a bot in the sea swims, BotSwim), BotSearchTests (the last
//! bot goes looking, #737), BotReplansTests (a bot counts its fresh searches) and BotTrappedTests
//! (a bot trapped below deck wades out), from the Godot tests/unit/ai/test_bot_swim.gd,
//! test_bot_search.gd, test_bot_replans.gd and test_bot_trapped.gd.

mod common;

use std::sync::Arc;

use common::bots::{self, bot, flooded};
use common::{deck, sims, sinking};
use indexmap::IndexMap;
use sim::ai::{BotInputSource, BotProfile, WalkGraph};
use sim::input_source::InputSource;
use sim::player_state::{PlayerBody, PlayerState};
use sim::{MatchSim, Ticks, Vec3};

const SEED: i64 = 1701;

/// A bot at seat 0 and an idle seat 1, stepped as MatchRunner steps them (asked in seat order,
/// shown each snapshot and the pose at it) — here so that the test can read the bot's brain
/// between ticks, as the C# reads its source's.
struct Duel {
    sim: MatchSim,
    bot: BotInputSource,
}

impl Duel {
    fn new(mut sim: MatchSim, profile: Arc<BotProfile>) -> Self {
        let mut bot = BotInputSource::new(0, profile, Arc::clone(&sim.config), None);
        let snapshot = sim.snapshot();
        InputSource::observe(&mut bot, &snapshot, &sim.pose());
        Duel { sim, bot }
    }

    fn step(&mut self) {
        if self.sim.is_over() {
            return;
        }

        let tick = self.sim.state.tick;
        let frame = InputSource::next_frame(&mut self.bot, tick);
        self.sim.step(&[frame, None]);
        let snapshot = self.sim.snapshot();
        InputSource::observe(&mut self.bot, &snapshot, &self.sim.pose());
    }

    fn run(&mut self, ticks: i32) {
        for _ in 0..ticks {
            self.step();
        }
    }

    fn seat(&self) -> &PlayerState {
        &self.sim.state.seats[0]
    }
}

/// Settled by the head, the lower deck under the sea and the main deck still dry: a bot shoved
/// down the aft stair into the flooded corridor swims back to the stair it came down and up it,
/// before the cold takes it. No climb out stands within a swim of where it is, so the way out is
/// the walk graph's.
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

/// The sea 2.4 m over her main deck, the deckhouse's rooms flooded over their door lintels, each
/// holding the air between them and its ceiling (SH29): a bot afloat in the saloon's pocket, with
/// nothing to climb onto there, waits until its meter is down to what the swim out to the boat
/// deck costs, then ducks out under the door's lintel and climbs onto dry footing before the cold
/// takes it (§5b.3, Q22).
#[test]
fn bot_waits_in_a_pocket_then_swims_on() {
    let layout = deck::layout("steamer");
    let rules = deck::rules();
    let mut sim = MatchSim::create(&Arc::new(sims::config(2, None, SEED, Some(layout.clone()))));
    let mut rooms: IndexMap<&str, Vec<f64>> = IndexMap::new();
    for room in ["deckhouse_hall", "saloon", "deckhouse_cabins"] {
        rooms.insert(room, vec![2.25, 0.15]);
    }

    // The engine room, open to the main deck by the inner stair, full to the sea's level; so with
    // the lower deck's cells open to it through the bulkheads' open watertight doors.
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

/// The steamer level, the two last seats: the normal bot on her boat deck and a seat idle in the
/// forward starboard cabin below, out of its sight and hearing. The bot comes for it within a
/// minute and a half.
#[test]
fn the_last_bot_finds_a_seat_hiding_below_decks() {
    let layout = deck::layout("steamer");
    let level = sinking::scenario_of(&[[0.0, 0.0, 0.0, 0.0]], 0.0);
    let mut sim = sims::sim(2, Some(level), Some(layout));
    sims::place(&mut sim, 0, Vec3::new(-2.5, 4.7, 0.0), 0.0);
    sims::place(&mut sim, 1, Vec3::new(-5.2, -2.6, 1.5), 0.0);
    let mut duel = Duel::new(sim, bot());
    let mut found_at = -1;
    for tick in 0..90 * Ticks::RATE {
        duel.step();
        if duel.bot.brain.target == 1 {
            found_at = tick;
            break;
        }
    }

    assert_ne!(
        found_at,
        -1,
        "it found the hider: the bot ended at {:?}",
        duel.seat().pos
    );
}

#[test]
fn a_bot_put_off_its_route_searches_a_fresh_one() {
    // Abaft the deckhouse, its target on the bridge: on its way, its route stands; set down where
    // the route does not go, it searches the walk graph afresh — and counts it.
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

/// Settled a metre, trimmed two degrees bow up: the engine room's floor is a hand under the sea,
/// its doorways and stair foot with it, while the forward hold's middle and the stair out of it
/// stand dry. A bot in the narrow strip of the engine room by the hold's bulkhead wades through the
/// doorway into the hold and climbs on out of it to the main deck (seed 21's seat 7).
#[test]
fn a_bot_trapped_below_deck_wades_out() {
    let layout = deck::layout("steamer");
    let settled = sinking::scenario_of(&[[0.0, 1.04, -2.0, 0.0]], 0.0);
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

        highest = highest.max(seat.pos.y);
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
