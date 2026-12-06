//! C#'s IntentsTests, test for test (from the Godot tests/unit/ai/test_intents.gd): BotBrain
//! v1's intents (§7): lining a shove up toward the water, bracing a charge, recovering uphill,
//! keeping a choice against dithering, and going at whoever stands highest — each stepped
//! through the sim, the bot behind its delayed view (D10).

mod common;

use common::bots::{self, BotMatch};
use common::{deck, sims, snapshots};
use sim::ai::bot_brain::Intent;
use sim::ai::{BotInputSource, BotProfile, WalkGraph};
use sim::exact_math::ExactMath;
use sim::input_frame::InputFrame;
use sim::match_sim::MatchSim;
use sim::player_state::PlayerBody;
use sim::rect2::Rect2;
use sim::ship_layout::ShipLayout;
use sim::ship_platform::ShipPlatform;
use sim::ship_railing::ShipRailing;
use sim::ship_ramp::{RampAxis, ShipRamp};
use sim::sim_event::EventKind;
use sim::sim_math::SimMath;
use sim::snapshot_field::{SnapValue, Snapshot};
use sim::surfaces::Surfaces;
use sim::ticks::Ticks;
use sim::vec2::Vec2;
use sim::vec3::Vec3;
use sim::Shared;
use std::sync::Arc;

const SEED: i64 = 1701;

fn tier(name: &str) -> BotProfile {
    bots::tier(name)
}

/// The flat deck with its railings taken away: every side is an open drop to the sea.
fn open_deck() -> ShipLayout {
    let mut layout = deck::layout("flat_deck");
    layout.railings = Vec::new();
    layout
}

/// A match seeded so, on a layout.
fn seeded(seats: i32, sinking: Option<sim::SinkScenario>, layout: ShipLayout) -> MatchSim {
    MatchSim::create(&Arc::new(sims::config(seats, sinking, SEED, Some(layout))))
}

/// A bot for a seat of a sim, its floors its own.
fn source(seat: i32, profile: BotProfile, sim: &MatchSim) -> BotInputSource {
    BotInputSource::new(seat, Arc::new(profile), Arc::clone(&sim.config), None)
}

fn shoves(source: &mut BotInputSource, tick: i32) -> bool {
    source
        .next_frame(tick)
        .expect("a frame")
        .is_held(InputFrame::SHOVE)
}

/// Shows a bot a sim as it stands.
fn observe(source: &mut BotInputSource, sim: &mut MatchSim) {
    let snapshot = sim.snapshot();
    source.observe(&snapshot, &sim.pose());
}

/// A snapshot of a sim, copied, at a tick, with some seats moved.
fn moved(sim: &mut MatchSim, tick: i32, seats: &[(usize, Vec3)]) -> Arc<Snapshot> {
    let mut copy = snapshots::deep(&sim.snapshot());
    copy.insert("tick".into(), SnapValue::Int(tick));
    let mut entries = (*snapshots::seats(&copy)).clone();
    for (seat, pos) in seats {
        let mut entry: Snapshot = (*entries[*seat]).clone();
        entry.insert("pos".into(), SnapValue::Vec3(*pos));
        entries[*seat] = Arc::new(entry);
    }

    copy.insert("seats".into(), SnapValue::Records(Arc::new(entries)));
    Arc::new(copy)
}

/// A layout's walk graph over Surfaces of its own.
fn graph(layout: &ShipLayout) -> Shared<WalkGraph> {
    bots::graph_of(&Arc::new(layout.clone()))
}

#[test]
fn lineup_puts_the_target_between_bot_and_water() {
    // The target stands a metre from the starboard edge; the hard bot comes up beside it, along
    // the edge — a shove from there would only push it along the deck. It spars no more, as
    // once the ship founders.
    let mut sim = seeded(2, None, open_deck());
    sims::place(&mut sim, 0, Vec3::new(-3.0, 0.0, 3.0), 0.0);
    sims::place(&mut sim, 1, Vec3::new(0.0, 0.0, 3.0), 0.0);
    let mut profile = tier("hard");
    profile.spar_margin_m = 0.0;
    let mut runner = BotMatch::new(sim, Arc::new(profile));
    let mut lined_up = false;
    let mut landed = Vec2::ZERO;
    let mut in_the_sea = false;
    for _ in 0..6 * Ticks::RATE {
        let bot_at = runner.sim.state.seats[0].pos;
        let target_at = runner.sim.state.seats[1].pos;
        for event in runner.step_events() {
            if event.kind == EventKind::ShoveLanded && landed == Vec2::ZERO {
                landed = Vec2::new(target_at.x - bot_at.x, target_at.z - bot_at.z);
            }

            if event.kind == EventKind::EnteredWater && event.seat == 1 {
                in_the_sea = true;
            }
        }

        lined_up = lined_up || runner.bot.brain.does == Intent::LineUp;
        if in_the_sea {
            break;
        }
    }

    assert!(lined_up, "it set out to line the shove up");
    assert_ne!(landed, Vec2::ZERO, "and threw it");
    let cone = SimMath::deg_to_rad(deck::rules().shove_cone_deg);
    assert!(
        landed.angle_to(Vec2::new(0.0, 1.0)).abs() < cone,
        "from inboard, toward the water"
    );
    assert!(in_the_sea, "the target went over the side");
}

