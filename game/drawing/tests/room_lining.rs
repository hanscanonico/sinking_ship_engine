//! Unity's `RoomLiningTests`: the Godot game's RoomDressing.kind_of and its linings.

use crate::common;

use drawing::room_kind::RoomKind;
use drawing::room_kinds;
use drawing::room_lining::{self, RoomLining};
use drawing::ShipPaint;
use sim::ship_layout::ShipLayout;
use sim::sinking::flood_cell::CellKind;
use sim::vec3::Vec3;
use std::collections::HashMap;
use std::sync::Arc;

fn kinds_by_name(layout: &ShipLayout) -> HashMap<String, RoomKind> {
    let kinds = room_kinds::of(layout, None);
    layout
        .rooms
        .iter()
        .zip(kinds)
        .map(|(room, kind)| (room.name.clone(), kind))
        .collect()
}

#[test]
fn a_rooms_name_says_what_it_is() {
    for (name, kind) in [
        ("first-class dining saloon", RoomKind::Dining),
        ("grand staircase, A deck", RoomKind::Staircase),
        ("C deck corridor", RoomKind::FirstCorridor),
        ("officers' quarters", RoomKind::Berths),
        ("engineers' mess", RoomKind::Saloon),
        ("restaurant galley", RoomKind::Service),
        ("first-class smoking room", RoomKind::Public),
        ("Turkish bath, hot room", RoomKind::Bath),
        ("boiler room 1", RoomKind::Boiler),
        ("boiler room 1 double bottom", RoomKind::Tank),
        ("Scotland Road, boiler room 1", RoomKind::Passage),
        ("stokehold", RoomKind::Engine),
        ("No. 1 hold, orlop", RoomKind::Hold),
        ("chain locker", RoomKind::Locker),
        ("squash court", RoomKind::Squash),
        ("car deck", RoomKind::Vehicle),
    ] {
        assert_eq!(room_kinds::named(name), Some(kind), "{name}");
    }
}

#[test]
fn a_name_that_says_nothing_leaves_it_to_the_shape() {
    assert_eq!(room_kinds::named("deckhouse cabin 1"), None);
    assert_eq!(room_kinds::named("aft port cabin"), None);
}

#[test]
fn someones_cabin_is_a_cabin_and_several_cabins_berths() {
    for name in [
        "chief officer's cabin",
        "fifth officer's cabin",
        "pilot's cabin",
        "stewards' cabin",
    ] {
        assert_eq!(room_kinds::named(name), Some(RoomKind::Cabin), "{name}");
    }
    assert_eq!(
        room_kinds::named("officers' cabins"),
        Some(RoomKind::Berths)
    );
}

#[test]
fn the_steamers_rooms_are_what_the_godot_game_says_they_are() {
    let kinds = kinds_by_name(&common::load_ship("steamer"));
    let k = |name: &str| kinds[name];
    assert_eq!(k("forward hold"), RoomKind::Hold);
    assert_eq!(k("engine room"), RoomKind::Engine);
    assert_eq!(k("stokehold"), RoomKind::Engine);
    assert_eq!(k("cabin corridor"), RoomKind::Passage);
    assert_eq!(k("saloon"), RoomKind::Saloon);
    assert_eq!(k("wheelhouse"), RoomKind::Helm);
    assert_eq!(
        k("deckhouse cabin 1"),
        RoomKind::Passage,
        "narrower than a corridor, its doorways not counted"
    );
    assert_eq!(
        k("deckhouse hall"),
        RoomKind::Saloon,
        "large, over her main deck"
    );
    assert_eq!(
        k("aft port cabin"),
        RoomKind::Steerage,
        "below her main deck"
    );
    assert_eq!(k("stores"), RoomKind::Hold);
    assert_eq!(k("port double bottom"), RoomKind::Tank);
    assert_eq!(k("shaft tunnel"), RoomKind::Shaft);
    assert_eq!(k("steering gear"), RoomKind::Steering);
    assert_eq!(k("chain locker"), RoomKind::Locker);
}

#[test]
fn a_narrow_room_is_a_passage_only_where_it_opens_onto_two() {
    let mut layout = common::load_ship("steamer");
    let corridor = layout
        .rooms
        .iter()
        .position(|room| room.name == "cabin corridor")
        .unwrap();
    layout.rooms[corridor].name = String::new();
    assert_eq!(
        room_kinds::of(&layout, Some(&mut |_| 2))[corridor],
        RoomKind::Passage
    );
    assert_eq!(
        room_kinds::of(&layout, Some(&mut |_| 1))[corridor],
        RoomKind::Cuddy
    );
}

