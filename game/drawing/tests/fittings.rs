//! Her fittings placed from her layout (Unity's FittingsTests, FurnitureTests, MachineryTests,
//! as far as they read no model's corners). Unity's digests were taken in its mirrored axes
//! with the models' triangles counted, so they cannot match here; the structural facts they
//! guarded are asserted instead.

mod common;

use drawing::fittings::{EveryPart, Fittings, Indoors};
use drawing::furniture_kind::FurnitureKind;
use drawing::machinery::{self, Piece};
use drawing::room_furniture;
use drawing::room_kind::RoomKind;
use drawing::ship_drawing;
use drawing::ship_fittings;
use sim::brawl_rules::BrawlRules;
use sim::rect2::Rect2;
use sim::ship_blocker::{BlockerShape, ShipBlocker};
use sim::ship_layout::ShipLayout;
use sim::ship_room::ShipRoom;
use sim::sinking::ship_opening::{OpeningKind, ShipOpening};
use sim::vec3::Vec3;
use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::Instant;

/// Whether a point is in one of her cells, her eaves kept out (C1's `ShipDrawing.Indoors`).
fn indoors(layout: &Arc<ShipLayout>) -> Option<Indoors<'static>> {
    ship_drawing::indoors(layout)
}

fn boxed(area: Rect2, top: f64, name: &str) -> ShipBlocker {
    ShipBlocker {
        shape: BlockerShape::Box,
        area,
        centre: area.get_center(),
        bottom: 0.0,
        top,
        name: name.to_owned(),
        ..ShipBlocker::default()
    }
}

#[test]
fn a_porthole_row_is_so_many_ports_along_it() {
    // The Titanic's data makes one opening of a row of four ports over 10.6 m.
    let row = ShipOpening {
        kind: OpeningKind::Porthole,
        centre: Vec3::new(20.0, 4.0, 13.0),
        size: Vec3::new(10.6225, 0.32, 0.0),
        area: 0.3217,
        ..ShipOpening::default()
    };
    let ports = drawing::port_fittings::ports(&row);
    assert_eq!(ports.len(), 4);
    assert!(
        (ports[0].centre.x - (20.0 - 10.6225 * 0.375)).abs() < 1e-9,
        "the first a half-gap in from the row's end"
    );
    assert!((ports[3].centre.x - (20.0 + 10.6225 * 0.375)).abs() < 1e-9);
    for port in &ports {
        assert!(
            (port.size.x.max(port.size.y) - 0.32).abs() < 1e-9,
            "each a port's size, not the row's"
        );
        assert_eq!(port.centre.z, 13.0);
        assert_eq!(port.facing(), 2);
    }

    // A port of its own stays a port's size.
    let one = ShipOpening {
        kind: OpeningKind::Porthole,
        size: Vec3::new(0.32, 0.32, 0.0),
        area: 0.0804,
        ..ShipOpening::default()
    };
    assert_eq!(drawing::port_fittings::ports(&one).len(), 1);
    assert!((drawing::port_fittings::ports(&one)[0].size.x - 0.32).abs() < 1e-9);

    // One port in a long opening: a port at its middle, not a ring 3.6 m across.
    let lone = ShipOpening {
        kind: OpeningKind::Porthole,
        centre: Vec3::new(101.875, -7.1125, 7.6629),
        size: Vec3::new(3.625, 0.32, 0.0),
        area: 0.0804,
        ..ShipOpening::default()
    };
    let single = drawing::port_fittings::ports(&lone);
    assert_eq!(single.len(), 1);
    assert!(
        (single[0].size.x - 0.32).abs() < 1e-9,
        "a port's size, not the opening's length"
    );
    assert!((single[0].centre.x - 101.875).abs() < 1e-9);
}