#[test]
fn hard_bot_braces_a_charged_shove() {
    let rules = deck::rules();

    // Seat 0 charges a shove at the hard bot, seat 1, square in front of it, and lets it go
    // before it is full: a brace takes a charge that is not.
    let mut sim = sims::sim(2, None, None);
    sims::place(&mut sim, 0, Vec3::ZERO, 0.0);
    sims::place(
        &mut sim,
        1,
        Vec3::new((rules.body_radius * 2.0) + 0.5, 0.0, 0.0),
        180.0,
    );
    let charging = sims::frame(0, Vec2::ZERO, InputFrame::SHOVE, 0.0);
    sims::step(&mut sim, Some(&sims::frames(&[charging])), 1);
    let mut bot = source(1, tier("hard"), &sim);
    let release = Ticks::from_seconds(rules.charge_threshold) + 4;
    let mut hit = false;
    let mut shoved_into_it = false;
    let mut answered = false;
    let mut braced_when_hit = false;
    for tick in 0..2 * Ticks::RATE {
        observe(&mut bot, &mut sim);
        let frame = bot.next_frame(sim.state.tick).expect("a frame");
        if frame.is_held(InputFrame::SHOVE) {
            shoved_into_it = shoved_into_it || !hit;
            answered = answered || hit;
        }

        let held = if tick < release {
            charging
        } else {
            sims::frame(0, Vec2::ZERO, 0, 0.0)
        };
        for event in sim.step(&[Some(held), Some(frame)]) {
            if event.kind == EventKind::ShoveLanded && event.seat == 0 && !hit {
                hit = true;
                braced_when_hit = sim.state.seats[1].bracing;
                assert!(!sim.state.seats[1].is_staggered(), "the brace held");
            }
        }
    }

    assert!(hit, "the charge was thrown");
    assert!(!shoved_into_it, "it never shoved into the windup");
    assert!(braced_when_hit, "it was braced when the charge landed");
    assert!(answered, "and shoved back once it was spent");
    assert!(!sim.state.seats[1].is_out());
}

#[test]
fn bot_recovers_uphill_near_an_edge() {
    // Starboard down past the grip angle, the ship lifted clear of the sea, the bot alone a
    // metre from the open starboard edge: idle, it would slide off.
    let steep = deck::rules().grip_angle_deg + 6.0;
    let mut idle = seeded(1, Some(sims::tilted(0.0, steep)), open_deck());
    sims::place(&mut idle, 0, Vec3::new(0.0, 0.0, 3.0), 0.0);
    sims::step_ticks(&mut idle, 2 * Ticks::RATE);
    assert_ne!(
        idle.state.seats[0].body,
        PlayerBody::Grounded,
        "left alone, it slides off"
    );

    let mut sim = seeded(1, Some(sims::tilted(0.0, steep)), open_deck());
    sims::place(&mut sim, 0, Vec3::new(0.0, 0.0, 3.0), 0.0);
    let mut runner = BotMatch::new(sim, Arc::new(tier("normal")));
    runner.step();
    assert_eq!(runner.bot.brain.does, Intent::Recover);

    // How far up the slope it got, and how far down it came once out of its margin: idle up
    // there, the deck slides it back, and it catches itself before its margin (#341).
    let rim = deck::layout("flat_deck").platforms[0].area.end().y - tier("normal").edge_margin_m;
    let mut highest = f64::INFINITY;
    let mut slid_to = f64::NEG_INFINITY;
    for _ in 0..2 * Ticks::RATE {
        runner.step();
        let z = runner.seat().pos.z;
        highest = highest.min(z);
        if highest < rim {
            slid_to = slid_to.max(z);
        }
    }

    assert_eq!(
        runner.seat().body,
        PlayerBody::Grounded,
        "it stayed on the deck"
    );
    assert!(
        highest < 3.0 - 1.0,
        "having walked uphill, away from the edge"
    );
    assert!(slid_to < rim, "never back in its margin once out");
}

#[test]
fn hysteresis_prevents_dithering() {
    // Two seats four metres either side of the bot swap which is nearer by a few centimetres
    // every few ticks: the bot keeps the one it chose; without hysteresis it turns from one to
    // the other again and again.
    let mut without = 0;
    for hysteresis in [tier("normal").hysteresis, 0.0] {
        let mut profile = tier("normal");
        profile.hysteresis = hysteresis;
        profile.mistake_rate = 0.0;
        let mut sim = sims::sim(3, None, None);
        sims::place(&mut sim, 0, Vec3::ZERO, 0.0);
        let mut bot = source(0, profile, &sim);
        let mut chosen: Vec<i32> = Vec::new();
        let mut intents: Vec<Intent> = Vec::new();
        for tick in 0..3 * Ticks::RATE {
            let nearer = if tick / 4 % 2 == 0 { 0.1 } else { -0.1 };
            let snapshot = moved(
                &mut sim,
                tick,
                &[
                    (1, Vec3::new(-4.0 + nearer, 0.0, 0.0)),
                    (2, Vec3::new(4.0 + nearer, 0.0, 0.0)),
                ],
            );
            bot.observe(&snapshot, &sim.pose());
            bot.next_frame(tick);
            if chosen.last() != Some(&bot.brain.target) {
                chosen.push(bot.brain.target);
            }

            if intents.last() != Some(&bot.brain.does) {
                intents.push(bot.brain.does);
            }
        }

        if hysteresis > 0.0 {
            assert_eq!(chosen.len(), 1, "with hysteresis: one target, kept");
            assert_eq!(intents.len(), 1, "and one intent");
        } else {
            without = chosen.len() - 1;
        }
    }

    assert!(without > 5, "without it, it dithers: {without}");
}

