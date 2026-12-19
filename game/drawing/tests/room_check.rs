//! Her rooms checked for sense (ADR 0148).

use crate::common;

use drawing::room_check::{self, Finding, Rule};
use sim::brawl_rules::BrawlRules;
use sim::rect2::Rect2;
use sim::ship_blocker::{BlockerShape, ShipBlocker};
use sim::ship_layout::ShipLayout;
use sim::ship_prop::ShipProp;
use sim::ship_room::ShipRoom;
use sim::vec3::Vec3;
use sim::IndexRules;
use std::sync::Arc;

fn rules() -> BrawlRules {
    BrawlRules::load_default(&common::data_root()).expect("brawl rules")
}

fn grid() -> Arc<IndexRules> {
    Arc::new(IndexRules::load_default(&common::data_root()).expect("the grid"))
}

fn room_named(layout: &ShipLayout, name: &str) -> usize {
    let mut rooms = layout.rooms.iter();
    rooms
        .position(|room| room.name == name)
        .unwrap_or_else(|| panic!("no room {name}"))
}

/// A box her data names for a piece, standing on that room's floor.
fn piece(layout: &mut ShipLayout, room: usize, name: &str, area: Rect2, high: f64) {
    let floor = layout.rooms[room].floor_height;
    layout.blockers.push(ShipBlocker {
        shape: BlockerShape::Box,
        area,
        bottom: floor,
        top: floor + high,
        name: name.to_owned(),
        ..ShipBlocker::default()
    });
}

fn furniture(layout: ShipLayout) -> Vec<Finding> {
    room_check::furniture(&Arc::new(layout), &rules())
}

fn found(findings: &[Finding], rule: Rule, room: usize) -> bool {
    findings.iter().any(|f| f.rule == rule && f.room == room)
}

#[test]
fn every_rule_answers_to_its_name() {
    for rule in Rule::ALL {
        assert_eq!(Rule::named(rule.name()), Some(rule));
        assert!(!rule.asks().is_empty(), "{}", rule.name());
    }
}

#[test]
fn every_room_of_the_fleet_has_a_way_in_that_leads_out() {
    for name in common::FLEET {
        let layout = common::ship(name);
        let shut: Vec<String> = room_check::access(&layout, &rules(), &grid())
            .into_iter()
            .filter(|f| matches!(f.rule, Rule::NoWayIn | Rule::CutOff))
            .map(|f| format!("#{} {}: {}", f.room, layout.rooms[f.room].name, f.says))
            .collect();
        assert!(shut.is_empty(), "{name}: {shut:?}");
    }
}

#[test]
fn a_room_walled_off_from_her_is_found() {
    let mut layout = common::load_ship("steamer");
    layout.rooms.push(ShipRoom {
        name: "sealed store".to_owned(),
        area: Rect2::from_xywh(100.0, 0.0, 3.0, 3.0),
        ..ShipRoom::default()
    });
    let sealed = layout.rooms.len() - 1;
    let findings = room_check::access(&Arc::new(layout), &rules(), &grid());
    assert!(found(&findings, Rule::NoWayIn, sealed), "{findings:?}");
}

#[test]
fn the_steamer_holds_to_every_rule() {
    let findings = room_check::check(&common::ship("steamer"), &rules(), &grid());
    assert!(findings.is_empty(), "{findings:?}");
}

/// What her rooms still break, by ship and rule (ADR 0236): put a room right, lower its count.
const STILL_WRONG: [(&str, Rule, usize); 11] = [
    ("barque", Rule::Missing, 2),
    ("ferry", Rule::NoDoor, 1),
    ("ferry", Rule::Missing, 1),
    ("freighter", Rule::Missing, 1),
    ("titanic", Rule::NoDoor, 128),
    ("titanic", Rule::DoorwayBlocked, 8),
    ("titanic", Rule::FacesAWall, 6),
    ("titanic", Rule::DeskWithoutChair, 14),
    ("titanic", Rule::Missing, 37),
    ("trawler", Rule::Missing, 1),
    ("tug", Rule::Missing, 1),
];

#[test]
fn the_fleet_breaks_its_rules_as_often_as_is_written_and_no_more() {
    for name in common::FLEET {
        let findings = room_check::check(&common::ship(name), &rules(), &grid());
        for rule in Rule::ALL {
            let found = findings.iter().filter(|f| f.rule == rule).count();
            let written = STILL_WRONG
                .iter()
                .find(|(ship, of, _)| *ship == name && *of == rule)
                .map_or(0, |held| held.2);
            assert_eq!(
                found,
                written,
                "{name} {0}: cargo run --release -p drawing --example rooms -- {name} --rule {0}",
                rule.name()
            );
        }
    }
}

#[test]
fn a_desk_wants_a_chair_before_it() {
    let mut layout = common::load_ship("steamer");
    let cabin = room_named(&layout, "aft port cabin");
    let desk = Rect2::from_xywh(-12.5, -4.7, 1.0, 0.55);
    piece(&mut layout, cabin, "writing_desk", desk, 0.76);
    assert!(found(
        &furniture(layout.clone()),
        Rule::DeskWithoutChair,
        cabin
    ));

    let chair = Rect2::from_xywh(-12.4, -4.0, 0.7, 0.7);
    piece(&mut layout, cabin, "armchair", chair, 0.9);
    assert!(!found(&furniture(layout), Rule::DeskWithoutChair, cabin));
}

