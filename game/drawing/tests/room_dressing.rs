//! The walls of her plain rooms dressed (RoomDressing).

use crate::common;
use drawing::pictures::PICTURE;

use drawing::cabin_fittings::COAT;
use drawing::public_fittings::{MIRROR, NOTICES};
use drawing::room_dressing::{
    self, Dressed, Placed, BRINE_COIL, SWITCHBOARD, TOOL_BOARD, TOWEL_RAIL, WALL_SHELF,
};
use drawing::room_kind::RoomKind;
use drawing::room_kinds;
use drawing::survey::Survey;
use sim::ship_layout::ShipLayout;
use sim::sinking::cell_map::CellMap;
use std::collections::BTreeMap;
use std::sync::Arc;

fn placed(layout: &Arc<ShipLayout>) -> Vec<Placed> {
    let cells = CellMap::new(layout.structure.clone().expect("a structure"));
    let inside =
        move |point: glam::Vec3| cells.cell_at(drawing::axes::to_sim(point)) != CellMap::NONE;
    room_dressing::placements(&Survey::new(layout), Some(&inside), None)
}

#[test]
fn only_the_titanics_plain_rooms_are_dressed() {
    for name in common::FLEET {
        let layout = common::ship(name);
        assert_eq!(
            room_dressing::dresses(&Survey::new(&layout)),
            name == "titanic",
            "{name}"
        );
    }
}

#[test]
fn the_titanics_plain_rooms_wear_what_their_kind_says() {
    let layout = common::ship("titanic");
    let kinds = room_kinds::of(&layout, None);
    let placed = placed(&layout);
    let mut counts: BTreeMap<(Dressed, &str), usize> = BTreeMap::new();
    for piece in placed.iter().filter(|piece| piece.part != BRINE_COIL) {
        let room = &layout.rooms[piece.room];
        let dressed = room_dressing::dressed(kinds[piece.room], room)
            .unwrap_or_else(|| panic!("{} dressed, but no room of this family's", room.name));
        let allowed: &[&str] = match dressed {
            Dressed::Mess => &[NOTICES, PICTURE, COAT],
            Dressed::Sitting => &[MIRROR, PICTURE],
            Dressed::Bar => &[WALL_SHELF, PICTURE],
            Dressed::Washroom => &[MIRROR, TOWEL_RAIL],
            Dressed::Store => &[WALL_SHELF],
            Dressed::Cabin => &[PICTURE, COAT],
            Dressed::Barber => &[MIRROR, WALL_SHELF, TOWEL_RAIL],
            Dressed::Workshop => &[TOOL_BOARD],
            Dressed::Switchboard => &[SWITCHBOARD],
        };
        assert!(
            allowed.contains(&piece.part),
            "{} in {}",
            piece.part,
            room.name
        );
        *counts.entry((dressed, piece.part)).or_insert(0) += 1;
    }
    println!("titanic: {counts:?}");
    for want in [
        (Dressed::Mess, NOTICES),
        (Dressed::Mess, PICTURE),
        (Dressed::Washroom, MIRROR),
        (Dressed::Washroom, TOWEL_RAIL),
        (Dressed::Store, WALL_SHELF),
        (Dressed::Cabin, PICTURE),
        (Dressed::Cabin, COAT),
    ] {
        assert!(
            counts.get(&want).copied().unwrap_or(0) >= 10,
            "{want:?}: {counts:?}"
        );
    }

    // A glass over each basin of her two barber's shops (ADR 0241).
    assert_eq!(
        counts.get(&(Dressed::Barber, MIRROR)),
        Some(&4),
        "{counts:?}"
    );

    // Her officers' cabins, a cabin by their name now, wear a cabin's dressing.
    let officers = placed
        .iter()
        .filter(|p| layout.rooms[p.room].name.ends_with("officer's cabin"))
        .count();
    assert!(officers >= 6, "{officers} pieces in her officers' cabins");

    // Dressed again, the same.
    assert_eq!(placed, self::placed(&layout));
}