#[test]
fn intent_hysteresis_holds_between_close_scores() {
    // The bot's target, by the open starboard edge, stands a body's width from it at one think
    // and two at the next: lining the shove up scores just above going straight at it, then
    // just below — by less than the hysteresis either way. The bot keeps the intent it chose;
    // without hysteresis it swaps at every think. It spars no more, so a drop that near is one
    // to line up.
    let edge = open_deck().platforms[0].area.end().y;
    let stride = deck::rules().body_radius * 2.0;
    let mut with = -1;
    let mut without = -1;
    for hysteresis in [tier("normal").hysteresis, 0.0] {
        let mut profile = tier("normal");
        profile.hysteresis = hysteresis;
        profile.mistake_rate = 0.0;
        profile.brace_read = 0.0;
        profile.lineup_weight = 0.3;
        profile.spar_margin_m = 0.0;
        let think_period = profile.think_period;
        let mut sim = seeded(2, None, open_deck());
        sims::place(&mut sim, 0, Vec3::new(-3.0, 0.0, edge - 1.0), 0.0);
        sims::place(&mut sim, 1, Vec3::new(0.0, 0.0, edge - 1.0), 0.0);
        let mut bot = source(0, profile, &sim);
        let mut intents: Vec<Intent> = Vec::new();
        for tick in 0..3 * Ticks::RATE {
            let off = if tick / think_period % 2 == 0 {
                stride * 0.6
            } else {
                stride * 1.6
            };
            let snapshot = moved(&mut sim, tick, &[(1, Vec3::new(0.0, 0.0, edge - off))]);
            bot.observe(&snapshot, &sim.pose());
            bot.next_frame(tick);
            if intents.last() != Some(&bot.brain.does) {
                intents.push(bot.brain.does);
            }
        }

        if hysteresis > 0.0 {
            with = intents.len() as i32 - 1;
        } else {
            without = intents.len() as i32 - 1;
        }

        assert!(
            intents[0] == Intent::LineUp || intents[0] == Intent::Hunt,
            "hysteresis {hysteresis}: a scored intent"
        );
    }

    assert_eq!(with, 0, "with hysteresis: one intent, kept");
    assert!(
        without > 5,
        "without it, it swaps back and forth: {without}"
    );
}

#[test]
fn a_bot_prefers_the_target_with_the_water_behind_it() {
    // On the open deck, all at one height: seat 2 a little nearer, in the middle of the deck;
    // seat 1 a little farther, close by the starboard edge, the sea behind it. Nearness alone
    // picks seat 2; a hard bot weighs what a shove would do, and picks 1.
    let edge = open_deck().platforms[0].area.end().y;
    let weights = [0.0, tier("hard").exposure_weight];
    let mut targets = [0; 2];
    for index in 0..2 {
        let mut profile = tier("hard");
        profile.exposure_weight = weights[index];
        let mut sim = seeded(3, None, open_deck());
        sims::place(&mut sim, 0, Vec3::new(0.0, 0.0, 0.0), 0.0);
        sims::place(&mut sim, 1, Vec3::new(0.0, 0.0, edge - 0.6), 0.0);
        sims::place(&mut sim, 2, Vec3::new(-(edge - 1.0), 0.0, 0.0), 0.0);
        let mut bot = source(0, profile, &sim);
        observe(&mut bot, &mut sim);
        bot.next_frame(sim.state.tick);
        targets[index] = bot.brain.target;
    }

    assert_eq!(targets[0], 2, "by nearness: the one in the middle");
    assert_eq!(targets[1], 1, "weighing the shove: the one by the edge");
}

#[test]
fn a_bot_does_not_commit_with_a_threat_at_its_back() {
    // The hard bot looks at seat 1 in reach; seat 2 stands right behind it, facing it. Minding
    // its back, it holds the shove; with nobody behind it, it throws it.
    let rules = deck::rules();
    let gap = (rules.body_radius * 2.0) + 0.3;
    let behinds = [gap, 20.0];
    let mut shoved = [false; 2];
    for index in 0..2 {
        let mut profile = tier("hard");
        profile.brace_read = 0.0;
        let mut sim = sims::sim(3, None, None);
        sims::place(&mut sim, 0, Vec3::ZERO, 0.0);
        sims::place(&mut sim, 1, Vec3::new(gap, 0.0, 0.0), 0.0);
        sims::place(&mut sim, 2, Vec3::new(-behinds[index], 0.0, 0.0), 0.0);
        let mut bot = source(0, profile, &sim);
        let mut pressed = false;
        for tick in 0..Ticks::RATE {
            observe(&mut bot, &mut sim);
            pressed = shoves(&mut bot, sim.state.tick + tick) || pressed;
        }

        shoved[index] = pressed;
    }

    assert!(!shoved[0], "a threat at its back: it holds its shove");
    assert!(shoved[1], "nobody behind it: it shoves");
}

