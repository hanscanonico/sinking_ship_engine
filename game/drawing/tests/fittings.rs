//! Her fittings placed from her layout. Unity's digests were taken in its mirrored axes with the
//! models' triangles counted, so they cannot match here; their structural facts are asserted.

use crate::common;

use drawing::fittings::{EveryPart, Fittings, Indoors, Placement};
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
use sim::spatial_index::SpatialIndex;
use sim::vec2::Vec2;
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
                piece.blocker.name.is_empty()
                    || FurnitureKind::named(&piece.blocker.name) == Some(piece.kind),
                "{name}: her {} in {}",
                piece.blocker.name,
                piece.room.name
            );
            assert!(piece.blocker.top - piece.blocker.bottom <= room_furniture::FURNITURE_HEIGHT);
        }
    }
}

#[test]
fn a_box_named_for_a_piece_is_that_piece_its_back_to_its_wall() {
    let mut layout = ShipLayout::default();
    layout.rooms.push(ShipRoom {
        name: "bathroom, C deck".to_owned(),
        area: Rect2::from_xywh(0.0, 0.0, 3.0, 2.5),
        floor_height: 0.0,
        ..ShipRoom::default()
    });
    layout.blockers.extend([
        // A bath along the wall at z 0, a closet against the wall at x 3 deeper than it is wide,
        // a basin against the wall at z 2.5, and a box no name makes anything but a table.
        boxed(Rect2::from_xywh(0.6, 0.0, 1.7, 0.75), 0.6, "bathtub"),
        boxed(Rect2::from_xywh(2.3, 1.0, 0.7, 0.5), 1.0, "water_closet"),
        boxed(Rect2::from_xywh(0.4, 2.0, 0.6, 0.5), 1.0, "wash_basin"),
        boxed(Rect2::from_xywh(1.4, 1.2, 0.8, 0.8), 0.7, ""),
    ]);
    let pieces = room_furniture::of(&layout);
    let kinds: Vec<(FurnitureKind, Vec2)> = pieces.iter().map(|p| (p.kind, p.facing)).collect();
    assert_eq!(
        kinds,
        [
            (FurnitureKind::Bathtub, Vec2::new(0.0, 1.0)),
            (FurnitureKind::WaterCloset, Vec2::new(-1.0, 0.0)),
            (FurnitureKind::WashBasin, Vec2::new(0.0, -1.0)),
            (FurnitureKind::Table, Vec2::new(0.0, 1.0)),
        ]
    );

    // Every kind goes by its own name, and a name no kind has is no piece at all.
    for kind in FurnitureKind::ALL {
        assert_eq!(FurnitureKind::named(kind.name()), Some(kind), "{kind:?}");
    }
    layout.blockers[0].name = "capstan".to_owned();
    assert_eq!(room_furniture::of(&layout).len(), 3);
}

#[test]
fn every_named_piece_is_drawn() {
    let mut layout = ShipLayout::default();
    layout.rooms.push(ShipRoom {
        name: "bakery".to_owned(),
        area: Rect2::from_xywh(0.0, 0.0, 12.0, 4.0),
        floor_height: 0.0,
        ..ShipRoom::default()
    });
    for (at, kind) in FurnitureKind::ALL.into_iter().enumerate() {
        let x = 0.2 + at as f64 * 0.65;
        layout
            .blockers
            .push(boxed(Rect2::from_xywh(x, 0.0, 0.6, 0.5), 0.8, kind.name()));
    }
    let placed = drawing::furniture_fittings::placements(&layout);
    for kind in FurnitureKind::ALL {
        assert!(
            placed.iter().any(|p| p.piece.kind == kind),
            "{kind:?} drawn in nothing"
        );
    }
}

