//! The walk graph held to the Godot game's (the C# `WalkGraphGoldenTests`, its
//! `WalkGraphGoldens` printed by tools/godot_goldens/walk_graph.gd, the game's extension off):
//! for every ship of Data/ships, how many zones and portals her decks' graph has and a digest
//! of what is counted or chosen in it — each zone's room, each platform's deck, each portal's
//! zones and ramp; her portals themselves; and three hundred seeded walks, from a point on one
//! platform to the zone of another, with her level and dry and with her main deck a metre
//! under. What is counted or chosen is asserted the same: the zones of both points, whether a
//! way is found, how many portals long and which, the highest zone reached. A portal's ends
//! and the point a walk is steered to, which Godot keeps in 32-bit vectors, and a way's cost,
//! which Godot sums from 32-bit distances, are held to Near.
//!
//! `tests/ours/walk_graph.txt` began as the C# file's lines, moved by `tools/cs_goldens.py`; the bots'
//! answers are ours now (ADR 0059), and `REWRITE_OURS=1` writes it anew.

mod common;

use std::sync::Arc;

use common::deck;
use sim::ai::{WalkGraph, WalkSearch};
use sim::{Basis, Shared, ShipLayout, ShipPose, SimMath, SimRng, Transform3D, Vec3};

/// How near a number Godot worked in 32-bit vectors is held: this share of its size, and of a
/// metre at the least.
const NEAR: f64 = 5e-6;

const SEED: i64 = 12;
const ROUTES: i32 = 300;
const PORTALS_WHOLE: i32 = 500;

fn lines() -> Vec<String> {
    common::ours_lines("walk_graph")
}

fn ships() -> Vec<String> {
    lines()
        .iter()
        .filter_map(|line| {
            let words = deck::words(line);
            (words[0] == "ship").then(|| words[1].to_string())
        })
        .collect()
}

#[test]
fn every_ship_of_the_golden_is_held() {
    assert!(ships().len() > 1);
}

/// One test per ship would be the C#'s; one walks them all, naming the ship that parts.
#[test]
fn walk_graph_is_godots() {
    if common::rewriting_ours() {
        let told: Vec<String> = ships().iter().flat_map(|ship| told(ship)).collect();
        common::write_ours("walk_graph", &(told.join("\n") + "\n"));
        return;
    }

    for ship in ships() {
        walk_graph_is_godots_on(&ship);
    }
}

fn walk_graph_is_godots_on(ship: &str) {
    let told = told(ship);
    let golden: Vec<String> = lines()
        .into_iter()
        .filter(|line| deck::words(line)[1] == ship)
        .collect();
    assert_eq!(told.len(), golden.len(), "{ship}: as many lines");
    for (mine, theirs_line) in told.iter().zip(&golden) {
        let mine_words = deck::words(mine);
        let theirs = deck::words(theirs_line);
        match theirs[0] {
            "ship" => assert_eq!(mine, theirs_line),
            "portal" => {
                same(&mine_words, &theirs, 0, 6, theirs_line);
                near_floats(&mine_words, &theirs, 6, 14, theirs_line);
                deck::near(
                    deck::number(mine_words[14]),
                    deck::number(theirs[14]),
                    NEAR,
                    1.0,
                    theirs_line,
                );
            }
            _ => {
                same(&mine_words, &theirs, 0, 13, theirs_line);
                for pose in 0..2 {
                    let from = 13 + (pose * 8);
                    same(&mine_words, &theirs, from, from + 2, theirs_line);
                    let cost = deck::number(theirs[from + 2]);
                    if cost == f64::INFINITY {
                        assert_eq!(mine_words[from + 2], theirs[from + 2], "{theirs_line}");
                    } else {
                        deck::near(
                            deck::number(mine_words[from + 2]),
                            cost,
                            NEAR,
                            1.0,
                            theirs_line,
                        );
                    }

                    same(&mine_words, &theirs, from + 3, from + 4, theirs_line);
                    near_floats(&mine_words, &theirs, from + 4, from + 7, theirs_line);
                    same(&mine_words, &theirs, from + 7, from + 8, theirs_line);
                }
            }
        }
    }
}