#[test]
fn a_table_wants_seats_and_a_mess_table_brings_its_own() {
    let mut layout = common::load_ship("steamer");
    let saloon = room_named(&layout, "saloon");
    let middle = layout.rooms[saloon].area.get_center();
    let square = Rect2::from_xywh(middle.x - 0.5, middle.y - 0.5, 1.0, 1.0);
    piece(&mut layout, saloon, "table", square, 0.75);
    let findings = furniture(layout);
    assert!(
        found(&findings, Rule::TableWithoutSeats, saloon),
        "{findings:?}"
    );

    let mut layout = common::load_ship("steamer");
    let long = Rect2::from_xywh(middle.x - 1.0, middle.y - 0.45, 2.0, 0.9);
    piece(&mut layout, saloon, "mess_table", long, 0.75);
    let findings = furniture(layout);
    assert!(
        !found(&findings, Rule::TableWithoutSeats, saloon),
        "{findings:?}"
    );
}

#[test]
fn a_dining_room_laid_with_loose_tables_has_its_table() {
    let mut layout = common::load_ship("steamer");
    layout.rooms.push(ShipRoom {
        name: "dining saloon".to_owned(),
        area: Rect2::from_xywh(100.0, 0.0, 6.0, 6.0),
        ..ShipRoom::default()
    });
    let dining = layout.rooms.len() - 1;
    let bare = furniture(layout.clone());
    assert!(found(&bare, Rule::Missing, dining), "{bare:?}");

    layout.props.push(ShipProp {
        kind: "dining_table".to_owned(),
        pos: Vec3::new(103.0, 0.0, 3.0),
        ..ShipProp::default()
    });
    let laid = furniture(layout);
    assert!(!found(&laid, Rule::Missing, dining), "{laid:?}");
}

/// ADR 0241.
#[test]
fn a_barbers_shop_wants_its_chair_and_the_chair_may_stand_before_its_basin() {
    let mut layout = common::load_ship("steamer");
    layout.rooms.push(ShipRoom {
        name: "barber's shop".to_owned(),
        area: Rect2::from_xywh(100.0, 0.0, 4.0, 4.0),
        ..ShipRoom::default()
    });
    let shop = layout.rooms.len() - 1;
    let bare = furniture(layout.clone());
    assert!(found(&bare, Rule::Missing, shop), "{bare:?}");

    let basin = Rect2::from_xywh(101.7, 0.0, 0.6, 0.5);
    piece(&mut layout, shop, "wash_basin", basin, 1.0);
    let chair = Rect2::from_xywh(101.67, 0.8, 0.66, 0.86);
    piece(&mut layout, shop, "barber_chair", chair, 1.16);
    let fitted = furniture(layout.clone());
    for rule in [Rule::Missing, Rule::FacesAWall, Rule::OutOfPlace] {
        assert!(!found(&fitted, rule, shop), "{rule:?}: {fitted:?}");
    }

    let saloon = room_named(&layout, "saloon");
    piece(
        &mut layout,
        saloon,
        "barber_chair",
        Rect2::from_xywh(0.5, -2.0, 0.66, 0.86),
        1.16,
    );
    let astray = furniture(layout);
    assert!(found(&astray, Rule::OutOfPlace, saloon), "{astray:?}");
}

/// ADR 0243.
#[test]
fn a_surgery_may_hold_a_couch_and_a_basin() {
    let mut layout = common::load_ship("steamer");
    layout.rooms.push(ShipRoom {
        name: "surgery".to_owned(),
        area: Rect2::from_xywh(100.0, 0.0, 4.0, 4.0),
        ..ShipRoom::default()
    });
    let surgery = layout.rooms.len() - 1;
    let couch = Rect2::from_xywh(100.0, 0.0, 1.9, 0.7);
    piece(&mut layout, surgery, "berth", couch, 0.5);
    let basin = Rect2::from_xywh(103.5, 1.0, 0.5, 0.6);
    piece(&mut layout, surgery, "wash_basin", basin, 1.0);
    let fitted = furniture(layout);
    assert!(!found(&fitted, Rule::OutOfPlace, surgery), "{fitted:?}");
}

/// ADR 0246.
#[test]
fn a_shampooing_room_may_hold_a_couch() {
    let mut layout = common::load_ship("steamer");
    layout.rooms.push(ShipRoom {
        name: "Turkish bath, shampooing room".to_owned(),
        area: Rect2::from_xywh(100.0, 0.0, 4.0, 4.0),
        ..ShipRoom::default()
    });
    let room = layout.rooms.len() - 1;
    let couch = Rect2::from_xywh(100.0, 0.0, 1.9, 0.7);
    piece(&mut layout, room, "berth", couch, 0.5);
    let fitted = furniture(layout);
    assert!(!found(&fitted, Rule::OutOfPlace, room), "{fitted:?}");
}

#[test]
fn closets_side_by_side_in_a_saloon_are_found() {
    let mut layout = common::load_ship("steamer");
    let saloon = room_named(&layout, "saloon");
    for x in [0.1, 0.9] {
        let closet = Rect2::from_xywh(x, -3.2, 0.5, 0.7);
        piece(&mut layout, saloon, "water_closet", closet, 1.0);
    }
    let findings = furniture(layout);
    assert!(
        found(&findings, Rule::ClosetsSideBySide, saloon),
        "{findings:?}"
    );
    assert!(found(&findings, Rule::OutOfPlace, saloon), "{findings:?}");
}

#[test]
fn a_piece_in_a_doorway_is_found() {
    let layout = common::load_ship("steamer");
    let corridor = room_named(&layout, "cabin corridor");
    let cabin = room_named(&layout, "aft port cabin");
    let clean = furniture(layout.clone());
    assert!(!found(&clean, Rule::DoorwayBlocked, cabin));
    let blocked = layout.rooms[corridor].area;
    let mut layout = layout;
    piece(&mut layout, corridor, "", blocked.grow(-0.05), 1.0);
    let findings = furniture(layout);
    assert!(
        findings.iter().any(|f| f.rule == Rule::DoorwayBlocked),
        "{findings:?}"
    );
}