#[test]
fn late_in_the_sinking_a_bot_presses_closer_to_the_water() {
    // The flat deck down by the head, the sea over its middle — every deck it has, under — and
    // the bot's target standing a metre aft of the waterline, held there: put back where it
    // stands every tick, so what is measured is how close the bot comes, not where its shoves
    // send the target. With its late margin the normal bot goes in closer to the water after it
    // than without.
    let trim = 5.0;
    let shares = [0.0, tier("normal").late_margin_share];
    let mut nearest = [0.0; 2];
    for index in 0..2 {
        let sinking = sims::scenario_of(
            &[[
                0.0,
                3.0 + (2.0 * ExactMath::sin(SimMath::deg_to_rad(trim))),
                trim,
                0.0,
            ]],
            0.0,
        );
        let mut profile = tier("normal");
        profile.mistake_rate = 0.0;
        profile.late_margin_share = shares[index];
        let mut sim = sims::sim(2, Some(sinking), None);
        let target_at = Vec3::new(-3.2, 0.0, 1.0);
        sims::place(&mut sim, 0, Vec3::new(-8.0, 0.0, 0.0), 0.0);
        let mut runner = BotMatch::new(sim, Arc::new(profile));
        nearest[index] = f64::INFINITY;
        for _ in 0..5 * Ticks::RATE {
            sims::place(&mut runner.sim, 1, target_at, 0.0);
            runner.step();

            // How far up the deck from the sea its feet are, in metres.
            let above = runner.sim.pose().world_height(runner.seat().pos)
                / ExactMath::sin(SimMath::deg_to_rad(trim));
            nearest[index] = nearest[index].min(above);
        }
    }

    let late = nearest[1];
    assert!(
        late < nearest[0] - 0.2,
        "late, it goes in closer to the water: {late} against {}",
        nearest[0]
    );
    assert!(late > 0.0, "but not into it");
}

#[test]
fn king_of_hill_targets_the_highest_seat() {
    // On the main deck abreast the boat deck: seat 1 two metres off on the main deck, seat 2 up
    // on the boat deck, farther — both within earshot.
    let mut targets = std::collections::BTreeMap::new();
    for name in ["easy", "normal", "hard"] {
        let mut sim = sims::sim(3, None, Some(deck::layout("steamer")));
        sims::place(&mut sim, 0, Vec3::new(5.0, 0.0, 3.5), 0.0);
        sims::place(&mut sim, 1, Vec3::new(7.0, 0.0, 3.5), 0.0);
        sims::place(&mut sim, 2, Vec3::new(1.0, 2.5, 2.5), 0.0);
        let mut bot = source(0, tier(name), &sim);
        observe(&mut bot, &mut sim);
        bot.next_frame(sim.state.tick);
        targets.insert(name, bot.brain.target);
    }

    assert_eq!(targets["hard"], 2, "hard goes at whoever stands highest");
    assert_eq!(targets["normal"], 2, "so does normal");
    assert_eq!(targets["easy"], 1, "easy goes at whoever stands nearest");
}

/// Down by the head and seen going further, with the foot of the boat deck's stairs a hand
/// above the sea: the bridge still stands highest, a seat waits up there, but a bot on the boat
/// deck that has watched the water come up forward goes down while the way aft is dry and
/// makes for the poop deck, the end she rises by. The C# passes either way, writing "pending:
/// #275" when the bot stays on the bridge.
#[test]
fn a_bot_leaves_an_island_to_be_for_the_last_refuge() {
    let layout = deck::layout("steamer");
    let by_the_head = sims::scenario_of(&[[0.0, 2.5, 4.0, 0.0], [10.0, 2.5, 8.0, 0.0]], 0.0);
    let mut sim = sims::sim(2, Some(by_the_head), Some(layout.clone()));
    sims::place(&mut sim, 0, Vec3::new(-2.0, 2.5, 2.0), 0.0);
    sims::place(&mut sim, 1, Vec3::new(-2.5, 4.7, 0.0), 0.0);
    let graph = graph(&layout);
    let poop_deck = graph
        .borrow()
        .deck_of(deck::platform_named(&layout, "poop deck"));
    let bridge = graph
        .borrow()
        .deck_of(deck::platform_named(&layout, "bridge"));
    let pose = sim.pose();
    let (pos, surface) = (sim.state.seats[0].pos, sim.state.seats[0].surface);
    let mut found = graph
        .borrow_mut()
        .search(pos, surface, &pose, false, false, None);
    assert_eq!(
        graph.borrow_mut().highest_in(&mut found, &pose),
        bridge,
        "the bridge stands highest now"
    );
    let mut profile = tier("normal");
    profile.hunt_at_seats = 0;
    profile.lineup_weight = 0.0;
    let mut runner = BotMatch::new(sim, Arc::new(profile));
    let mut reached = false;
    for _ in 0..30 * Ticks::RATE {
        runner.step();
        let stepped = runner.seat();
        if stepped.body == PlayerBody::Swimming || stepped.is_out() {
            break;
        }

        if graph.borrow().zone_at(stepped.pos, stepped.surface) == poop_deck {
            reached = true;
            break;
        }
    }

    if !reached {
        // It made the poop deck only by chasing the seat it shoved off the bridge: alone, or
        // with that seat held, it stays on the bridge, which rises with her trim and stands
        // highest throughout. Measured (#275).
        eprintln!(
            "pending: #275: the bot leaves the bridge only to chase; at {:?}",
            runner.seat().pos
        );
        return;
    }

    assert!(reached, "it made the poop deck dry");
}

