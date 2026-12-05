//! Surfaces held to what the Godot game answers (the C# `SurfacesGoldenTests`, its
//! `SurfacesGoldens` printed by tools/godot_goldens/surfaces.gd, the game's extension off): a
//! thousand seeded points over each ship, each with a second a short walk off. Every point is
//! the very 32-bit floats Godot's Vector3 held. What is counted or chosen — the floor under a
//! point, where it lands, whether a walk is blocked, railed, drops or is seen along, how many
//! things hold a body back and which railing each is — is asserted the same; a height or a
//! ceiling, which Godot works in 64-bit scalars from the same data, to the last bit. A
//! contact's normal and depth and a clear stretch's ends Godot works in 32-bit vectors where
//! the sim keeps 64 bits: those are held to Near.
//!
//! `tests/golden/surfaces.txt` is the C# file's lines, made by script, never by hand:
//! `sed -n 's/^ *"\(.*\)",$/\1/p' SurfacesGoldens.cs > surfaces.txt`.

mod common;

use std::sync::Arc;

use common::deck;
use sim::surfaces::Contact;
use sim::{Basis, BrawlRules, ShipPose, SimMath, Surfaces, Transform3D, Vec2, Vec3};

/// How near a number Godot worked in 32-bit vectors is held: this share of its size, and of a
/// metre at the least.
const NEAR: f64 = 2e-7;

fn lines() -> Vec<String> {
    let path = common::manifest_dir().join("tests/golden/surfaces.txt");
    std::fs::read_to_string(&path)
        .unwrap_or_else(|error| panic!("{}: {error}", path.display()))
        .lines()
        .map(str::to_string)
        .collect()
}

fn int(word: &str) -> i32 {
    word.parse().unwrap_or_else(|_| panic!("an int: {word}"))
}

#[test]
fn surfaces_answer_as_godots() {
    let lines = lines();
    let ships: Vec<String> = lines
        .iter()
        .filter_map(|line| {
            let words = deck::words(line);
            (words[0] == "ship").then(|| words[1].to_string())
        })
        .collect();
    assert!(!ships.is_empty());
    for ship in &ships {
        answers_as_godots(&lines, ship);
    }
}

fn answers_as_godots(lines: &[String], ship: &str) {
    let rules = deck::rules();
    let layout = Arc::new(deck::layout(ship));
    let surfaces = deck::surfaces(&layout);
    let pose = ShipPose::new(
        0.0,
        0.0,
        0.0,
        Transform3D::new(
            Basis::IDENTITY,
            Vec3::new(0.0, SimMath::round_to_single(layout.freeboard), 0.0),
        ),
    );
    let mut asked = 0;
    for line in lines {
        let words = deck::words(line);
        if words[0] == "rules" {
            deck::same_all(
                &[
                    rules.body_radius,
                    rules.body_height,
                    rules.step_height,
                    rules.railing_height,
                    rules.crawl_height,
                ],
                &deck::numbers(&words, 1, 5),
                line,
            );
            continue;
        }

        if words[1] != ship {
            continue;
        }

        match words[0] {
            "ship" => {
                assert_eq!(surfaces.count(), int(words[2]), "{line}");
                assert_eq!(surfaces.platform_count(), int(words[3]), "{line}");
            }
            "surface" => {
                let surface = int(words[2]);
                assert_eq!(surfaces.is_ramp(surface), words[3] == "1", "{line}");
                assert_eq!(surfaces.footing(surface), int(words[4]), "{line}");
                if surfaces.is_ramp(surface) {
                    let joins: Vec<String> = surfaces
                        .joins(surface)
                        .iter()
                        .map(|joined| joined.to_string())
                        .collect();
                    assert_eq!(joins.join(","), words[5], "{line}");
                }
            }
            "point" => {
                point(&surfaces, &pose, &rules, &words, line);
                asked += 1;
            }
            _ => {}
        }
    }

    assert_eq!(asked, 1000, "every point of {ship}'s asked");
}