/// Alone, a cuddy reads as a passage: telling them apart counts her doorways (Survey).
#[test]
fn her_kinds_read_alone_differ_only_by_her_cuddies() {
    for name in common::FLEET {
        let layout = common::ship(name);
        let alone = room_kinds::of(&layout, None);
        let survey = drawing::survey::Survey::new(&layout);
        for (index, (&read, &counted)) in alone.iter().zip(survey.kinds()).enumerate() {
            if counted == RoomKind::Cuddy {
                assert_eq!(
                    read,
                    RoomKind::Passage,
                    "{name}'s {}",
                    layout.rooms[index].name
                );
            } else {
                assert_eq!(read, counted, "{name}'s {}", layout.rooms[index].name);
            }
        }
    }
}

#[test]
fn the_titanics_rooms_are_lined_by_their_kind_and_name() {
    let layout = common::load_ship("titanic");
    let kinds = kinds_by_name(&layout);
    let of = |name: &str| room_lining::for_room(kinds[name], name, CellKind::Accommodation);
    // ADR 0402, after photographs of her sister's rooms.
    use ShipPaint as P;
    for (name, wall, floor, overhead) in [
        (
            "grand staircase, A deck",
            P::OakPanels,
            P::HallLino,
            P::Plaster,
        ),
        (
            "first-class entrance, D deck",
            P::OakPanels,
            P::HallLino,
            P::Plaster,
        ),
        (
            "second-class entrance, C deck",
            P::OakPanels,
            P::SecondLino,
            P::Plaster,
        ),
        (
            "first-class lounge",
            P::OakPanels,
            P::LoungeCarpet,
            P::PanelledPlaster,
        ),
        (
            "first-class smoking room",
            P::InlaidPanels,
            P::SmokingLino,
            P::PanelledPlaster,
        ),
        (
            "second-class smoking room",
            P::OakPanels,
            P::SecondLino,
            P::Plaster,
        ),
        (
            "third-class smoking room",
            P::OakPanels,
            P::CabinFloor,
            P::CabinWall,
        ),
        (
            "reception room",
            P::WhitePanels,
            P::ReceptionCarpet,
            P::Strapwork,
        ),
        (
            "first-class dining saloon",
            P::WhitePanels,
            P::SaloonLino,
            P::Strapwork,
        ),
        (
            "second-class dining saloon",
            P::OakPanels,
            P::SecondLino,
            P::Plaster,
        ),
        (
            "à la carte restaurant",
            P::WalnutPanels,
            P::PlainCarpet,
            P::PanelledPlaster,
        ),
        ("private promenade", P::Timbered, P::CabinFloor, P::Plaster),
        ("C deck corridor", P::WhitePanels, P::Carpet, P::Plaster),
        (
            "verandah café and palm court",
            P::CabinWall,
            P::Chequers,
            P::Plaster,
        ),
    ] {
        let lined = of(name);
        assert_eq!(
            (lined.wall, lined.floor, lined.overhead, lined.dado),
            (wall, floor, overhead, None),
            "{name}"
        );
    }
    for (name, lined) in [
        ("third-class dining saloon", room_lining::CABIN),
        ("third-class general room", room_lining::THIRD),
        ("two-berth first-class stateroom", room_lining::FIRST),
        ("parlour suite stateroom", room_lining::FIRST),
        ("sitting room", room_lining::FIRST),
        ("captain's sitting room", room_lining::CABIN),
        (
            "two-berth second-class stateroom, F deck",
            room_lining::SECOND,
        ),
    ] {
        assert_eq!(of(name), lined, "{name}");
    }
    let bath = of("Turkish bath, hot room");
    assert_eq!(
        (bath.wall, bath.floor, bath.dado),
        (ShipPaint::WallTile, ShipPaint::FloorTile, None)
    );
    let galley = of("galley");
    assert_eq!(
        (galley.wall, galley.floor),
        (ShipPaint::WallTile, ShipPaint::QuarryTile)
    );
    let gymnasium = of("gymnasium");
    assert_eq!(
        (gymnasium.wall, gymnasium.floor, gymnasium.dado),
        (P::CabinWall, P::GymLino, Some(P::OakPanels)),
        "linoleum, not the galley's red tile (#279), under painted pine and oak"
    );
    assert_eq!(of("boiler room 1"), room_lining::MACHINERY);
    assert_eq!(of("reciprocating engine room"), room_lining::MACHINERY);
    assert_eq!(of("No. 1 hold, orlop"), room_lining::HOLD);
    assert_eq!(of("boiler room 1 double bottom"), room_lining::TANK);
    assert_eq!(of("chief officer's cabin"), room_lining::CABIN);
}