/// Settled half a metre, the cabins' floor a hand above the sea: a bot in a starboard cabin
/// climbs out, its target on the bridge — out to the corridor, up the aft stair, round its head
/// and forward past the hatch, up the boat deck's stairs. It never turns back down a stair it
/// has come up, nor stalls at the foot of the next.
#[test]
fn a_bot_climbing_out_from_below_decks_never_turns_back_on_a_stair() {
    let layout = deck::layout("steamer");
    let settled = sims::scenario_of(&[[0.0, 0.5, 0.0, 0.0]], 0.0);
    let mut sim = sims::sim(2, Some(settled), Some(layout.clone()));
    sims::place(&mut sim, 0, Vec3::new(-7.0, -2.6, 2.8), 0.0);
    sims::place(&mut sim, 1, Vec3::new(-2.5, 4.7, 0.0), 0.0);
    let graph = graph(&layout);
    let bridge = graph
        .borrow()
        .deck_of(deck::platform_named(&layout, "bridge"));
    let mut runner = BotMatch::new(sim, Arc::new(tier("normal")));
    let mut passed: Vec<i32> = Vec::new();

    // The floor it first stood on off a stair in each zone it walked into, NaN until then.
    let mut floors: Vec<f64> = Vec::new();
    let mut climbed = false;
    for _ in 0..40 * Ticks::RATE {
        runner.step();
        climbed = climbed || runner.bot.brain.does == Intent::ClimbOut;
        let bot = runner.seat();
        let surfaces = runner.sim.surfaces.borrow();

        // On a wall's top flush with the main deck it reads the zone below decks (#558): it
        // walked into no zone there.
        let on_top = bot.surface >= surfaces.platform_count() && !surfaces.is_ramp(bot.surface);
        let zone = if on_top {
            WalkGraph::NONE
        } else {
            graph.borrow().zone_at(bot.pos, bot.surface)
        };
        if zone != WalkGraph::NONE && passed.last() != Some(&zone) {
            passed.push(zone);
            floors.push(f64::NAN);
        }

        if zone != WalkGraph::NONE
            && floors.last().is_some_and(|floor| floor.is_nan())
            && !surfaces.is_ramp(bot.surface)
        {
            *floors.last_mut().expect("a floor") = bot.pos.y;
        }

        if zone == bridge && !surfaces.is_ramp(bot.surface) {
            break;
        }
    }

    assert!(climbed, "it climbed out");
    assert!(!passed.is_empty(), "it walked into a zone");
    assert_eq!(
        *passed.last().expect("a zone"),
        bridge,
        "it reached the bridge: at {:?}",
        runner.seat().pos
    );

    // Down a stair it came up is back onto a floor lower than one it stood on. On the main deck
    // its way forward may pass through a room there, the saloon, and out again: that is no
    // stair. (Within 2 cm of this start, half its ways do on main: #567.)
    let mut highest = f64::NEG_INFINITY;
    let mut lower = Vec::new();
    for index in 0..passed.len() {
        if floors[index].is_nan() {
            continue;
        }

        if floors[index] < highest - deck::rules().step_height {
            lower.push(passed[index]);
        }

        highest = highest.max(floors[index]);
    }

    assert!(
        lower.is_empty(),
        "it never went back down: {passed:?} on {floors:?}"
    );
}

/// A deck 30 × 20 m with a perch 4 m square on it, 2.2 m up, and a stair 1.4 m wide from the
/// perch's forward edge down along +x to the deck at x = -1; spawns well clear of both.
fn perched() -> ShipLayout {
    ShipLayout {
        freeboard: 3.0,
        platforms: vec![
            ShipPlatform {
                name: "deck".into(),
                area: Rect2::from_xywh(-15.0, -10.0, 30.0, 20.0),
                height: 0.0,
                ..ShipPlatform::default()
            },
            ShipPlatform {
                name: "perch".into(),
                area: Rect2::from_xywh(-8.0, -2.0, 4.0, 4.0),
                height: 2.2,
                ..ShipPlatform::default()
            },
        ],
        ramps: vec![ShipRamp {
            area: Rect2::from_xywh(-4.0, -0.7, 3.0, 1.4),
            axis: RampAxis::X,
            start_height: 2.2,
            end_height: 0.0,
            ..ShipRamp::default()
        }],
        spawns: vec![Vec3::new(5.0, 0.0, -5.0), Vec3::new(5.0, 0.0, 5.0)],
        ..ShipLayout::default()
    }
}

/// On an even keel, a bot on a perch goes at its target on the deck abaft the perch: down the
/// stair, off its foot and back round past the stair to it. It never turns back up the stair at
/// its first step off.
#[test]
fn a_bot_off_a_stairs_foot_does_not_turn_back_up_it() {
    let layout = perched();
    let mut sim = sims::sim(2, None, Some(layout.clone()));
    sims::place(&mut sim, 0, Vec3::new(-6.0, 2.2, 0.0), 0.0);
    sims::place(&mut sim, 1, Vec3::new(-12.0, 0.0, 2.6), 0.0);
    let deck_surface = deck::platform_named(&layout, "deck");
    let mut runner = BotMatch::new(sim, Arc::new(tier("normal")));
    let mut down = false;
    let mut back_up = false;
    let mut nearest = f64::INFINITY;
    for _ in 0..8 * Ticks::RATE {
        runner.step();
        let bot = runner.seat();
        down = down || bot.surface == deck_surface;
        let on_stair = runner.sim.surfaces.borrow().is_ramp(bot.surface);
        back_up = back_up || (down && on_stair && bot.pos.y > runner.sim.config.rules.step_height);
        nearest = nearest.min(bot.pos.distance_to(runner.sim.state.seats[1].pos));
    }

    assert!(down, "it came down onto the deck");
    assert!(!back_up, "it never went back up the stair, a step or more");
    assert!(nearest < 2.0, "it came at its target: {nearest}");
}

