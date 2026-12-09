//! TitanicShellTopTests (from the Godot tests/unit/core/test_titanic_shell_top.gd): her side
//! stands to A deck over her house only as far forward as its corners (#582), and no railing along
//! her bridge deck's or her shelter deck's side stands inside her shell (#580, #598).

use crate::common::{deck, sinking};
use crate::text::hundredths;
use sim::sim_math::SimMath;
use sim::sinking::HullSection;
use sim::{Rect2, ShipLayout, ShipPlatform, ShipRailing, Vec2};

const SHIP: &str = "titanic";

/// Her and her sisters, the test-only ships the fixtures'.
const SHIPS: [&str; 3] = [SHIP, "titanic_britannic", "titanic_olympic_1913"];

/// A railing this near her shell at its deck runs along her side.
const ALONG_SIDE: f64 = 1.0;

/// A shell standing this near a railing's line, or past it, closes it in.
const SLACK: f64 = 0.05;

/// Under a deck, its height less this: her shell's breadth there.
const UNDER: f64 = 0.05;

const BRIDGE_DECK: &str = "B deck";
const SHELTER_DECK: &str = "C deck";

/// Her decks, as her generator lays them (tools/gen_titanic.py).
const B_DECK: f64 = 2.75;
const A_DECK: f64 = 5.5;

/// Her house under A deck: its corners, which the 1912 plan rounds in, and its front.
const CORNERS: f64 = 64.875;
const FRONT: f64 = 71.8125;

fn load(ship: &str) -> ShipLayout {
    if ship == SHIP {
        deck::layout(ship)
    } else {
        sinking::fixture_layout(ship)
    }
}

#[test]
fn no_railing_along_her_bridge_decks_side_stands_inside_her_shell() {
    assert_none_railed_inside(BRIDGE_DECK);
}

#[test]
fn no_railing_along_her_shelter_decks_side_stands_inside_her_shell() {
    assert_none_railed_inside(SHELTER_DECK);
}

fn assert_none_railed_inside(deck: &str) {
    for path in SHIPS {
        let layout = load(path);
        let railings: Vec<ShipRailing> = layout
            .railings
            .iter()
            .filter(|railing| layout.platforms[railing.platform as usize].name == deck)
            .cloned()
            .collect();
        assert!(!railings.is_empty(), "{path}");
        let sections = &layout.structure.as_ref().unwrap().sections;
        let found = railed_inside(&layout.platforms, &railings, sections);
        assert!(found.is_empty(), "{path}: {found:#?}");
    }
}

#[test]
fn her_side_stands_to_a_deck_to_her_house_corners_only() {
    let layout = load(SHIP);
    let sections = &layout.structure.as_ref().unwrap().sections;
    for way in [1, -1] {
        let aft = section_at(sections, CORNERS - 0.3).unwrap();
        let fore = section_at(sections, CORNERS + 0.3).unwrap();
        let side = SimMath::abs(aft.shell_at(B_DECK - UNDER, way));
        let aft_a = SimMath::abs(aft.shell_at(A_DECK - UNDER, way));
        assert!(
            (aft_a - side).abs() <= 0.2,
            "aft of her corners: her side ({aft_a}, not {side})"
        );
        for x in [CORNERS + 0.3, (CORNERS + FRONT) * 0.5, FRONT - 0.1] {
            let section = section_at(sections, x).unwrap();
            let house = SimMath::abs(section.shell_at((B_DECK + A_DECK) * 0.5, way));
            let at = format!("forward of her corners at x {}: her house", hundredths(x));
            assert!(house < side - 3.0, "{at}");
            assert!(house > 9.0, "{at}");
        }

        assert!(
            SimMath::abs(fore.shell_at(B_DECK - UNDER, way)) > side - 0.2,
            "under her bridge deck: her side"
        );
    }
}

#[test]
fn a_railing_inside_her_shell_is_found() {
    let deck = ShipPlatform {
        area: Rect2::from_xywh(-5.0, -4.0, 10.0, 8.0),
        height: 0.0,
        ..ShipPlatform::default()
    };
    let mut section = HullSection {
        x: 0.0,
        length: 10.0,
        outline: vec![
            Vec2::new(0.0, -6.0),
            Vec2::new(4.2, -6.0).held(),
            Vec2::new(4.2, 3.0).held(),
            Vec2::new(-4.2, 3.0).held(),
            Vec2::new(-4.2, -6.0).held(),
        ],
    };
    let railing = ShipRailing {
        platform: 0,
        from: Vec2::new(-5.0, 4.0),
        to: Vec2::new(5.0, 4.0),
    };
    let platforms = vec![deck];
    let railings = vec![railing];
    assert_eq!(
        railed_inside(&platforms, &railings, std::slice::from_ref(&section)).len(),
        1,
        "her shell over it"
    );
    section.outline = vec![
        Vec2::new(0.0, -6.0),
        Vec2::new(4.2, -6.0).held(),
        Vec2::new(4.2, 0.0).held(),
        Vec2::new(-4.2, 0.0).held(),
        Vec2::new(-4.2, -6.0).held(),
    ];
    assert_eq!(
        railed_inside(&platforms, &railings, std::slice::from_ref(&section)).len(),
        0,
        "her shell to its deck"
    );
}

/// Each railing along her side — along her, within ALONG_SIDE of her shell at its deck — that
/// her shell stands at or outboard of half way up it, at any section's middle along it.
fn railed_inside(
    platforms: &[ShipPlatform],
    railings: &[ShipRailing],
    sections: &[HullSection],
) -> Vec<String> {
    let half_up = sinking::rules().railing_height * 0.5;
    let mut found = Vec::new();
    for (index, railing) in railings.iter().enumerate() {
        if SimMath::abs(railing.from.y - railing.to.y) > 1e-4 {
            continue;
        }

        let z = railing.from.y;
        let way = if z > 0.0 { 1 } else { -1 };
        let height = platforms[railing.platform as usize].height;
        let x0 = SimMath::min(railing.from.x, railing.to.x);
        let x1 = SimMath::max(railing.from.x, railing.to.x);
        for section in sections {
            if section.x <= x0 || section.x >= x1 {
                continue;
            }

            let side = SimMath::abs(section.shell_at(height - UNDER, way));
            if side.is_nan() || side - SimMath::abs(z) > ALONG_SIDE {
                continue;
            }

            let shell = section.shell_at(height + half_up, way);
            if !shell.is_nan() && SimMath::abs(shell) >= SimMath::abs(z) - SLACK {
                found.push(format!(
                    "railing {index} at z {z:.2}, x {x0:.2} to {x1:.2}, {height:.2} up: her shell to {:.2} at x {:.2}",
                    SimMath::abs(shell),
                    section.x
                ));
                break;
            }
        }
    }

    found
}

fn section_at(sections: &[HullSection], x: f64) -> Option<&HullSection> {
    sections
        .iter()
        .find(|section| SimMath::abs(x - section.x) <= section.length * 0.5)
}