#[test]
fn the_titanics_mess_tables() {
    let layout = common::load_ship("titanic");
    let mut counts: BTreeMap<FurnitureKind, usize> = BTreeMap::new();
    for piece in room_furniture::of(&layout) {
        *counts.entry(piece.kind).or_insert(0) += 1;
    }
    println!("titanic: {counts:?}");
    // Her third-class dining saloons' long tables and her crew's are mess tables.
    assert_eq!(
        counts.get(&FurnitureKind::MessTable).copied().unwrap_or(0),
        56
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
    for name in ["steamer", "ferry", "barque"] {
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

/// How far past her decks' and blockers' plan a fitting may stand (her rigging's jib boom
/// reaches some 11 m past a barque's bow), and under her lowest (her rudder, her anchors).
const PAST_HER_PLAN: f64 = 15.0;
const UNDER_HER: f64 = 4.0;

/// Every placement of a set of fittings, those dressed apart included.
fn every<'p>(fittings: &'p Fittings<'_>, into: &mut Vec<&'p Placement>) {
    into.extend(&fittings.placements);
    for apart in fittings.aparts().values() {
        every(apart, into);
    }
}

/// Every set of fittings, those dressed apart included.
fn sets<'p, 'a>(fittings: &'p Fittings<'a>, into: &mut Vec<&'p Fittings<'a>>) {
    into.push(fittings);
    for apart in fittings.aparts().values() {
        sets(apart, into);
    }
}

/// Every ship's whole set of fittings, with a kit that has every model: each placement, quad
/// and sign a whole, finite place on her, every family dressing some ship of hers. Counts and
/// timings by family print with --nocapture (run with --release for the timings).
#[test]
fn every_ships_fittings_stand_whole_on_her() {
    let mut dressing = BTreeMap::new();
    for name in common::FLEET {
        let layout = common::ship(name);
        let kit = EveryPart;
        let started = Instant::now();
        let mut fittings = Fittings::new(&kit, &layout, indoors(&layout)).with_rules(rules());
        ship_fittings::dress(&mut fittings);
        let took = started.elapsed();
        println!(
            "{name}: {} placements in {:.1} ms",
            fittings.placements.len(),
            took.as_secs_f64() * 1000.0
        );
        for (family, count) in fittings.by_family() {
            println!("  {family}: {count}");
            *dressing.entry(family).or_insert(0) += count;
        }
        let plan = SpatialIndex::bounds_of(&layout).grow(PAST_HER_PLAN);
        let lowest = SpatialIndex::heights_of(&layout).x - UNDER_HER;
        let mut placed = Vec::new();
        every(&fittings, &mut placed);
        for placement in placed {
            let what = format!("{name}'s {} ({})", placement.part, placement.family);
            assert!(placement.place.is_finite(), "{what} placed");
            assert!(
                placement.place.determinant().abs() > 1e-9,
                "{what} not flat"
            );
            let at = drawing::axes::to_sim(placement.place.w_axis.truncate());
            assert!(
                plan.has_point(Vec2::new(at.x, at.z)),
                "{what} on her: {at:?}"
            );
            assert!(at.y >= lowest, "{what} over her keel: {at:?}");
        }
        let on_her = |point: glam::Vec3| {
            let at = drawing::axes::to_sim(point);
            point.is_finite() && plan.has_point(Vec2::new(at.x, at.z)) && at.y >= lowest
        };
        let mut all = Vec::new();
        sets(&fittings, &mut all);
        for quad in all.iter().flat_map(|set| &set.quads) {
            let what = format!("{name}'s quad ({})", quad.family);
            assert!(quad.corners.iter().all(|&c| on_her(c)), "{what} on her");
            let [a, b, _, d] = quad.corners;
            assert!((b - a).cross(d - a).length() > 1e-8, "{what} not flat");
            assert!((quad.normal.length() - 1.0).abs() < 1e-3, "{what}'s normal");
        }
        for sign in all.iter().flat_map(|set| &set.signs) {
            let what = format!("{name}'s sign {:?} ({})", sign.words, sign.family);
            assert!(on_her(sign.centre), "{what} on her");
            assert!(
                sign.em > 0.0 && !sign.words.trim().is_empty(),
                "{what} legible"
            );
        }
    }
    assert!(ship_fittings::TO_COME.is_empty(), "every family ported");
    for family in ship_fittings::FAMILIES {
        assert!(
            dressing.get(family.name).copied().unwrap_or(0) > 0,
            "{} dresses some ship",
            family.name
        );
    }
}