fn point(surfaces: &Surfaces, pose: &ShipPose, rules: &BrawlRules, words: &[&str], line: &str) {
    let at = int(words[2]);
    let from = Vec3::new(
        deck::single(words[3]),
        deck::single(words[4]),
        deck::single(words[5]),
    );
    let to = Vec3::new(
        deck::single(words[6]),
        deck::single(words[7]),
        deck::single(words[8]),
    );
    let radius = rules.body_radius;
    let tall = rules.body_height;
    let step = rules.step_height;
    let under = surfaces.under(from, step, Surfaces::NONE);
    let landing = surfaces.landing(from, Surfaces::NONE);
    assert_eq!(under, int(words[9]), "under: {line}");
    assert_eq!(landing, int(words[10]), "landing: {line}");
    deck::same(
        surfaces.ceiling(from, step),
        deck::number(words[11]),
        &format!("ceiling: {line}"),
    );
    deck::same(
        if under != Surfaces::NONE {
            surfaces.height_at(under, from)
        } else {
            0.0
        },
        deck::number(words[12]),
        &format!("height: {line}"),
    );
    deck::same(
        if landing != Surfaces::NONE {
            surfaces.height_at(landing, from)
        } else {
            0.0
        },
        deck::number(words[13]),
        &format!("landing's height: {line}"),
    );
    assert_eq!(
        surfaces.blocked(from, to, tall, step),
        words[14] == "1",
        "blocked: {line}"
    );
    assert_eq!(
        surfaces.drops(from, to, step),
        words[15] == "1",
        "drops: {line}"
    );
    assert_eq!(
        surfaces.railed(from, to, under, rules),
        words[16] == "1",
        "railed: {line}"
    );
    assert_eq!(
        surfaces.line_of_sight(from, to, pose),
        words[17] == "1",
        "seen: {line}"
    );
    let mut next = 18;
    let came = Vec2::new(to.x, to.z);
    let held = if at % 4 == 1 {
        surfaces.obstacle_contacts(
            from,
            radius,
            tall,
            step,
            Surfaces::NONE,
            rules.crawl_height,
            radius,
            false,
            None,
        )
    } else {
        surfaces.obstacle_contacts(
            from,
            radius,
            tall,
            step,
            Surfaces::NONE,
            f64::INFINITY,
            -1.0,
            at % 4 == 2,
            None,
        )
    };
    next = contacts(&held, words, next, &format!("obstacles: {line}"));
    let mut rails = Vec::new();
    if under != Surfaces::NONE {
        rails = surfaces.rail_contacts(
            from,
            radius,
            under,
            step,
            rules.railing_height,
            if at % 2 == 0 { None } else { Some(came) },
            None,
        );
    }

    next = contacts(&rails, words, next, &format!("railings: {line}"));
    next = contacts(
        &surfaces.airborne_rail_contacts(from, came, radius, tall, rules.railing_height, None),
        words,
        next,
        &format!("in the air: {line}"),
    );
    let stretches = surfaces.clear_stretches(from, to, tall, step);
    assert_eq!(
        stretches.len() as i32,
        int(words[next]),
        "clear stretches: {line}"
    );
    next += 1;
    for stretch in &stretches {
        let what = format!("clear stretches: {line}");
        deck::near(stretch.x, deck::number(words[next]), NEAR, 1.0, &what);
        deck::near(stretch.y, deck::number(words[next + 1]), NEAR, 1.0, &what);
        next += 2;
    }

    assert_eq!(next, words.len(), "{line}");
}

/// Some contacts against a line's from a word on: the word after them.
fn contacts(contacts: &[Contact], words: &[&str], from: usize, what: &str) -> usize {
    assert_eq!(contacts.len() as i32, int(words[from]), "{what}");
    let mut next = from + 1;
    for contact in contacts {
        deck::near(contact.normal.x, deck::number(words[next]), NEAR, 1.0, what);
        deck::near(
            contact.normal.y,
            deck::number(words[next + 1]),
            NEAR,
            1.0,
            what,
        );
        deck::near(
            contact.depth,
            deck::number(words[next + 2]),
            NEAR,
            1.0,
            what,
        );
        assert_eq!(contact.railing, int(words[next + 3]), "{what}");
        assert_eq!(contact.prop, int(words[next + 4]), "{what}");
        next += 5;
    }

    next
}
