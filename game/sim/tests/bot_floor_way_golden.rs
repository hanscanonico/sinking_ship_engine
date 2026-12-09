//! The bots' ways round over the floor held to the Godot game's (the C# `BotFloorWayGoldenTests`,
//! its `BotFloorWayGoldens` printed by tools/godot_goldens/floor_way.gd, the game's extension
//! off): on three ships, two hundred and fifty seeded walks each, from a point on a platform to
//! a point within five metres of it — the floor under the first, the way the search finds over
//! its squares, over the finer ones and as far as it gets, square for square, and the point a
//! bot with no leg is walked to from there. Of two ways as long the search takes the one its
//! costs put first, and Godot sums those from 32-bit distances (BotFloorWay.Find).
//!
//! `tests/ours/bot_floor_way.txt` began as the C# file's lines, moved by `tools/cs_goldens.py`; the bots'
//! answers are ours now (ADR 0059), and `REWRITE_OURS=1` writes it anew.

mod common;

use std::sync::Arc;

use common::deck;
use sim::ai::{BotFloorWay, WalkGraph};
use sim::{Shared, ShipLayout, SimRng, Surfaces, Vec3};

const SEED: i64 = 21;
const WAYS: i32 = 250;
const REACH: f64 = 5.0;
const TRIES: i32 = 8;

/// How near the point walked to, which Godot keeps in a 32-bit vector, is held, in metres.
const NEAR: f64 = 5e-6;

fn lines() -> Vec<String> {
    common::ours_lines("bot_floor_way")
}

fn ships() -> Vec<String> {
    let mut seen: Vec<String> = Vec::new();
    for line in lines() {
        let ship = deck::words(&line)[1].to_string();
        if !seen.contains(&ship) {
            seen.push(ship);
        }
    }

    seen
}

#[test]
fn every_ship_of_the_golden_is_held() {
    assert_eq!(ships().len(), 3);
}

/// One test per ship would be the C#'s; one walks them all, naming the ship that parts.
#[test]
fn floor_ways_are_godots() {
    if common::rewriting_ours() {
        let told: Vec<String> = ships().iter().flat_map(|ship| told(ship)).collect();
        common::write_ours("bot_floor_way", &(told.join("\n") + "\n"));
        return;
    }

    for ship in ships() {
        floor_ways_are_godots_on(&ship);
    }
}

fn floor_ways_are_godots_on(ship: &str) {
    let told = told(ship);
    let golden: Vec<String> = lines()
        .into_iter()
        .filter(|line| deck::words(line)[1] == ship)
        .collect();
    assert_eq!(told.len(), golden.len(), "{ship}: as many lines");
    for (mine_line, theirs_line) in told.iter().zip(&golden) {
        let mine = deck::words(mine_line);
        let theirs = deck::words(theirs_line);
        assert_eq!(mine.len(), theirs.len(), "{theirs_line}");
        let exact = theirs.len().min(16);
        for word in 0..exact {
            assert_eq!(mine[word], theirs[word], "word {word} of {theirs_line}");
        }

        for word in exact..theirs.len() {
            let (a, b) = (deck::single(mine[word]), deck::single(theirs[word]));
            assert!(
                (a - b).abs() <= NEAR,
                "word {word} of {theirs_line}: {a} against {b}"
            );
        }
    }
}

/// What tools/godot_goldens/floor_way.gd prints of a ship, as this sim answers it.
fn told(ship: &str) -> Vec<String> {
    let mut lines = Vec::new();
    let rules = Arc::new(deck::rules());
    let layout = Arc::new(deck::layout(ship));
    let surfaces = Shared::new(deck::surfaces(&layout));
    let graph = Shared::new(WalkGraph::new(
        Arc::clone(&layout),
        surfaces.clone(),
        Arc::clone(&rules),
    ));
    let under = |point: Vec3| {
        surfaces
            .borrow()
            .under(point, rules.step_height, Surfaces::NONE)
    };
    let mut rng = SimRng::new(SEED);
    let span = (REACH * 32.0) as i32;
    for at in 0..WAYS {
        let from = spot(&layout, &mut rng);
        let mut to = from;
        for _ in 0..TRIES {
            let x = from.x + (rng.randi_range(-span, span) as f64 / 32.0);
            let z = from.z + (rng.randi_range(-span, span) as f64 / 32.0);
            to = Vec3::new(x, from.y, z).held();
            if under(to) != Surfaces::NONE {
                break;
            }
        }

        let surface = under(from);
        let mut words = format!("way {ship} {at} {} {} {surface}", point(from), point(to));
        if surface != Surfaces::NONE {
            let mut way = BotFloorWay::new(graph.clone(), Arc::clone(&rules), 1);
            let keep = [surface];
            for (fine, short_by) in [(false, 0.0), (true, 0.0), (false, BotFloorWay::LOOK)] {
                let found = way.find(from, to, &keep, fine, short_by);
                let told: Vec<String> = found
                    .iter()
                    .map(|point| format!("{} {}", float(point.x), float(point.z)))
                    .collect();
                words.push_str(&format!(
                    " {} {}",
                    found.len(),
                    &sha(&told.join("\n"))[..12]
                ));
            }

            let mut fresh = BotFloorWay::new(graph.clone(), Arc::clone(&rules), 1);
            words.push_str(&format!(
                " {}",
                point(fresh.toward(from, surface, None, to))
            ));
        }

        lines.push(words);
    }

    lines
}

/// A point on one of a layout's platforms, at its height, on a grid of 1/32 m, as a Vector3 holds it.
fn spot(layout: &ShipLayout, rng: &mut SimRng) -> Vec3 {
    let platform =
        &layout.platforms[rng.randi_range(0, layout.platforms.len() as i32 - 1) as usize];
    let x = platform.area.position.x
        + (rng.randi_range(0, (platform.area.size.x * 32.0) as i32) as f64 / 32.0);
    let z = platform.area.position.y
        + (rng.randi_range(0, (platform.area.size.y * 32.0) as i32) as f64 / 32.0);
    Vec3::new(x, platform.height, z).held()
}

fn point(point: Vec3) -> String {
    format!("{} {} {}", float(point.x), float(point.y), float(point.z))
}

/// The 32 bits of a number as a vector of Godot's holds it.
fn float(value: f64) -> String {
    format!("{:08x}", (value as f32).to_bits())
}

fn sha(text: &str) -> String {
    common::sha256(text.as_bytes())
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

/// The way round a bot thinks with stays a value it may send to a worker.
#[test]
fn a_floor_way_is_send() {
    fn send<T: Send>() {}
    send::<BotFloorWay>();
}