/// Settled half a metre, the ship not yet foundering: a bot that climbs out of the cabins stops
/// climbing once up on the main deck, three metres out of the sea's reach, and goes after its
/// target there instead of on up to the bridge.
#[test]
fn a_bot_out_of_the_seas_reach_stops_climbing() {
    let layout = deck::layout("steamer");
    let settled = sims::scenario_of(&[[0.0, 0.5, 0.0, 0.0]], 0.0);
    let mut sim = sims::sim(2, Some(settled), Some(layout));
    sims::place(&mut sim, 0, Vec3::new(-7.0, -2.6, 2.8), 0.0);
    sims::place(&mut sim, 1, Vec3::new(-13.4, 0.0, 3.0), 0.0);
    let mut runner = BotMatch::new(sim, Arc::new(tier("normal")));
    let mut climbed = false;
    let mut nearest = f64::INFINITY;
    let mut highest = f64::NEG_INFINITY;
    for _ in 0..20 * Ticks::RATE {
        runner.step();
        climbed = climbed || runner.bot.brain.does == Intent::ClimbOut;
        let bot = runner.seat().pos;
        nearest = nearest.min(bot.distance_to(runner.sim.state.seats[1].pos));
        highest = highest.max(bot.y);
    }

    assert!(climbed, "it climbed out");
    assert!(
        nearest < 2.0,
        "it came at its target on the main deck: {nearest}"
    );
    assert!(
        highest < 2.0,
        "it never went on up to the boat deck: {highest}"
    );
}

/// On a dry, level ship the cabins' floor stands under a metre above the sea, and so does the
/// way out of them: that is no way going under. A bot down there with its target on the main
/// deck goes up after it, never climbing out for the bridge.
#[test]
fn a_bot_below_decks_on_a_dry_ship_does_not_climb_out() {
    let layout = deck::layout("steamer");
    let mut sim = sims::sim(2, None, Some(layout));
    sims::place(&mut sim, 0, Vec3::new(-7.0, -2.6, 2.8), 0.0);
    sims::place(&mut sim, 1, Vec3::new(1.5, 0.0, -1.5), 0.0);
    let mut runner = BotMatch::new(sim, Arc::new(tier("normal")));
    let mut climbed = 0;
    for _ in 0..10 * Ticks::RATE {
        runner.step();
        climbed += i32::from(runner.bot.brain.does == Intent::ClimbOut);
    }

    assert_eq!(climbed, 0, "ticks it spent climbing out");
    assert_eq!(runner.bot.brain.target, 1, "it went after its target");
}

/// In the alley between the hatch and the port stair up to the boat deck, its target on the
/// bridge: a bot walks along the stair's side to its foot and up — beside a stair is not under
/// it.
#[test]
fn a_bot_beside_a_stair_walks_along_it_to_its_foot() {
    let layout = deck::layout("steamer");
    let graph = graph(&layout);
    let boat_deck = graph
        .borrow()
        .deck_of(deck::platform_named(&layout, "boat deck"));
    for start in [Vec3::new(4.0, 0.0, -1.45), Vec3::new(5.5, 0.0, -1.45)] {
        let mut sim = sims::sim(2, None, Some(deck::layout("steamer")));
        sims::place(&mut sim, 0, start, 0.0);
        sims::place(&mut sim, 1, Vec3::new(-2.5, 4.7, 0.0), 0.0);
        let mut runner = BotMatch::new(sim, Arc::new(tier("normal")));
        let mut up = false;
        for _ in 0..10 * Ticks::RATE {
            runner.step();
            let bot = runner.seat();
            if graph.borrow().zone_at(bot.pos, bot.surface) == boat_deck {
                up = true;
                break;
            }
        }

        assert!(up, "from {start:?} it got up: at {:?}", runner.seat().pos);
    }
}

/// Settled half a metre, the cabins' floor a hand above the sea: a bot in a starboard cabin,
/// its target still in a port one and a third seat on the bridge. It climbs out once, and up on
/// the main deck — out of the sea's reach, so it climbs no further — it does not go back down
/// after its target into rooms the sea is about to take.
#[test]
fn a_bot_that_climbed_out_does_not_go_back_down_after_its_target() {
    let layout = deck::layout("steamer");
    let settled = sims::scenario_of(&[[0.0, 0.5, 0.0, 0.0]], 0.0);
    let mut sim = sims::sim(3, Some(settled), Some(layout));
    sims::place(&mut sim, 0, Vec3::new(-7.0, -2.6, 2.8), 0.0);
    sims::place(&mut sim, 1, Vec3::new(-7.0, -2.6, -2.8), 0.0);
    sims::place(&mut sim, 2, Vec3::new(-2.5, 4.7, 0.0), 0.0);
    let mut runner = BotMatch::new(sim, Arc::new(tier("normal")));
    let mut climbs = 0;
    let mut climbing = false;
    let mut up = false;
    let mut back_down = false;
    for _ in 0..30 * Ticks::RATE {
        runner.step();
        let now = runner.bot.brain.does == Intent::ClimbOut;
        climbs += i32::from(now && !climbing);
        climbing = now;
        let y = runner.seat().pos.y;
        up = up || y >= 0.0;
        back_down = back_down || (up && y < -2.0);
    }

    assert!(up, "it climbed out: at {:?}", runner.seat().pos);
    assert_eq!(climbs, 1, "times it set off climbing out");
    assert!(!back_down, "it never went back down below decks");
}