/// ADR 0261: her Marconi room, chart room and offices stood in a galley's white tile.
#[test]
fn only_a_room_worked_in_wet_is_tiled() {
    let of = |name: &str| {
        let kind = room_kinds::named(name).expect(name);
        assert_eq!(kind, RoomKind::Service, "{name}");
        room_lining::for_room(kind, name, CellKind::Accommodation)
    };
    for office in [
        "Marconi room",
        "silent room",
        "chart room",
        "navigating room",
        "enquiry office",
        "purser's office",
        "engineers' office",
        "post office",
    ] {
        assert_eq!(of(office), room_lining::CABIN, "{office}");
    }
    for dry in [
        "carpenter's shop",
        "lamp room",
        "darkroom",
        "instrument room, E deck",
        "printer's room",
        "wardrobe room",
        "cloak room",
        "soiled linen room",
    ] {
        let lining = of(dry);
        assert_eq!(
            (lining.wall, lining.floor, lining.dado),
            (ShipPaint::CabinWall, ShipPaint::CabinFloor, None),
            "{dry}"
        );
    }
    for wet in [
        "galley",
        "first-class pantry",
        "officers' lavatory",
        "butcher's shop",
        "surgery",
        "linen drying room",
        "larder",
    ] {
        assert_eq!(of(wet).wall, ShipPaint::WallTile, "{wet}");
    }
    assert_eq!(of("barber's shop").wall, ShipPaint::WhitePanels);
    assert_eq!(
        room_lining::for_room(RoomKind::Service, "workshop", CellKind::Machinery),
        room_lining::MACHINERY,
        "a workshop beside her engines is plated as they are"
    );
}

#[test]
fn a_room_of_no_kind_of_its_own_takes_its_cells_lining() {
    use room_lining::for_room;
    assert_eq!(
        for_room(RoomKind::Passage, "", CellKind::Accommodation),
        room_lining::CABIN
    );
    assert_eq!(
        for_room(RoomKind::Passage, "", CellKind::Machinery),
        room_lining::MACHINERY
    );
    assert_eq!(
        for_room(RoomKind::Cabin, "", CellKind::Cargo),
        room_lining::BARE
    );
    assert_eq!(
        for_room(RoomKind::Dining, "dining saloon", CellKind::Machinery).dado,
        Some(ShipPaint::WalnutPanels)
    );
}

#[test]
fn a_lining_paints_a_face_by_what_it_is_to_its_room() {
    let cabin = room_lining::CABIN;
    assert_eq!(cabin.of(true, false, false), ShipPaint::CabinFloor);
    assert_eq!(cabin.of(false, true, false), ShipPaint::CabinWall);
    assert_eq!(cabin.of(false, false, false), ShipPaint::CabinWall);
    assert_eq!(cabin.of(false, false, true), ShipPaint::WalnutPanels);
    assert_eq!(
        room_lining::MACHINERY.of(false, false, true),
        ShipPaint::EngineWall,
        "no dado, plate to the floor"
    );
}

#[test]
fn a_point_is_in_the_room_over_whose_floor_and_under_whose_deckhead_it_stands() {
    let layout = common::ship("steamer");
    let mut linings = RoomLining::new(Arc::clone(&layout), None);
    for room in &layout.rooms {
        let middle = room.area.get_center();
        let found = linings.room_at(Vec3::new(middle.x, room.floor_height + 0.3, middle.y));
        assert_ne!(found, -1, "{}", room.name);
        assert_eq!(
            layout.rooms[found as usize].floor_height, room.floor_height,
            "{}",
            room.name
        );
    }
    let saloon = layout
        .rooms
        .iter()
        .position(|room| room.name == "saloon")
        .unwrap();
    let over = layout.rooms[saloon].area.get_center();
    assert_eq!(
        linings.room_at(Vec3::new(
            over.x,
            layout.rooms[saloon].floor_height + 30.0,
            over.y
        )),
        -1,
        "high over her"
    );
}