#[test]
fn a_wall_or_her_gear_is_never_furniture() {
    let mut layout = ShipLayout::default();
    layout.rooms.push(ShipRoom {
        name: "saloon".to_owned(),
        area: Rect2::from_xywh(0.0, 0.0, 10.0, 6.0),
        floor_height: 0.0,
        ..ShipRoom::default()
    });
    layout.blockers.extend([
        boxed(Rect2::from_xywh(2.0, 2.0, 0.8, 0.8), 0.7, ""),
        boxed(Rect2::from_xywh(5.0, 0.0, 0.1, 6.0), 1.0, ""),
        boxed(Rect2::from_xywh(7.0, 1.0, 0.2, 2.0), 0.9, ""),
        boxed(Rect2::from_xywh(3.0, 4.0, 1.4, 1.4), 0.9, "capstan"),
        boxed(Rect2::from_xywh(8.0, 4.0, 1.4, 1.4), 1.6, ""),
    ]);
    let pieces = room_furniture::of(&layout);
    assert_eq!(pieces.len(), 1);
    assert_eq!(pieces[0].index, 0);
    assert_eq!(pieces[0].kind, FurnitureKind::Table);

    // Nor is anything in an engine room, a hold or the shaft tunnel: their boxes are their own.
    layout.rooms[0].name = "shaft tunnel".to_owned();
    assert!(room_furniture::of(&layout).is_empty());

    // On every ship of hers, no piece is a wall or a named piece of her gear.
    for name in common::FLEET {
        let layout = common::load_ship(name);
        for piece in room_furniture::of(&layout) {
            assert!(
                !room_furniture::is_wall(piece.blocker),
                "{name}: a wall in {}",
                piece.room.name
            );
            assert!(
                piece.blocker.name.is_empty(),
                "{name}: her {} in {}",
                piece.blocker.name,
                piece.room.name
            );
            assert!(piece.blocker.top - piece.blocker.bottom <= room_furniture::FURNITURE_HEIGHT);
        }
    }
}

#[test]
fn the_small_titanics_mess_tables() {
    let layout = common::load_ship("small_titanic");
    let mut counts: BTreeMap<FurnitureKind, usize> = BTreeMap::new();
    for piece in room_furniture::of(&layout) {
        *counts.entry(piece.kind).or_insert(0) += 1;
    }
    println!("small_titanic: {counts:?}");
    // Her third-class dining saloons' long tables and her crew's are mess tables.
    assert_eq!(
        counts.get(&FurnitureKind::MessTable).copied().unwrap_or(0),
        40
    );
}

#[test]
fn her_boilers_are_scotch_boilers_fired_from_their_aisles() {
    let layout = common::ship("titanic");
    let inside = indoors(&layout);
    let sorting = inside
        .as_ref()
        .map(|i| i.as_ref() as &dyn Fn(glam::Vec3) -> bool);
    let mut boilers = 0;
    let mut fronts = 0;
    for space in machinery::of(&layout, sorting) {
        if space.kind != RoomKind::Boiler {
            continue;
        }
        for found in &space.machines {
            assert_eq!(found.piece, Piece::Boiler, "{}", space.room.name);
            boilers += 1;
            fronts += found.fired.len();
            for end in &found.fired {
                assert_eq!(end.y, 0.0, "a boiler is fired from its ends along her");
            }
        }
    }
    // Her twenty-nine boilers, double-ended but the five single-ended of boiler room 1.
    assert_eq!(boilers, 29);
    assert!(fronts > 29);
}

#[test]
fn the_steamers_stokehold_has_an_engine() {
    let layout = common::ship("steamer");
    let inside = indoors(&layout);
    let sorting = inside
        .as_ref()
        .map(|i| i.as_ref() as &dyn Fn(glam::Vec3) -> bool);
    let spaces = machinery::of(&layout, sorting);
    let stokehold = spaces
        .iter()
        .find(|s| s.room.name == "stokehold")
        .expect("her stokehold");
    assert_eq!(stokehold.machines.len(), 1);
    assert_eq!(stokehold.machines[0].piece, Piece::Engine);
    // Unity found two boilers set in its forward bulkhead, radius 0.65, over C1's sorting of
    // her sides (ShipDrawing.Indoors); any set in here stands in that bulkhead at a front's size.
    for boiler in &stokehold.boilers {
        assert_eq!(stokehold.sides[boiler.side].outward.x, 1.0);
        assert!(machinery::FRONTS.contains(&boiler.radius));
    }
}

