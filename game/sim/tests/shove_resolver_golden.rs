//! ShoveResolver held to what the Godot game answers (the C# `ShoveResolverGoldenTests`, its
//! `ShoveResolverGoldens` printed by tools/godot_goldens/shove_resolver.gd): crowds of bodies
//! on each ship, each seat's shove bent by Autoaim and all of them resolved at once. Who hits
//! whom is asserted the same; a bent facing, which Godot works in 32-bit vectors, to Near.
//!
//! `tests/golden/shove_resolver.txt` is the C# file's lines, made by script, never by hand:
//! `sed -n 's/^ *"\(.*\)",$/\1/p' ShoveResolverGoldens.cs > shove_resolver.txt`.

mod common;

use common::deck;
use sim::shove_resolver::{Attempt, Candidate};
use sim::{InputFrame, ShoveResolver, SimMath, Vec2, Vec3};

/// How near a bent facing is held to Godot's, in radians.
const NEAR: f64 = 5e-7;

fn int(word: &str) -> i32 {
    word.parse().unwrap_or_else(|_| panic!("an int: {word}"))
}

fn lines() -> Vec<String> {
    let path = common::manifest_dir().join("tests/golden/shove_resolver.txt");
    std::fs::read_to_string(&path)
        .unwrap_or_else(|error| panic!("{}: {error}", path.display()))
        .lines()
        .map(str::to_string)
        .collect()
}

#[test]
fn shoves_land_as_godots() {
    let lines = lines();
    let mut ships: Vec<String> = Vec::new();
    for line in &lines {
        let ship = deck::words(line)[1].to_string();
        if !ships.contains(&ship) {
            ships.push(ship);
        }
    }

    assert!(!ships.is_empty());
    for ship in &ships {
        shoves_land(&lines, ship);
    }
}

fn shoves_land(lines: &[String], ship: &str) {
    let rules = deck::rules();
    let layout = std::sync::Arc::new(deck::layout(ship));
    let surfaces = deck::surfaces(&layout);
    let mut candidates: Vec<Candidate> = Vec::new();
    let mut yaws: Vec<i32> = Vec::new();
    let mut bends: Vec<f64> = Vec::new();
    let mut crowds = 0;
    let mut hit_count = 0;
    for line in lines {
        let words = deck::words(line);
        if words[1] != ship {
            continue;
        }

        if words[0] == "body" {
            let point = deck::numbers(&words, 4, 3);
            candidates.push(Candidate::new(
                int(words[3]),
                Vec3::new(point[0], point[1], point[2]),
                rules.body_radius,
                deck::number(words[7]),
            ));
            yaws.push(int(words[8]));
            bends.push(deck::number(words[9]));
            continue;
        }

        let mut attempts = Vec::new();
        for (seat, shover) in candidates.iter().enumerate() {
            let facing = InputFrame::yaw_angle(yaws[seat]);
            let bent = ShoveResolver::autoaim(
                shover,
                facing,
                &candidates,
                rules.shove_reach,
                rules.autoaim_cone_deg,
                &surfaces,
                rules.step_height,
            );
            if bends[seat] == facing {
                assert_eq!(bent, facing, "{line}: seat {seat} keeps its facing");
            } else {
                assert_ne!(bent, facing, "{line}: seat {seat} is bent");
                let mut off = SimMath::abs(bends[seat] - bent);
                off = SimMath::min(off, SimMath::TAU - off);
                assert!(off <= NEAR, "{line}: seat {seat} is bent as Godot's");
            }

            attempts.push(Attempt::new(
                seat as i32,
                shover.pos,
                shover.radius,
                Vec2::from_angle(bent),
            ));
        }

        let hits = ShoveResolver::resolve(
            &attempts,
            &candidates,
            rules.shove_reach,
            rules.shove_cone_deg,
            &surfaces,
            rules.step_height,
        );
        let told: Vec<String> = hits
            .iter()
            .map(|hit| format!("{}>{}", hit.shover, hit.target))
            .collect();
        let expected = if words.len() > 3 { words[3] } else { "" };
        assert_eq!(told.join(","), expected, "{line}");
        hit_count += hits.len();
        crowds += 1;
        candidates.clear();
        yaws.clear();
        bends.clear();
    }

    assert_eq!(crowds, 250, "every crowd Godot printed on {ship}");
    assert!(
        hit_count > 300,
        "the crowds on {ship} are close enough to hit"
    );
}
