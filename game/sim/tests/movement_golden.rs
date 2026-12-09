//! Movement and Hazards held to what the Godot game's do (the C# `MovementGoldenTests`, its
//! `MovementGoldens` printed by tools/godot_goldens/movement.gd, the game's extension off):
//! forty episodes of sixty ticks on the steamer, each a world made anew as a match makes its
//! own, on an authored sinking that heels her to 30° — eight seats on the points Godot printed,
//! handed seeded walks, braces, jumps and knocks, her props sliding as she tilts — the tick run
//! as MatchSim runs it without its shoves and its water rules.
//!
//! Godot keeps a body's point and speed in 32-bit vectors; the sim keeps 64 bits. So after one
//! tick every seat and prop is held within a 32-bit float's rounding of Godot's (FIRST_NEAR),
//! and what is counted or chosen the same; later ticks count the seats and props still with
//! Godot's and hold how many are not to the strays the C# allows (TOLD).
//!
//! `tests/golden/movement.txt` is the C# file's lines, moved by `tools/cs_goldens.py`.

mod common;

use std::sync::Arc;

use common::{golden_text, sims};
use indexmap::IndexMap;
use sim::currents::Currents;
use sim::faces::{Faces, Up};
use sim::falls::Falls;
use sim::hazards::Hazards;
use sim::input_frame::InputFrame;
use sim::match_config::MatchConfig;
use sim::match_state::{MatchPhase, MatchState};
use sim::movement::Movement;
use sim::pieces::Pieces;
use sim::player_state::PlayerState;
use sim::prop_state::PropState;
use sim::seat_rules::SeatRules;
use sim::seed_streams::SeedStreams;
use sim::shape_stock::ShapeStock;
use sim::shared::Shared;
use sim::sim_math::SimMath;
use sim::sim_rng::SimRng;
use sim::surfaces::Surfaces;
use sim::ticks::Ticks;
use sim::vec2i::Vec2i;
use sim::vec3::Vec3;

const SEATS: i32 = 8;
const TICKS: i32 = 60;
const APART: i32 = 450;
const SEED: i64 = 20;

/// How near Godot's a point or a speed is held after one tick, in metres and metres a second.
const FIRST_NEAR: f64 = 2e-6;

/// How near a seat or a prop still with Godot's is to it, after the later ticks.
const NEAR: f64 = 2e-5;

/// The ticks of an episode Godot printed, and how many seats and props of all its episodes may
/// be off Godot's after each.
const TOLD: [(i32, i32); 4] = [(0, 0), (9, 4), (29, 14), (59, 28)];

type Printed = IndexMap<String, Vec<String>>;

fn scenario() -> sim::sink_scenario::SinkScenario {
    sims::scenario_of(&[[0.0, 0.0, 0.0, 0.0], [600.0, 2.0, 6.0, 30.0]], 0.0)
}

/// What Godot printed, a line's words by its kind, episode, tick or seat, and index.
fn printed() -> Printed {
    let mut printed = IndexMap::new();
    for line in golden_text::lines("movement") {
        let words: Vec<String> = golden_text::words(&line)
            .into_iter()
            .map(str::to_string)
            .collect();
        let mut key = format!("{} {} {}", words[0], words[1], words[2]);
        if words[0] == "seat" || words[0] == "prop" {
            key += &format!(" {}", words[3]);
        }

        assert!(printed.insert(key, words).is_none(), "{line}");
    }

    printed
}

fn int(word: &str) -> i32 {
    word.parse().unwrap_or_else(|_| panic!("an int: {word}"))
}

fn numbers(words: &[String], from: usize, count: usize) -> Vec<f64> {
    (0..count)
        .map(|index| golden_text::number(&words[from + index]))
        .collect()
}

#[derive(Default)]
struct Tally {
    strays: [i32; 4],
    asked: [i32; 4],
    farthest: [f64; 4],
    strayed: [Vec<String>; 4],
}