/// What tools/godot_goldens/walk_graph.gd prints of a ship, as this sim answers it.
fn told(ship: &str) -> Vec<String> {
    let mut lines = Vec::new();
    let rules = Arc::new(deck::rules());
    let layout = Arc::new(deck::layout(ship));
    let surfaces = Shared::new(deck::surfaces(&layout));
    let mut graph = WalkGraph::new(Arc::clone(&layout), surfaces.clone(), Arc::clone(&rules));
    let portals = graph.portals().to_vec();
    let mut rooms = 0;
    let mut counted = Vec::new();
    for zone in 0..graph.zone_count() {
        counted.push(format!("z {}", graph.room_of(zone)));
        rooms += if graph.room_of(zone) != WalkGraph::NONE {
            1
        } else {
            0
        };
    }

    for platform in 0..layout.platforms.len() as i32 {
        counted.push(format!("d {}", graph.deck_of(platform)));
    }

    for portal in &portals {
        counted.push(format!(
            "p {} {} {}",
            portal.from_zone, portal.to_zone, portal.ramp
        ));
    }

    lines.push(format!(
        "ship {ship} {} {rooms} {} {}",
        graph.zone_count(),
        portals.len(),
        sha(&counted.join("\n"))
    ));
    let every = SimMath::max_i32(
        1,
        SimMath::ceil_to_int(portals.len() as f64 / PORTALS_WHOLE as f64),
    );
    for index in (0..portals.len()).step_by(every as usize) {
        let portal = &portals[index];
        lines.push(format!(
            "portal {ship} {index} {} {} {} {} {} {} {} {}",
            portal.from_zone,
            portal.to_zone,
            portal.ramp,
            point(portal.entry),
            point(portal.exit),
            float(portal.along.x),
            float(portal.along.y),
            bits(portal.half_width)
        ));
    }

    let level = Arc::new(ShipPose::new(
        0.0,
        0.0,
        0.0,
        Transform3D::new(
            Basis::IDENTITY,
            Vec3::new(0.0, SimMath::round_to_single(layout.freeboard), 0.0),
        ),
    ));
    let awash = Arc::new(ShipPose::new(
        layout.freeboard + 1.0,
        0.0,
        0.0,
        Transform3D::new(Basis::IDENTITY, Vec3::new(0.0, -1.0, 0.0)),
    ));
    let mut rng = SimRng::new(SEED);
    for at in 0..ROUTES {
        let from = spot(&layout, &mut rng);
        let to = spot(&layout, &mut rng);
        let (from_surface, to_surface) = {
            let deck = surfaces.borrow();
            (
                deck.under(from, rules.step_height, sim::Surfaces::NONE),
                deck.under(to, rules.step_height, sim::Surfaces::NONE),
            )
        };
        let start = graph.zone_at(from, from_surface);
        let goal = graph.zone_at(to, to_surface);
        let mut words = format!(
            "route {ship} {at} {} {} {from_surface} {to_surface} {start} {goal}",
            point(from),
            point(to)
        );
        for pose in [&level, &awash] {
            let mut found = graph.search(from, from_surface, pose, false, false, None);
            let through: Vec<i32> = if goal == WalkGraph::NONE {
                Vec::new()
            } else {
                found.way_to(goal)
            };
            let legs = graph.route_in(&mut found, goal);
            assert_eq!(legs.len(), through.len());
            let names: Vec<String> = through.iter().map(|index| index.to_string()).collect();
            let toward = if legs.is_empty() {
                Vec3::ZERO
            } else {
                graph.toward(&legs[0], from, from_surface)
            };
            let reaches = goal != WalkGraph::NONE && found.reaches(goal);
            let cost = if goal != WalkGraph::NONE {
                found.cost_to(goal, f64::INFINITY)
            } else {
                f64::INFINITY
            };
            words.push_str(&format!(
                " {} {} {} {} {} {}",
                if reaches { "1" } else { "0" },
                legs.len(),
                bits(cost),
                &sha(&names.join(","))[..12],
                point(toward),
                graph.highest_in(&mut found, pose)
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

fn same(mine: &[&str], theirs: &[&str], from: usize, to: usize, line: &str) {
    for word in from..to {
        assert_eq!(mine[word], theirs[word], "word {word} of {line}");
    }
}

fn near_floats(mine: &[&str], theirs: &[&str], from: usize, to: usize, line: &str) {
    for word in from..to {
        deck::near(
            deck::single(mine[word]),
            deck::single(theirs[word]),
            NEAR,
            1.0,
            &format!("word {word} of {line}"),
        );
    }
}

fn point(point: Vec3) -> String {
    format!("{} {} {}", float(point.x), float(point.y), float(point.z))
}

fn float(value: f64) -> String {
    format!("{:08x}", (value as f32).to_bits())
}

fn bits(value: f64) -> String {
    common::hex(value)
}

fn sha(text: &str) -> String {
    common::sha256(text.as_bytes())
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

/// The search a bot thinks with stays a value it may send to a worker.
#[test]
fn a_search_and_a_graph_are_send() {
    fn send<T: Send>() {}
    send::<WalkSearch>();
    send::<WalkGraph>();
}