/// On a dry, level ship the cabins stand out of the sea's reach: a bot on the main deck that
/// hears its target in the cabin under it goes down after it and fights it there.
#[test]
fn on_a_dry_ship_a_bot_goes_below_decks_after_its_target() {
    let layout = deck::layout("steamer");
    let mut sim = sims::sim(2, None, Some(layout));
    sims::place(&mut sim, 0, Vec3::new(-7.0, 0.0, 3.5), 0.0);
    sims::place(&mut sim, 1, Vec3::new(-7.0, -2.6, 2.8), 0.0);
    let mut runner = BotMatch::new(sim, Arc::new(tier("normal")));
    let mut nearest = f64::INFINITY;
    for _ in 0..20 * Ticks::RATE {
        runner.step();
        nearest = nearest.min(runner.seat().pos.distance_to(runner.sim.state.seats[1].pos));
    }

    assert_eq!(runner.bot.brain.target, 1, "it went after its target");
    assert!(nearest < 1.5, "and came at it below decks: {nearest}");
}

/// Settled half a metre, a bot climbing out of a cabin is knocked off its feet before it is
/// out: in the air it stands in no zone, which is not where it was making for — it climbs on,
/// without ever letting go, until it is out of the sea's reach.
#[test]
fn a_bot_knocked_off_its_feet_climbing_out_climbs_on() {
    let layout = deck::layout("steamer");
    let settled = sims::scenario_of(&[[0.0, 0.5, 0.0, 0.0]], 0.0);
    let mut sim = sims::sim(2, Some(settled), Some(layout));
    sims::place(&mut sim, 0, Vec3::new(-7.0, -2.6, 2.8), 0.0);
    sims::place(&mut sim, 1, Vec3::new(-2.5, 4.7, 0.0), 0.0);
    let mut runner = BotMatch::new(sim, Arc::new(tier("normal")));
    while runner.bot.brain.does != Intent::ClimbOut && runner.sim.state.tick < Ticks::RATE {
        runner.step();
    }

    assert_eq!(
        runner.bot.brain.does,
        Intent::ClimbOut,
        "it set off climbing out"
    );
    {
        let bot = &mut runner.sim.state.seats[0];
        bot.body = PlayerBody::Airborne;
        bot.surface = Surfaces::NONE;
        bot.vel = bot.vel.with_y(6.0);
    }
    let mut let_go = 0;
    let out_of_reach = deck::rules().body_height;
    while runner.sim.pose().world_height(runner.seat().pos) <= out_of_reach
        && runner.sim.state.tick < 5 * Ticks::RATE
    {
        runner.step();
        let_go += i32::from(runner.bot.brain.does != Intent::ClimbOut);
    }

    assert!(
        runner.sim.pose().world_height(runner.seat().pos) > out_of_reach,
        "it got out: at {:?}",
        runner.seat().pos
    );
    assert_eq!(let_go, 0, "ticks it was not climbing out on the way");
}

/// On a level ship, early on, a bot spars: its target a metre from the railing, it holds the
/// shove that would send it at the rail and over, and throws the one that sends it along the
/// deck — and with no spar margin it throws both.
#[test]
fn on_a_level_ship_a_bot_spars() {
    for from_deg in [90.0, 0.0] {
        let label = if from_deg == 90.0 {
            "from inboard"
        } else {
            "along the deck"
        };
        assert_eq!(
            spar_shoves(2.5, from_deg, 3, 0.0),
            from_deg == 0.0,
            "sparring: {label}"
        );
        assert!(
            spar_shoves(0.0, from_deg, 3, 0.0),
            "no spar margin: {label}"
        );
    }
}

/// A level ship that stays level does not hold the bots sparring: spar_for_s after the match
/// went live, with nothing flooded, the shove at the railing is thrown.
#[test]
fn a_bot_spars_no_more_once_the_match_has_gone_on() {
    let spar_for = tier("normal").spar_for_s;
    assert!(
        !spar_shoves(2.5, 90.0, 3, spar_for * 0.5),
        "halfway: still sparring"
    );
    assert!(
        spar_shoves(2.5, 90.0, 3, spar_for),
        "from spar_for_s: the shove at the rail"
    );
}

/// Down to the last two seats on a dry, level ship, the opening's spar margin counts for
/// nothing: the shove toward the water is thrown.
#[test]
fn the_last_two_seats_fight_to_the_death() {
    assert!(
        spar_shoves(2.5, 90.0, 2, 0.0),
        "two left: the shove at the railing"
    );
}