#[test]
fn bodies_and_props_move_as_godots() {
    let printed = printed();
    let mut rng = SimRng::new(SEED);
    let mut episodes = 0;
    while printed.contains_key(&format!("tick {episodes} 0")) {
        episodes += 1;
    }

    assert_eq!(episodes, 40, "every episode Godot printed");
    let mut tally = Tally::default();
    for episode in 0..episodes {
        run_episode(episode, &mut rng, &printed, &mut tally);
    }

    for (index, &(tick, _)) in TOLD.iter().enumerate() {
        println!(
            "after tick {tick}: {} of {} off Godot's, the others within {:.3e}: {}",
            tally.strays[index],
            tally.asked[index],
            tally.farthest[index],
            tally.strayed[index].join("; ")
        );
    }

    for (index, &(tick, strays)) in TOLD.iter().enumerate() {
        assert!(tally.asked[index] >= episodes * SEATS, "tick {tick}");
        assert!(
            tally.strays[index] <= strays,
            "after tick {tick}: {}",
            tally.strayed[index].join("; ")
        );
    }
}

fn run_episode(episode: i32, rng: &mut SimRng, printed: &Printed, tally: &mut Tally) {
    let rules = Arc::new(common::matches::rules());
    let layout = Arc::new(common::deck::layout("steamer"));
    let config = Arc::new(MatchConfig::new(
        &common::matches::root(),
        1,
        SEATS,
        Arc::clone(&rules),
        Arc::clone(&layout),
        Arc::new(scenario()),
        0,
    ));
    let schedule = config.schedule();
    let stock = config.shapes();
    let grid = config.grid();
    let deck = ShapeStock::deck_of(&stock, &layout, &grid);
    let surfaces = Shared::new(Surfaces::new(
        Arc::clone(&layout),
        Some(Arc::clone(&grid)),
        Some(&deck),
    ));
    let turns = config.sea().capsized_movement;
    let faces = Shared::new(Faces::new(
        Arc::clone(&layout),
        surfaces.clone(),
        rules.brace_holds_to,
        turns,
        Some(Arc::clone(&stock)),
        0,
    ));
    let pieces = Shared::new(Pieces::new(
        Arc::clone(&layout),
        Arc::clone(&schedule),
        faces.clone(),
        rules.brace_holds_to,
        turns,
        config.sea(),
        Some(Arc::clone(&stock)),
    ));
    let currents = Currents::of_piece(&config, &schedule, 0).map(Shared::new);
    let hazards = Shared::new(Hazards::new(
        Arc::clone(&config),
        surfaces.clone(),
        0,
        Some(pieces.clone()),
        currents.clone(),
    ));
    let falls = Falls::of_piece(&config, &schedule, 0, currents.as_ref()).map(Shared::new);
    let mut movement = Movement::new(
        Arc::clone(&rules),
        faces.clone(),
        Some(hazards.clone()),
        Arc::clone(&grid),
        0,
        currents,
        falls,
    );
    let mut state = MatchState::new();
    state.match_seed = 1;
    state.rng = SeedStreams::derive(1, "match");
    state.phase = MatchPhase::Live;
    state.props = PropState::from_layout(&layout);
    state.railing_hp = vec![rules.railing_hp; layout.railings.len()];
    state.up = vec![Up::Deck as i32];
    for _ in 1..pieces.borrow().count() {
        state.up.push(-1);
    }

    let start = episode * APART;
    let broken = state.broken_railings();
    pieces
        .borrow_mut()
        .honour(0, &schedule.pose_at(start), &broken, &state.props, false);
    let mut rules_by_seat = Vec::new();
    for seat in 0..SEATS {
        let mut player = PlayerState::new(seat);
        let spawn = &printed[&format!("spawn {episode} {seat}")];
        let point = numbers(spawn, 3, 3);
        player.pos = Vec3::new(point[0], point[1], point[2]);
        player.surface = surfaces
            .borrow()
            .under(player.pos, rules.step_height, Surfaces::NONE);
        assert_eq!(
            player.surface,
            int(&spawn[6]),
            "the deck under seat {seat} of episode {episode}"
        );
        player.stamina = rules.stamina_max;
        player.cold = rules.cold_meter;
        player.breath = rules.breath_meter;
        state.seats.push(player);
        rules_by_seat.push(Arc::new(SeatRules::of(&rules, None, None)));
    }

    let all: Vec<i32> = (0..SEATS).collect();
    let stagger = Ticks::from_seconds(rules.stagger);
    let mut count = 0;
    for at in 0..TICKS {
        let tick = start + at;
        let mut events = Vec::new();
        let pose = schedule.pose_at(tick);
        let broken = state.broken_railings();
        pieces
            .borrow_mut()
            .honour(0, &pose, &broken, &state.props, false);
        let framed = movement.face(&mut state, &pose.of_piece(0), tick, &mut events);
        for player in &mut state.seats {
            if at % 8 == 0 {
                if rng.randi_range(0, 7) == 0 {
                    player.last_move = Vec2i::new(0, 0);
                } else {
                    let x = rng.randi_range(-127, 127);
                    let y = rng.randi_range(-127, 127);
                    player.last_move = InputFrame::clamp_axes(Vec2i::new(x, y));
                }

                player.bracing = rng.randi_range(0, 9) == 0;
            }

            if rng.randi_range(0, 39) == 0
                && !player.is_frozen()
                && !player.is_staggered()
                && movement.can_leap(player, &framed)
            {
                movement.leap(player, &framed, rules.jump_height);
            }

            if rng.randi_range(0, 59) == 0 {
                let angle = rng.randi_range(0, 255) as f64 / 256.0 * SimMath::TAU;

                // The knock is handed over as the 32-bit vector Godot's script made of it.
                player.vel = Vec3::new(
                    SimMath::cos(angle) * rules.knockback,
                    player.vel.y,
                    SimMath::sin(angle) * rules.knockback,
                )
                .held();
                player.stagger_ticks = stagger;
            }
        }

        movement.forces(&mut state, &all, &framed, &rules_by_seat);
        let feet_before = movement.move_(&mut state, &all, &framed, tick, &mut events);
        movement.ground(&mut state, &all, tick, &mut events, &feet_before);
        hazards
            .borrow_mut()
            .step(&mut state, &pose, tick, &mut events);
        movement.unface(&mut state);
        count += events.len() as i32;
        for (index, &(told, _)) in TOLD.iter().enumerate() {
            if told == at {
                hold(episode, at, &mut state, count, printed, index, tally);
            }
        }
    }
}

