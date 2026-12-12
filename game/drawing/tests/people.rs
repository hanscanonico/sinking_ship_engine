//! The people drawn (Unity's FigureTests, ChargeTests and PosePartsTests, the parts that need no
//! engine): every seat dressed in what its figure has, read from the assets' manifest; each
//! seat's entry naming its move; a charge's glow and sparks; a whole hull.

use drawing::charge_look;
use drawing::figure_look::{self, FigureLook};
use drawing::figure_move::FigureMove;
use drawing::figure_moves;
use drawing::pose_parts;
use sim::player_state::{PlayerAction, PlayerBody, PlayerState};
use sim::ship_pose::ShipPose;
use sim::transform3d::Transform3D;
use sim::vec3::Vec3;
use std::collections::{BTreeSet, HashSet};

/// The meshes of each figure, by its name: what the manifest says its file holds.
fn meshes(figure: usize) -> BTreeSet<String> {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/manifest.json");
    let text = std::fs::read_to_string(path).expect("the assets' manifest");
    let manifest: serde_json::Value = serde_json::from_str(&text).expect("its JSON");
    let name = figure_look::FIGURES[figure];
    manifest["figures"][name]["meshes"]
        .as_array()
        .unwrap_or_else(|| panic!("no figure {name} in the manifest"))
        .iter()
        .map(|mesh| mesh["node"].as_str().expect("a node").to_owned())
        .collect()
}

fn worn(look: &FigureLook, meshes: &BTreeSet<String>) -> BTreeSet<String> {
    meshes
        .iter()
        .filter(|mesh| !mesh.ends_with(figure_look::FAR) && look.wears(mesh))
        .cloned()
        .collect()
}

#[test]
fn every_man_is_buttoned_to_the_throat() {
    let (mut vests, mut braces, mut bowlers) = (0, 0, 0);
    for seat in 0..figure_look::ROUND {
        let look = FigureLook::new(seat);
        let worn = worn(&look, &meshes(look.figure));
        if look.is_woman {
            for collar in [
                "HandBand",
                "SuitCollar",
                "JacketCollar",
                "SuitTie",
                figure_look::BOWLER,
            ] {
                assert!(
                    !worn.contains(collar),
                    "seat {seat}: a woman in a man's collar"
                );
            }

            continue;
        }

        let outfit = look.outfit;
        assert!(
            worn.contains(&format!("{outfit}Front")),
            "seat {seat}: open at the neck"
        );
        let collar = if outfit == "Hand" { "Band" } else { "Collar" };
        assert!(
            worn.contains(&format!("{outfit}{collar}")),
            "seat {seat}: no collar"
        );
        if outfit == "Hand" {
            assert!(
                look.waistcoat ^ look.braces,
                "seat {seat}: a waistcoat or braces"
            );
            assert_eq!(
                worn.contains("HandWaistcoat"),
                look.waistcoat,
                "seat {seat}"
            );
            assert_eq!(worn.contains("HandVested"), look.waistcoat, "seat {seat}");
            assert_eq!(
                worn.contains("Hand"),
                !look.waistcoat,
                "seat {seat}: two shirts"
            );
            assert_eq!(worn.contains("Braces"), look.braces, "seat {seat}");
            vests += i32::from(look.waistcoat);
            braces += i32::from(look.braces);
        } else {
            assert!(
                worn.contains(&format!("{outfit}Tie")),
                "seat {seat}: no tie"
            );
            assert!(
                worn.contains(&format!("{outfit}Waistcoat")),
                "seat {seat}: no waistcoat"
            );
            assert_eq!(
                worn.contains("JacketCuffs"),
                outfit == "Jacket",
                "seat {seat}"
            );
        }

        assert_eq!(
            worn.contains(figure_look::BOWLER),
            look.cap && outfit == "Suit",
            "seat {seat}"
        );
        assert_eq!(
            worn.contains("Cap"),
            look.cap && outfit != "Suit",
            "seat {seat}"
        );
        bowlers += i32::from(worn.contains(figure_look::BOWLER));
    }

    assert!(vests > 0, "no hand in a waistcoat");
    assert!(braces > 0, "no hand in braces");
    assert!(bowlers > 0, "no bowler");
}

