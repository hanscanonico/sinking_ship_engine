//! Faces, Pieces.Cut and RoomIndex held to what the Godot game answers (the C#
//! `FacesGoldenTests`, its `FacesGoldens` printed by tools/godot_goldens/faces.gd, the game's
//! extension off), on the steamer and the freighter. Her solids are held as Godot's AABBs hold
//! them (Faces.Solid), so every frame's layout is Godot's to the last bit — a digest of its
//! blockers — and at seeded points of each frame the floor under a point, where it lands, its
//! ceiling and its landing's height are too; what holds a body back there is counted the same,
//! its normal and depth, which Godot works in 32-bit vectors, held within Near. The frame a
//! match stands in with her turned square onto each of her axes, and a pose framed there, are
//! exact: such a turn a 32-bit float holds. Her layout cut in two at 1.25 m is Godot's to the
//! last bit, each half's parts and the railings of hers they are by a digest; and the room at
//! seeded points of her is the same, by RoomIndex and by her layout.
//!
//! `tests/golden/faces.txt` is the C# file's lines, made by script, never by hand:
//! `python tools/cs_goldens.py ../sinking_ship_unity/sim/Core.Tests/FacesGoldens.cs faces`.

mod common;

use std::sync::Arc;

use common::deck;
use common::golden_text;
use sim::sinking::piece_structure::PieceStructure;
use sim::sinking::sea_physics::SeaPhysics;
use sim::{
    BrawlRules, Faces, Pieces, Rect2, RoomIndex, ShipLayout, ShipPose, Shared, Surfaces,
    Transform3D, Vec2, Vec3,
};

/// How near a number Godot worked in 32-bit vectors is held.
const NEAR: f64 = 2e-7;

fn int(word: &str) -> i32 {
    word.parse().unwrap_or_else(|_| panic!("an int: {word}"))
}

/// The ships the golden asks about, in the order it first names them.
fn ships(lines: &[String]) -> Vec<String> {
    let mut seen: Vec<String> = Vec::new();
    for line in lines {
        let ship = golden_text::words(line)[1].to_string();
        if !seen.contains(&ship) {
            seen.push(ship);
        }
    }

    seen
}

#[test]
fn her_faces_answer_as_godots() {
    let lines = golden_text::lines("faces");
    let ships = ships(&lines);
    assert!(!ships.is_empty());
    for ship in &ships {
        answers_as_godots(&lines, ship);
    }
}

fn answers_as_godots(lines: &[String], ship: &str) {
    let rules = deck::rules();
    let layout = Arc::new(deck::layout(ship));
    let deck_surfaces = Shared::new(deck::surfaces(&layout));
    let mut faces = Faces::new(
        Arc::clone(&layout),
        deck_surfaces,
        rules.brace_holds_to,
        true,
        None,
        0,
    );
    let rooms = RoomIndex::new(Arc::clone(&layout));
    let mut asked = 0;
    for line in lines {
        let words = golden_text::words(line);
        if words[1] != ship {
            continue;
        }

        asked += 1;
        match words[0] {
            "frame" => {
                let up = int(words[2]);
                let framed = faces.layout(up);
                assert_eq!(
                    faces.surfaces(up, None).borrow().count(),
                    int(words[3]),
                    "{line}"
                );
                assert_eq!(framed.platforms.len() as i32, int(words[4]), "{line}");
                assert_eq!(framed.blockers.len() as i32, int(words[5]), "{line}");
                let mut numbers = Vec::new();
                for blocker in &framed.blockers {
                    add(&mut numbers, blocker.area);
                    numbers.push(blocker.bottom);
                    numbers.push(blocker.top);
                }

                assert_eq!(sha(&numbers), words[6], "{line}");
            }
            "at" => {
                let surfaces = faces.surfaces(int(words[2]), None);
                at(&surfaces.borrow(), &rules, &words, line);
            }
            "lying" => {
                let lying = int(words[2]);
                let pose = Arc::new(ShipPose::new(
                    1.5,
                    0.0,
                    0.0,
                    Transform3D::new(Faces::to_frame(lying), Vec3::new(0.0, 2.5, 0.0)),
                ));
                let up = Faces::up_after(&pose, 0, rules.brace_holds_to);
                assert_eq!(up, int(words[3]), "{line}");
                let seen = faces.framed(&pose, up);
                let point = Vec3::new(3.0, 1.5, -2.25);
                let gravity = seen.ship_gravity(9.5);
                golden_text::same_all(
                    &[
                        seen.world_height(point),
                        seen.slope_deg(),
                        gravity.x,
                        gravity.y,
                        gravity.z,
                    ],
                    &golden_text::numbers(&words, 4, 5),
                    line,
                );
            }
            "cut" => {
                // Held by her_cut_answers_as_godots, once PieceStructure is ported.
            }
            "room" => {
                let point = Vec3::new(
                    golden_text::single(words[2]),
                    golden_text::single(words[3]),
                    golden_text::single(words[4]),
                );
                assert_eq!(
                    rooms.room_at(point, rules.step_height),
                    int(words[5]),
                    "{line}"
                );
                assert_eq!(
                    rooms.room_around(point, rules.step_height),
                    int(words[6]),
                    "{line}"
                );
                assert_eq!(
                    layout.room_at(point, rules.step_height),
                    int(words[7]),
                    "{line}"
                );
            }
            _ => panic!("a line of no kind known: {line}"),
        }
    }

    assert!(asked > 900, "every line of {ship}'s asked");
}