/// Her fittings dressed side by side and appended are those dressed in turn
/// (Unity's HerFittingsDressedOnAWorkerAreThoseDressedHere).
#[test]
fn her_fittings_dressed_beside_are_those_dressed_in_turn() {
    for name in ["steamer", "ferry", "small_titanic", "barque"] {
        let layout = common::ship(name);
        let kit = EveryPart;
        let mut here = Fittings::new(&kit, &layout, indoors(&layout)).with_rules(rules());
        ship_fittings::dress(&mut here);
        let mut beside = Fittings::new(&kit, &layout, indoors(&layout)).with_rules(rules());
        ship_fittings::dress_beside(&mut beside, ship_fittings::in_turn);
        assert!(here.placements.len() > 100, "{name} dressed");
        assert_eq!(beside.digest(), here.digest(), "{name}'s fittings");
        assert_eq!(beside.told(), here.told(), "{name}'s models told");
        if name == "steamer" || name == "barque" {
            assert!(
                here.by_family().get("RigFittings").copied().unwrap_or(0) > 0,
                "{name} rigged"
            );
        }
    }
}

/// The match's rules her rigging keeps a body clear by.
fn rules() -> &'static BrawlRules {
    static RULES: std::sync::OnceLock<BrawlRules> = std::sync::OnceLock::new();
    RULES.get_or_init(|| BrawlRules::load_default(&common::data_root()).expect("the rules"))
}

/// The Titanic's whole set of fittings, with a kit that has every model: counts by family, and
/// the time it took (run with --release --nocapture).
#[test]
fn the_titanics_whole_set_of_fittings() {
    let layout = common::ship("titanic");
    let kit = EveryPart;
    let started = Instant::now();
    let mut fittings = Fittings::new(&kit, &layout, indoors(&layout)).with_rules(rules());
    ship_fittings::dress(&mut fittings);
    let took = started.elapsed();
    let by = fittings.by_family();
    println!(
        "titanic: {} placements in {:.1} ms",
        fittings.placements.len(),
        took.as_secs_f64() * 1000.0
    );
    for (family, count) in &by {
        println!("  {family}: {count}");
    }
    println!(
        "  inside {}, apart {} names, {} leaves, {} daylit panes",
        fittings.placements.iter().filter(|p| p.inside).count(),
        fittings.aparts().len(),
        fittings.leaves().len(),
        fittings.daylit.len()
    );
    println!("  still to come: {:?}", ship_fittings::TO_COME);
    // Every family of hers set down, so many of each as she was dressed with when the last of
    // them, her steam pipes and her rigging, were ported (and her lamps hung her chandeliers,
    // her café's baskets and her Turkish bath's lanterns; her slack lines drawn in pieces as
    // they hang, ADR 0025; her houses' faces with no light of her data's given windows and
    // her anchors housed a section aft of her fine stem, ADR 0038).
    let counts = [
        ("DoorFittings", 33919),
        ("StairFittings", 5460),
        ("PortFittings", 4324),
        ("HullGear", 3),
        ("MastFittings", 8),
        ("BoatFittings", 60),
        ("VentFittings", 11),
        ("FurnitureFittings", 1975),
        ("CabinFittings", 4235),
        ("CorridorFittings", 6478),
        ("PublicFittings", 800),
        ("ServiceFittings", 534),
        ("GearFittings", 77),
        ("DeckFittings", 202),
        ("MooringFittings", 28),
        ("MachineryFittings", 691),
        ("SteamLines", 463),
        ("HoldFittings", 2068),
        ("LowerFittings", 5),
        ("RigFittings", 100),
    ];
    for (family, count) in counts {
        assert_eq!(by.get(family).copied().unwrap_or(0), count, "her {family}");
    }
    assert!(ship_fittings::TO_COME.is_empty(), "every family ported");
    for placement in &fittings.placements {
        assert!(placement.place.is_finite(), "{} placed", placement.part);
        assert!(
            placement.place.determinant().abs() > 1e-9,
            "{} not flat",
            placement.part
        );
    }
}