#[test]
fn her_walls_are_cut_at_the_dado_rail_and_panelled_under_it() {
    use drawing::mesh_builder::{self, MeshBuilder};
    use drawing::ship_drawing::{self, BodyScope, PAINTS};

    let layout = common::ship("steamer");
    let mut open = MeshBuilder::new(PAINTS);
    ship_drawing::body(
        &layout,
        &mut open,
        BodyScope::NO_KIT,
        None,
        None,
        None,
        None,
    );
    let indoor = open.indoor.take().expect("an indoor builder");
    let (vertices, paints) = indoor.to_mesh();
    for paint in [
        ShipPaint::WalnutPanels,
        ShipPaint::EngineWall,
        ShipPaint::HoldLining,
        ShipPaint::CabinWall,
    ] {
        assert!(!paints[paint.index()].is_empty(), "{paint:?} inside her");
    }

    // A triangle's middle is not its piece's: at a room's end it may lie in no room, or no dado.
    let mut linings = RoomLining::new(Arc::clone(&layout), None);
    let point = |c: u32| glam::Vec3::from(vertices[c as usize].pos);
    let mut held = 0;
    for t in paints[ShipPaint::WalnutPanels.index()].chunks(3) {
        let (a, b, c) = (point(t[0]), point(t[1]), point(t[2]));
        // Wound counter-clockwise to its front.
        let normal = (b - a).cross(c - a).normalize();
        let room = linings.room_at(drawing::axes::to_sim(
            (a + b + c) / 3.0 + normal * mesh_builder::PROBE,
        ));
        if room == -1 {
            continue;
        }
        let room = room as usize;
        let kind = linings.kinds()[room];
        if room_lining::for_room(kind, &layout.rooms[room].name, CellKind::Accommodation)
            .dado
            .is_none()
        {
            continue;
        }

        held += 1;
        let rail = (layout.rooms[room].floor_height + room_lining::DADO_HEIGHT) as f32;
        // A rail of the dado's wood stands its moulding's half height over the line.
        let top = a.y.max(b.y).max(c.y);
        let proud = mesh_builder::RAIL_PROFILE[mesh_builder::RAIL_PROFILE.len() - 1].y;
        assert!(
            top <= rail + proud + 0.006,
            "no dado over its rail in {}",
            layout.rooms[room].name
        );
    }

    assert!(held > 0, "a dado in a room with one");
}

/// Her third class's rooms aft on E deck lie in a compartment her data calls stores.
#[test]
fn a_named_cabin_and_its_passage_are_lined_in_whatever_compartment() {
    use room_lining::for_room;
    let layout = common::ship("titanic");
    let structure = layout.structure.as_ref().expect("her structure");
    let cells = sim::sinking::cell_map::CellMap::new(Arc::clone(structure));
    let mut linings = RoomLining::new(Arc::clone(&layout), None);
    let (mut cabins, mut passages) = (0, 0);
    for (index, room) in layout.rooms.iter().enumerate() {
        let middle = room.area.get_center();
        let cell = cells.cell_at(Vec3::new(middle.x, room.floor_height + 1.0, middle.y));
        if cell < 0 || structure.cells[cell as usize].kind != CellKind::Stores {
            continue;
        }
        let kind = linings.kinds()[index];
        let lining = linings.in_room(index as i32, CellKind::Stores);
        if room.name.contains("third-class room") {
            assert_eq!(lining, room_lining::THIRD, "{}", room.name);
            cabins += 1;
        } else if kind == RoomKind::Passage && lining == room_lining::THIRD {
            passages += 1;
        } else if kind == RoomKind::Hold {
            let cold = drawing::room_kinds::says(&room.name, drawing::room_kinds::Says::Cold);
            let lined = if cold {
                room_lining::COLD
            } else {
                room_lining::HOLD
            };
            assert_eq!(lining, lined, "{}", room.name);
        }
    }
    assert!(cabins >= 10 && passages >= 1, "{cabins} {passages}");
    for cell in [CellKind::Stores, CellKind::Cargo] {
        let stateroom = for_room(RoomKind::Cabin, "two-berth first-class stateroom", cell);
        assert_eq!(stateroom, room_lining::FIRST);
        assert_eq!(for_room(RoomKind::Cabin, "", cell), room_lining::BARE);
        assert_eq!(
            for_room(RoomKind::Passage, "passage", cell),
            room_lining::BARE
        );
    }
}

/// ADR 0266: a room kept cold is boarded white over its cork; any other store is a hold's timber.
#[test]
fn a_cold_store_is_boarded_white_and_shows_no_frames() {
    use room_lining::for_room;
    for name in [
        "mutton store",
        "W.B. beef store",
        "fish store, G deck, aft of L",
        "ice store",
        "milk and butter store",
        "refrigerated cargo hold, N to M",
    ] {
        let lining = for_room(RoomKind::Hold, name, CellKind::Stores);
        assert_eq!(lining, room_lining::COLD, "{name}");
    }
    for name in [
        "thawing store",
        "champagne store",
        "forward hold",
        "fish hold",
    ] {
        let lining = for_room(RoomKind::Hold, name, CellKind::Cargo);
        assert_eq!(lining, room_lining::HOLD, "{name}");
    }
    let layout = common::ship("titanic");
    let cells = sim::sinking::cell_map::CellMap::new(layout.structure.clone().expect("structure"));
    let inside = move |point: glam::Vec3| cells.cell_at(drawing::axes::to_sim(point)) != -1;
    let kinds = drawing::room_kinds::of(&layout, None);
    let framed = drawing::hold_fittings::placements(&layout, &kinds, Some(&inside));
    assert!(!framed.is_empty());
    for frame in framed {
        assert!(
            !drawing::room_kinds::says(&frame.room.name, drawing::room_kinds::Says::Cold),
            "{} in {}",
            frame.part,
            frame.room.name
        );
    }
}