fn at(surfaces: &Surfaces, rules: &BrawlRules, words: &[&str], line: &str) {
    let point = Vec3::new(
        golden_text::single(words[3]),
        golden_text::single(words[4]),
        golden_text::single(words[5]),
    );
    let landing = surfaces.landing(point, Surfaces::NONE);
    assert_eq!(
        surfaces.under(point, rules.step_height, Surfaces::NONE),
        int(words[6]),
        "under: {line}"
    );
    assert_eq!(landing, int(words[7]), "landing: {line}");
    golden_text::same(
        surfaces.ceiling(point, rules.step_height),
        golden_text::number(words[8]),
        &format!("ceiling: {line}"),
    );
    golden_text::same(
        if landing != Surfaces::NONE {
            surfaces.height_at(landing, point)
        } else {
            0.0
        },
        golden_text::number(words[9]),
        &format!("landing's height: {line}"),
    );
    let held = surfaces.obstacle_contacts(
        point,
        rules.body_radius,
        rules.body_height,
        rules.step_height,
        Surfaces::NONE,
        f64::INFINITY,
        -1.0,
        false,
        None,
    );
    assert_eq!(held.len() as i32, int(words[10]), "obstacles: {line}");
    for (index, contact) in held.iter().enumerate() {
        let expected = golden_text::numbers(words, 11 + (index * 3), 3);
        golden_text::near_all(
            &[contact.normal.x, contact.normal.y, contact.depth],
            &expected,
            NEAR,
            1.0,
            &format!("obstacles: {line}"),
        );
    }
}

#[test]
#[ignore = "needs PieceStructure.Cut and SpanOf (P2)"]
fn her_cut_answers_as_godots() {
    let lines = golden_text::lines("faces");
    let sea = SeaPhysics::load_default(&deck::root()).expect("the sea");
    let mut asked = 0;
    for ship in ships(&lines) {
        let layout = Arc::new(deck::layout(&ship));
        for line in &lines {
            let words = golden_text::words(line);
            if words[0] == "cut" && words[1] == ship {
                cut(&layout, &sea, &words, line);
                asked += 1;
            }
        }
    }

    assert_eq!(asked, 4, "every cut asked");
}

fn cut(layout: &Arc<ShipLayout>, sea: &SeaPhysics, words: &[&str], line: &str) {
    let given = golden_text::numbers(words, 3, 5);

    // Her ends Godot keeps in a 32-bit vector and the sim as it works them out
    // (PieceStructure.SpanOf): the cut is asked with Godot's.
    let structure = layout.structure.as_ref().expect("her structure");
    let own = PieceStructure::span_of(structure);
    golden_text::near_all(&[own.x, own.y], &[given[2], given[3]], NEAR, 1.0, line);
    golden_text::same(sea.tear, given[4], line);
    let ends = Vec2::new(given[2], given[3]);
    let span = Vec2::new(given[0], given[1]);
    let mut rails = Vec::new();
    let piece = Pieces::cut(
        layout,
        &PieceStructure::cut(structure, span.x, span.y),
        span,
        ends,
        sea.tear,
        &mut rails,
    );
    assert_eq!(
        [
            piece.platforms.len(),
            piece.ramps.len(),
            piece.blockers.len(),
            piece.railings.len(),
            piece.ladders.len(),
            piece.rooms.len(),
            rails.len(),
        ]
        .map(|count| count as i32),
        [8, 9, 10, 11, 12, 13, 14].map(|at| int(words[at])),
        "{line}"
    );
    let mut numbers = Vec::new();
    for platform in &piece.platforms {
        add(&mut numbers, platform.area);
        numbers.push(platform.height);
    }

    for ramp in &piece.ramps {
        add(&mut numbers, ramp.area);
        numbers.push(ramp.start_height);
        numbers.push(ramp.end_height);
    }

    for blocker in &piece.blockers {
        add(&mut numbers, blocker.area);
    }

    for railing in &piece.railings {
        numbers.extend([
            railing.platform as f64,
            railing.from.x,
            railing.from.y,
            railing.to.x,
            railing.to.y,
        ]);
    }

    for ladder in &piece.ladders {
        numbers.extend([
            ladder.platform as f64,
            ladder.from.x,
            ladder.from.y,
            ladder.to.x,
            ladder.to.y,
        ]);
    }

    for room in &piece.rooms {
        add(&mut numbers, room.area);
    }

    numbers.extend(rails.iter().map(|&rail| rail as f64));
    assert_eq!(sha(&numbers), words[15], "{line}");
}

fn add(numbers: &mut Vec<f64>, area: Rect2) {
    numbers.extend([area.position.x, area.position.y, area.size.x, area.size.y]);
}

/// The SHA-256 of numbers as their little-endian bytes, in lowercase hexadecimal.
fn sha(numbers: &[f64]) -> String {
    let bytes: Vec<u8> = numbers
        .iter()
        .flat_map(|number| number.to_le_bytes())
        .collect();
    common::sha256(&bytes)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}