/// ADR 0262: her switchboard platform was stowed as a hold, with mail sacks and crates.
#[test]
fn the_titanics_switchboard_stands_panel_by_panel_down_one_wall() {
    let layout = common::ship("titanic");
    let platform = layout
        .rooms
        .iter()
        .position(|room| room.name == "switchboard platform")
        .expect("her switchboard platform");
    let panels: Vec<glam::Vec3> = placed(&layout)
        .iter()
        .filter(|piece| piece.part == SWITCHBOARD)
        .map(|piece| {
            assert_eq!(piece.room, platform);
            piece.place.w_axis.truncate()
        })
        .collect();
    assert!(panels.len() >= 6, "{} panels", panels.len());
    let floor = drawing::axes::point_of(0.0, layout.rooms[platform].floor_height, 0.0).y;
    for pair in panels.windows(2) {
        let apart = pair[1] - pair[0];
        assert!((apart.length() - 1.0).abs() < 1e-3, "side by side: {apart}");
        assert!((pair[0].y - floor).abs() < 1e-3, "on the platform's floor");
    }
}

/// ADR 0266: her mutton store was a wooden hold, its frames bare, with mail sacks in it.
#[test]
fn her_cold_stores_are_piped_with_brine_under_their_deckheads() {
    use drawing::room_dressing::{BRINE_HIGH, BRINE_LEAST_FOOT};
    let layout = common::ship("titanic");
    let kinds = room_kinds::of(&layout, None);
    let placed = placed(&layout);
    let mut piped = vec![0; layout.rooms.len()];
    for piece in placed.iter().filter(|piece| piece.part == BRINE_COIL) {
        let room = &layout.rooms[piece.room];
        assert!(
            room_dressing::piped(kinds[piece.room], room),
            "{}",
            room.name
        );
        let foot = f64::from(piece.place.w_axis.y)
            - f64::from(drawing::axes::point_of(0.0, room.floor_height, 0.0).y);
        assert!(
            (BRINE_LEAST_FOOT..3.5 - BRINE_HIGH).contains(&foot),
            "{foot} in {}",
            room.name
        );
        assert!(piece.overhead);
        piped[piece.room] += 1;
    }
    for name in ["mutton store", "W.B. beef store", "ice store", "cold store"] {
        let room = layout
            .rooms
            .iter()
            .position(|room| room.name == name)
            .unwrap_or_else(|| panic!("her {name}"));
        assert!(piped[room] >= 4, "{} lengths in her {name}", piped[room]);
    }
    let cold = (0..layout.rooms.len())
        .filter(|&room| room_dressing::piped(kinds[room], &layout.rooms[room]))
        .count();
    let bare = (0..layout.rooms.len())
        .filter(|&room| room_dressing::piped(kinds[room], &layout.rooms[room]) && piped[room] == 0)
        .count();
    assert!(cold >= 25 && bare == 0, "{bare} of {cold} cold rooms bare");
    assert!(!room_dressing::piped(
        RoomKind::Hold,
        &sim::ship_room::ShipRoom {
            name: "thawing store".to_owned(),
            ..Default::default()
        }
    ));
}

#[test]
fn a_stateroom_a_galley_and_a_turkish_bath_are_left_to_their_own_families() {
    let layout = common::ship("titanic");
    let kinds = room_kinds::of(&layout, None);
    for (index, room) in layout.rooms.iter().enumerate() {
        let name = room.name.to_lowercase();
        // Her Turkish bath's attendants' room is a cabin, and dressed as one.
        let turkish = name.contains("turkish") && kinds[index] == RoomKind::Bath;
        if name.contains("stateroom") || name.contains("galley") || turkish {
            assert_eq!(
                room_dressing::dressed(kinds[index], room),
                None,
                "{}",
                room.name
            );
        }
    }
}