#[test]
fn every_seat_wears_what_its_figure_has() {
    let mut seen = HashSet::new();
    for seat in 0..figure_look::ROUND {
        let look = FigureLook::new(seat);
        let again = FigureLook::new(seat + figure_look::ROUND);
        assert!(
            again.figure == look.figure && again.outfit == look.outfit && again.skin == look.skin,
            "seat {seat} is another person a round on"
        );
        let meshes = meshes(look.figure);
        assert!(meshes.contains(look.outfit), "seat {seat}");
        assert!(meshes.contains(look.feet), "seat {seat}");
        let hair = if look.cap {
            format!("{}{}", look.hair_style, figure_look::CAPPED)
        } else {
            look.hair_style.to_owned()
        };
        assert!(
            look.hair_style == figure_look::BALD || meshes.contains(&hair),
            "seat {seat}'s hair"
        );
        let worn = worn(&look, &meshes).len();
        assert!((4..=10).contains(&worn), "seat {seat} wears {worn} meshes");
        assert_eq!(
            look.is_woman,
            look.outfit == figure_look::BLOUSE && meshes.contains(figure_look::SKIRT),
            "seat {seat}"
        );
        let skins = if look.is_woman { 3..=5 } else { 0..=2 };
        assert!(skins.contains(&look.skin), "seat {seat}'s skin");
        assert!(look.height <= 1.0, "nobody is taller than the sim's body");
        let heights = if look.is_woman {
            0.92..=0.96
        } else {
            0.96..=1.0
        };
        assert!(heights.contains(&look.height), "seat {seat}'s height");
        assert!(
            seen.insert(format!(
                "{}{}{:?}{}{}",
                look.figure, look.outfit, look.upper, look.cap, look.skin
            )),
            "two seats look the same: {seat}"
        );
    }

    for first in 0..=(figure_look::ROUND - 8) {
        let figures: Vec<usize> = (first..first + 8)
            .map(|seat| FigureLook::new(seat).figure)
            .collect();
        let women = figures
            .iter()
            .filter(|figure| figure_look::woman_of(**figure))
            .count();
        assert!((2..=3).contains(&women), "women of seats {first} on");
        assert!(
            figures.contains(&figure_look::STOUT),
            "a heavy man of seats {first} on"
        );
        assert!(
            figures.contains(&figure_look::SLIGHT),
            "a slight man of seats {first} on"
        );
    }

    let builds: HashSet<usize> = (0..figure_look::ROUND)
        .map(|seat| FigureLook::new(seat).figure)
        .collect();
    assert_eq!(
        builds.len(),
        figure_look::FIGURES.len(),
        "a build no seat is drawn as"
    );
}

#[test]
fn no_two_seats_of_a_build_have_one_face() {
    let mut seen = HashSet::new();
    for seat in 0..figure_look::ROUND {
        let look = FigureLook::new(seat);
        let mut face = format!("{}{}", look.figure, look.hair_style);
        for group in figure_look::FACES {
            for shape in group {
                if look.face(shape) > 0.0 {
                    face += shape;
                }
            }
        }

        assert!(
            seen.insert(face.clone()),
            "seat {seat} has the face of another of its build: {face}"
        );
    }
}

#[test]
fn every_move_has_a_clip() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/manifest.json");
    let manifest: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(path).expect("the manifest")).expect("JSON");
    for name in figure_look::FIGURES {
        let clips: HashSet<&str> = manifest["figures"][name]["animations"]
            .as_array()
            .expect("its clips")
            .iter()
            .map(|clip| clip["name"].as_str().expect("a name"))
            .collect();
        for figure_move in FigureMove::ALL {
            assert!(
                clips.contains(figure_move.name()),
                "{name} has no {}",
                figure_move.name()
            );
        }
    }
}

#[test]
fn a_seats_entry_names_its_move() {
    let mut seat = PlayerState::new(3);
    assert_eq!(
        figure_moves::of(&seat.to_dict(), 0.0, false),
        FigureMove::Idle
    );
    assert_eq!(
        figure_moves::of(&seat.to_dict(), 0.0, true),
        FigureMove::Crawl
    );
    seat.bracing = true;
    assert_eq!(
        figure_moves::of(&seat.to_dict(), 0.0, false),
        FigureMove::Brace
    );
    seat.action = PlayerAction::Windup;
    assert_eq!(
        figure_moves::of(&seat.to_dict(), 0.0, false),
        FigureMove::Windup
    );
    seat.action = PlayerAction::Charge;
    assert_eq!(
        figure_moves::of(&seat.to_dict(), 0.0, false),
        FigureMove::Windup
    );
    seat.action = PlayerAction::Active;
    assert_eq!(
        figure_moves::of(&seat.to_dict(), 0.0, false),
        FigureMove::Shove
    );
    seat.stagger_ticks = 5;
    assert_eq!(
        figure_moves::of(&seat.to_dict(), 3.0, false),
        FigureMove::Stagger
    );
    seat.body = PlayerBody::Airborne;
    seat.jumped = true;
    seat.vel = Vec3::new(0.0, 2.0, 0.0);
    assert_eq!(
        figure_moves::of(&seat.to_dict(), 0.0, false),
        FigureMove::Jump
    );
    seat.vel = Vec3::new(0.0, -2.0, 0.0);
    assert_eq!(
        figure_moves::of(&seat.to_dict(), 0.0, false),
        FigureMove::Fall
    );
    seat.body = PlayerBody::Swimming;
    assert_eq!(
        figure_moves::of(&seat.to_dict(), 0.0, true),
        FigureMove::Tread
    );
    assert_eq!(
        figure_moves::of(&seat.to_dict(), 2.0, false),
        FigureMove::Swim
    );
    seat.climb_left = 4;
    assert_eq!(
        figure_moves::of(&seat.to_dict(), 2.0, false),
        FigureMove::Climb
    );
}