/// Every seat and prop of a state against Godot's after the same tick: one with Godot's — its
/// body, surface and stagger the same, its point and speed near — adds how far off it is to the
/// farthest yet; another is counted, and named. After the first tick the tick's events and
/// broken railings are Godot's too.
fn hold(
    episode: i32,
    at: i32,
    state: &mut MatchState,
    events: i32,
    printed: &Printed,
    index: usize,
    tally: &mut Tally,
) {
    let when = format!("{episode} {at}");
    let near = if at == 0 { FIRST_NEAR } else { NEAR };
    if at == 0 {
        let told = &printed[&format!("tick {when}")];
        assert_eq!(
            events,
            int(&told[3]),
            "episode {episode}: the first tick's events"
        );
        assert_eq!(
            state.broken_railings().len() as i32,
            int(&told[4]),
            "episode {episode}: broken railings"
        );
    }

    for player in &state.seats {
        let words = &printed[&format!("seat {when} {}", player.seat)];
        let same = player.body as i32 == int(&words[10])
            && player.surface == int(&words[11])
            && player.stagger_ticks == int(&words[12]);
        let mut far = SimMath::max(
            farthest(player.pos, &numbers(words, 4, 3)),
            farthest(player.vel, &numbers(words, 7, 3)),
        );
        far = SimMath::max(
            far,
            (player.fall_from - golden_text::number(&words[13])).abs(),
        );
        count(
            &format!("seat {when} {}", player.seat),
            same,
            far,
            near,
            index,
            tally,
        );
    }

    for prop in &state.props {
        let words = &printed[&format!("prop {when} {}", prop.prop)];
        let same = prop.body as i32 == int(&words[10]) && prop.surface == int(&words[11]);
        let far = SimMath::max(
            farthest(prop.pos, &numbers(words, 4, 3)),
            farthest(prop.vel, &numbers(words, 7, 3)),
        );
        count(
            &format!("prop {when} {}", prop.prop),
            same,
            far,
            near,
            index,
            tally,
        );
    }
}

fn count(what: &str, same: bool, far: f64, near: f64, index: usize, tally: &mut Tally) {
    tally.asked[index] += 1;
    if !same || far > near {
        tally.strays[index] += 1;
        tally.strayed[index].push(format!(
            "{what}{}{far:.3e} off",
            if same { " " } else { " in another state, " }
        ));
        return;
    }

    tally.farthest[index] = SimMath::max(tally.farthest[index], far);
}

fn farthest(actual: Vec3, expected: &[f64]) -> f64 {
    SimMath::max(
        SimMath::max(
            (actual.x - expected[0]).abs(),
            (actual.y - expected[1]).abs(),
        ),
        (actual.z - expected[2]).abs(),
    )
}
