//! BonusSpotsTests, from the Godot tests/unit/core/test_bonus_spots.gd: every test of it. Bonus
//! spots (#307): where a bonus can come aboard — a point on a floor in a room below her main deck,
//! naming its room, put there by her layout; the bonus plan brings bonuses to them
//! (test_bonus_plan.gd).
//!
//! The C# test also listed a null spot, "ship: a bonus spot is missing": a `Vec<ShipBonusSpot>`
//! cannot hold one, so that line has no case here.

mod common;

use common::{deck, sinking};
use sim::rect2::Rect2;
use sim::ship_bonus_spot::ShipBonusSpot;
use sim::ship_room::ShipRoom;
use sim::{Vec2, Vec3};

#[test]
fn a_layout_with_no_bonus_spots_loads_as_before() {
    let flat = deck::layout("flat_deck");
    assert_eq!(flat.bonus_spots.len(), 0, "the flat deck's file names none");
    assert!(flat.problems(1).is_empty());
}

/// Every ship of the fleet has her bonus spots, written by her generator (#312): one in each room
/// below her main deck, as the layout lint holds, so many of them ship by ship — so a bonus comes
/// aboard whichever ship is picked.
#[test]
fn every_ship_of_the_fleet_has_her_bonus_spots() {
    let ships = [
        ("barque", 5),
        ("ferry", 2),
        ("freighter", 1),
        ("small_titanic", 88),
        ("steamer", 25),
        ("titanic", 1603),
        ("trawler", 8),
        ("tug", 2),
    ];
    let fleet = sinking::fleet();
    for (ship, spots) in ships {
        let layout = fleet
            .layout(ship)
            .expect("the fleet's data")
            .expect("a ship of the fleet");
        assert_eq!(layout.bonus_spots.len(), spots, "{ship}");
    }
}

/// A spot names its room by its index among hers, as a railing names its platform: one that is
/// not hers, or none at all, is a problem.
#[test]
fn a_bonus_spot_names_one_of_her_rooms() {
    let mut layout = deck::layout("flat_deck");
    layout.rooms = vec![ShipRoom {
        name: "hold".into(),
        area: Rect2::new(Vec2::new(-4.0, -3.0), Vec2::new(8.0, 6.0)),
        floor_height: -2.0,
        ..ShipRoom::default()
    }];
    layout.bonus_spots = [0, 1, -1]
        .into_iter()
        .map(|room| ShipBonusSpot {
            point: Vec3::new(0.0, -2.0, 0.0),
            room,
        })
        .collect();
    assert_eq!(
        layout.problems(1),
        vec![
            "ship: a bonus spot names room 1".to_string(),
            "ship: a bonus spot names room -1".to_string(),
        ]
    );
}