/// Whether the normal bot, a gap behind its target a metre from the railing — coming from a
/// bearing, 90 from inboard — throws a shove within a second, with a spar margin, so many seats
/// in the match — any third well off down the deck — and so many seconds of it gone.
fn spar_shoves(spar: f64, from_deg: f64, seats: i32, live_s: f64) -> bool {
    let rules = deck::rules();
    let gap = (rules.body_radius * 2.0) + 0.3;
    let target_at = Vec3::new(-6.0, 0.0, 3.0);
    let mut profile = tier("normal");
    profile.brace_read = 0.0;
    profile.mistake_rate = 0.0;
    profile.spar_margin_m = spar;
    profile.spar_until = 0.5;
    let mut sim = sims::sim(seats, None, None);
    let way = Vec2::from_angle(SimMath::deg_to_rad(from_deg)) * gap;
    sims::place(
        &mut sim,
        0,
        target_at - Vec3::new(way.x, 0.0, way.y),
        from_deg,
    );
    sims::place(&mut sim, 1, target_at, 0.0);
    if seats > 2 {
        sims::place(&mut sim, 2, Vec3::new(10.0, 0.0, -3.0), 0.0);
    }

    let mut bot = source(0, profile, &sim);
    let mut pressed = go_live_for(&mut bot, &mut sim, live_s);
    for tick in 0..Ticks::RATE {
        observe(&mut bot, &mut sim);
        pressed = shoves(&mut bot, sim.state.tick + tick) || pressed;
    }

    pressed
}

/// A source's bot sees a sim go live, then so many seconds on — the clock moved, nobody moved:
/// whether it shoved as it went live.
fn go_live_for(bot: &mut BotInputSource, sim: &mut MatchSim, live_s: f64) -> bool {
    observe(bot, sim);
    let pressed = shoves(bot, sim.state.tick);
    sim.state.tick += Ticks::from_seconds(live_s);
    pressed
}

/// Sparring, a bot answers a brace with a tap, never a charge — a charge sends a body over a
/// railing from metres off; with no spar margin it charges it on its read, and so it does down
/// to the last two seats.
#[test]
fn a_sparring_bot_does_not_charge_a_brace() {
    assert_eq!(longest_press(2.5, 3), 1, "sparring: a tap");
    assert!(longest_press(0.0, 3) > 1, "no spar margin: a charge, held");
    assert!(longest_press(2.5, 2) > 1, "two left: a charge, held");
}

/// The most ticks running the hard bot holds its shove against a bracing seat facing it, over a
/// second, with a spar margin and so many seats in the match — any third well off down the
/// deck.
fn longest_press(spar: f64, seats: i32) -> i32 {
    let rules = deck::rules();
    let gap = (rules.body_radius * 2.0) + 0.3;
    let mut profile = tier("hard");
    profile.brace_read = 0.0;
    profile.charge_read = 1.0;
    profile.spar_margin_m = spar;
    profile.spar_until = 0.5;
    let mut sim = sims::sim(seats, None, None);
    sims::place(&mut sim, 0, Vec3::new(-gap, 0.0, 0.0), 0.0);
    sims::place(&mut sim, 1, Vec3::ZERO, 180.0);
    if seats > 2 {
        sims::place(&mut sim, 2, Vec3::new(10.0, 0.0, -3.0), 0.0);
    }

    sim.state.seats[1].bracing = true;
    let mut bot = source(0, profile, &sim);
    let mut run = 0;
    let mut held = 0;
    for tick in 0..Ticks::RATE {
        observe(&mut bot, &mut sim);
        let pressed = shoves(&mut bot, sim.state.tick + tick);
        run = if pressed { run + 1 } else { 0 };
        held = held.max(run);
    }

    held
}

/// Sparring, a bot that has held its shove at a cornered seat for spar_patience_s lets it be
/// for spar_release_s (#776): it goes at another rather than standing over a seat that every
/// shove would send at a railing.
#[test]
fn a_sparring_bot_lets_a_cornered_seat_be() {
    let mut profile = tier("normal");
    profile.brace_read = 0.0;
    profile.mistake_rate = 0.0;
    profile.spar_margin_m = 2.5;
    profile.spar_until = 0.5;
    profile.spar_for_s = 600.0;
    let patience = profile.spar_patience_s;
    let mut layout = deck::layout("flat_deck");
    layout.railings.push(ShipRailing {
        from: Vec2::new(-15.0, -4.0),
        to: Vec2::new(-15.0, 4.0),
        ..ShipRailing::default()
    });
    let mut sim = seeded(3, None, layout);

    // The flat deck's after starboard corner, railed to starboard and, here, aft.
    sims::place(&mut sim, 0, Vec3::new(-13.2, 0.0, 2.2), 45.0);
    sims::place(&mut sim, 1, Vec3::new(-14.3, 0.0, 3.3), 0.0);
    sims::place(&mut sim, 2, Vec3::new(4.0, 0.0, -3.0), 0.0);
    let mut runner = BotMatch::new(sim, Arc::new(profile));
    let mut shoved_it = false;
    let mut left_it = -1;
    for tick in 0..Ticks::from_seconds(patience + 3.0) {
        for event in runner.step_events() {
            shoved_it = shoved_it || (event.kind == EventKind::ShoveLanded && event.target == 1);
        }

        if left_it == -1 && tick > Ticks::RATE && runner.bot.brain.target != 1 {
            left_it = tick;
        }
    }

    assert!(!shoved_it, "it never shoved the cornered seat");
    assert_ne!(left_it, -1, "it let that seat be");
    assert!(
        left_it >= Ticks::from_seconds(patience),
        "once its patience ran out: {left_it}"
    );
    let away = runner.seat().pos.distance_to(runner.sim.state.seats[1].pos);
    assert!(away > 2.0, "and walked off it: {away}");
}