#[test]
fn a_charge_fills_from_the_threshold_to_full() {
    let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../../data");
    let rules = sim::brawl_rules::BrawlRules::load_default(root).expect("the rules");
    let from = sim::ticks::Ticks::from_seconds(rules.charge_threshold);
    let full = sim::ticks::Ticks::from_seconds(rules.charge_full);
    assert_eq!(charge_look::filled_ticks(0.0, from, full), 0.0);
    assert_eq!(charge_look::filled_ticks(from as f64, from, full), 0.0);
    assert!((charge_look::filled_ticks((from + full) as f64 / 2.0, from, full) - 0.5).abs() < 0.05);
    assert_eq!(charge_look::filled_ticks(full as f64, from, full), 1.0);
    assert_eq!(
        charge_look::filled_ticks((full + 9) as f64, from, full),
        1.0
    );
}

#[test]
fn the_hands_glow_as_a_shove_comes_and_cool_after() {
    assert_eq!(charge_look::glow(PlayerAction::Idle, 0.0), 0.0);
    assert_eq!(
        charge_look::glow(PlayerAction::Windup, 0.3),
        charge_look::WINDUP_GLOW
    );
    let (mut least, mut most) = (1.0f32, 0.0f32);
    for step in 0..100 {
        let glow = charge_look::glow(PlayerAction::Charge, step as f32 * 0.01);
        least = least.min(glow);
        most = most.max(glow);
    }

    assert!(
        least >= charge_look::WINDUP_GLOW - 1e-4,
        "a charge glows no less than a wind-up"
    );
    assert!(
        most > least + (charge_look::CHARGE_GLOW * 0.9),
        "a charge throbs"
    );
    assert_eq!(charge_look::glow(PlayerAction::Active, 0.0), 1.0);
    assert_eq!(charge_look::glow(PlayerAction::Recovery, 0.0), 1.0);
    assert!(
        (charge_look::glow(PlayerAction::Recovery, charge_look::FLASH_FADE * 0.5) - 0.5).abs()
            < 1e-4
    );
    assert_eq!(
        charge_look::glow(PlayerAction::Recovery, charge_look::FLASH_FADE),
        0.0
    );
}

#[test]
fn sparks_and_lines_only_with_a_charge() {
    assert!(!charge_look::sparks(PlayerAction::Windup, 0));
    assert!(charge_look::sparks(PlayerAction::Charge, 7));
    assert!(
        !charge_look::sparks(PlayerAction::Active, 0),
        "a plain shove lands without sparks"
    );
    assert!(
        charge_look::sparks(PlayerAction::Active, 12),
        "a charged one with"
    );
    assert!(!charge_look::sparks(PlayerAction::Recovery, 12));
    assert_eq!(charge_look::moving(PlayerAction::Charge, 1.0, 2.0), 0.5);
    assert_eq!(charge_look::moving(PlayerAction::Charge, 5.0, 2.0), 1.0);
    assert_eq!(charge_look::moving(PlayerAction::Idle, 1.0, 2.0), 0.0);
}

#[test]
fn a_seat_wears_a_band_every_kind_with_its_copies() {
    use charge_look::Band;
    assert!(charge_look::bands([]).is_empty());
    assert_eq!(
        charge_look::bands([2, 2, 0]),
        vec![Band { kind: 2, copies: 2 }, Band { kind: 0, copies: 1 }]
    );
    let kinds: Vec<i32> = charge_look::bands([4, 1, 3, 0, 2, 10, 4])
        .iter()
        .map(|band| band.kind)
        .collect();
    assert_eq!(kinds, [4, 1, 3, 0, 2, 10], "every kind, no three at most");
    assert_eq!(Band { kind: 0, copies: 1 }.depth(), 1.0);
    assert_eq!(Band { kind: 0, copies: 3 }.depth(), 2.0);
    assert_eq!(
        Band {
            kind: 0,
            copies: 40
        }
        .depth(),
        charge_look::MOST_DEEPER
    );
}

fn pose() -> ShipPose {
    ShipPose::new(0.0, 0.0, 0.0, Transform3D::IDENTITY)
}

#[test]
fn a_hull_that_never_breaks_is_whole() {
    assert!(pose_parts::whole(&pose()));
}

#[test]
fn a_hull_that_will_break_is_whole_until_it_parts() {
    let mut whole = pose();
    whole.pieces = vec![
        std::sync::Arc::new(pose()),
        std::sync::Arc::new(pose()),
        std::sync::Arc::new(pose()),
    ];
    assert!(pose_parts::whole(&whole), "before she parts");
    whole.standing = vec![1, 2];
    assert!(!pose_parts::whole(&whole), "once she has");
}
