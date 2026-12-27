//! Her working spaces stowed (ADR 0046).

use crate::common;
use drawing::part_kit::EveryPart;

use drawing::fittings::{Fittings, Indoors};
use drawing::hold_dressing::{self, Piece, Stowage};
use drawing::survey::Survey;
use drawing::{room_kinds, stowed};
use sim::rect2::Rect2;
use sim::ship_layout::ShipLayout;
use sim::sinking::cell_map::CellMap;
use sim::vec2::Vec2;
use std::collections::BTreeMap;
use std::sync::Arc;

fn indoors(layout: &ShipLayout) -> Indoors<'static> {
    let cells = CellMap::new(layout.structure.clone().expect("a structure"));
    Arc::new(move |point: glam::Vec3| cells.cell_at(drawing::axes::to_sim(point)) != CellMap::NONE)
}

fn pieces(layout: &Arc<ShipLayout>) -> Vec<Piece> {
    let inside = indoors(layout);
    hold_dressing::placements(&Survey::new(layout), &*inside, &[])
}

fn tally(name: &str) -> BTreeMap<(Stowage, &'static str), usize> {
    let layout = common::ship(name);
    let kinds = room_kinds::of(&layout, None);
    let mut counts = BTreeMap::new();
    for piece in pieces(&layout) {
        let room = &layout.rooms[piece.room];
        let stowage = hold_dressing::stowage(&layout, room, kinds[piece.room]).expect("stowed");
        *counts.entry((stowage, piece.part)).or_insert(0) += 1;
    }
    counts
}

fn of(counts: &BTreeMap<(Stowage, &'static str), usize>, stowage: Stowage, part: &str) -> usize {
    counts
        .iter()
        .filter(|((s, p), _)| *s == stowage && *p == part)
        .map(|(_, n)| n)
        .sum()
}

#[test]
fn her_working_spaces_are_stowed() {
    let mut told = Vec::new();
    for name in ["trawler", "steamer", "barque", "ferry", "tug", "freighter"] {
        let counts = tally(name);
        let total: usize = counts.values().sum();
        println!("{name}: {total} pieces {counts:?}");
        told.push((name, counts, total));
    }
    let get = |name: &str| &told.iter().find(|(n, _, _)| *n == name).unwrap().1;
    let trawler = get("trawler");
    assert!(
        of(trawler, Stowage::Fish, hold_dressing::STANCHION) >= 6,
        "the trawler's stanchions"
    );
    assert!(
        of(trawler, Stowage::Fish, hold_dressing::HEAP) >= 4,
        "the trawler's pounds of ice"
    );
    assert!(
        of(trawler, Stowage::Fish, hold_dressing::CRATE) >= 12,
        "the trawler's fish boxes"
    );
    let steamer = get("steamer");
    assert!(
        of(steamer, Stowage::Cargo, hold_dressing::CRATE) > 0,
        "the steamer's cargo"
    );
    let barque = get("barque");
    assert!(
        of(barque, Stowage::Cargo, hold_dressing::CRATE) > 0,
        "the barque's hold"
    );
    assert!(
        of(barque, Stowage::Sails, hold_dressing::BUNDLE) > 0,
        "the barque's sail locker"
    );
    assert!(
        of(barque, Stowage::Chests, hold_dressing::CRATE) > 0,
        "the barque's sea chests"
    );
    let ferry = get("ferry");
    assert!(
        of(ferry, Stowage::Cars, hold_dressing::CHAIN) >= 10,
        "the ferry's lashing chains"
    );
    assert!(
        of(&tally("titanic"), Stowage::Coal, hold_dressing::COAL) > 0,
        "the Titanic's bunkers"
    );
    // Her middle hold is opened as a room of hers (ADR 0117).
    assert!(
        of(get("freighter"), Stowage::Cargo, hold_dressing::CRATE) > 0,
        "the freighter's hold"
    );
}

/// Traced a frame at a time, no strip's own sides were long enough to stow against (ADR 0412).
#[test]
fn a_hold_traced_in_strips_is_stowed() {
    let layout = common::ship("titanic");
    let pieces = pieces(&layout);
    for hold in ["No. 2 hold, tank top", "No. 3 hold, tank top"] {
        let of_it = |room: usize| layout.rooms[room].name.starts_with(hold);
        let strips = (0..layout.rooms.len()).filter(|&room| of_it(room));
        assert!(strips.count() > 4, "{hold} is one room");
        let stowed: Vec<&Piece> = pieces.iter().filter(|piece| of_it(piece.room)).collect();
        assert!(stowed.len() >= 30, "{hold}: {} pieces", stowed.len());
    }
}

/// The middle of each piece's foot is what is kept out of them.
#[test]
fn every_piece_keeps_clear_of_her_ways() {
    for name in ["trawler", "steamer", "barque", "ferry", "tug", "freighter"] {
        let layout = common::ship(name);
        for piece in pieces(&layout) {
            let room = &layout.rooms[piece.room];
            let at = piece.place.w_axis;
            let foot = Vec2::new(at.x as f64, at.z as f64);
            assert!(
                room.area.grow(0.6).has_point(foot),
                "{name}: {} out of {}",
                piece.part,
                room.name
            );
            assert!(
                (at.y as f64) >= room.floor_height - 0.01,
                "{name}: {} under {}'s floor",
                piece.part,
                room.name
            );
            for ramp in &layout.ramps {
                // Where it stands a man's height over them, crates are stowed under a stair.
                let (area, end) = (ramp.area, ramp.area.end());
                let over = ramp.height_at(
                    foot.x.clamp(area.position.x, end.x),
                    foot.y.clamp(area.position.y, end.y),
                ) - room.floor_height;
                if (-0.1..hold_dressing::STAIR_OVER).contains(&over)
                    && area.intersects(room.area, false)
                {
                    assert!(
                        !area.grow(hold_dressing::STAIR_CLEAR - 0.1).has_point(foot),
                        "{name}: {} on a stair in {}",
                        piece.part,
                        room.name
                    );
                }
            }
            if let Some(structure) = &layout.structure {
                for opening in &structure.openings {
                    if opening.facing() == 1
                        && (opening.centre.y - room.floor_height).abs() < 0.3
                        && opening.kind == sim::sinking::ship_opening::OpeningKind::Hatch
                    {
                        let hole = Rect2::from_xywh(
                            opening.centre.x - opening.size.x * 0.5,
                            opening.centre.z - opening.size.z * 0.5,
                            opening.size.x,
                            opening.size.z,
                        );
                        assert!(
                            !hole.has_point(foot),
                            "{name}: {} over {} in {}",
                            piece.part,
                            opening.name,
                            room.name
                        );
                    }
                }
            }
        }
    }
}

/// Her orlop's holds are 1.94 m high: no room for a stack of three crates, room for two (ADR 0242).
#[test]
fn a_hold_under_a_low_deckhead_is_stowed_as_high_as_it_allows() {
    let layout = common::ship("titanic");
    let stowed = pieces(&layout);
    let (mut low, mut crates) = (0, 0);
    for (index, room) in layout.rooms.iter().enumerate() {
        if !room.name.contains("baggage room") || room.area.size.x.min(room.area.size.y) < 3.0 {
            continue;
        }
        let middle = room.area.get_center();
        let deckhead = drawing::machinery::deckhead(&layout, middle, room.floor_height);
        assert!(deckhead - room.floor_height < 1.95, "{}", room.name);
        let goods: Vec<&Piece> = stowed.iter().filter(|piece| piece.room == index).collect();
        assert!(!goods.is_empty(), "{} is empty", room.name);
        for piece in goods {
            if piece.part == hold_dressing::CRATE {
                let top = piece.place.w_axis.y + piece.place.y_axis.length() * 0.6;
                assert!((top as f64) < deckhead - 0.05, "{}: {top}", room.name);
                crates += 1;
            }
        }
        low += 1;
    }
    assert!(low >= 2, "{low} baggage rooms");
    assert!(crates >= 2, "{crates} crates in them");
}

/// Clear before her door aft, and under her hatch.
#[test]
fn the_trawlers_hold_keeps_its_alley() {
    let layout = common::ship("trawler");
    let hold = layout
        .rooms
        .iter()
        .position(|r| r.name == "fish hold")
        .unwrap();
    let door = Rect2::from_xywh(-3.1, -0.55, 1.3, 1.1);
    let alley = Rect2::from_xywh(-3.0, -1.2, 8.9, 2.4);
    for piece in pieces(&layout).iter().filter(|p| p.room == hold) {
        let at = piece.place.w_axis;
        let foot = Vec2::new(at.x as f64, at.z as f64);
        assert!(!door.has_point(foot), "{} before the door", piece.part);
        assert!(
            !alley.has_point(foot),
            "{} in the alley at {foot:?}",
            piece.part
        );
    }
}

#[test]
fn the_same_every_time() {
    for name in ["trawler", "barque"] {
        let layout = common::ship(name);
        let a = pieces(&layout);
        let b = pieces(&layout);
        assert_eq!(format!("{a:?}"), format!("{b:?}"), "{name}");
        let mut fittings = Fittings::new(&EveryPart, &layout, Some(indoors(&layout)));
        fittings.family = "HoldDressing";
        hold_dressing::dress(&mut fittings);
        assert_eq!(fittings.placements.len(), a.len(), "{name}");
        for placement in &fittings.placements {
            assert!(placement.place.is_finite());
            assert!(
                placement.place.determinant() > 0.0,
                "{} mirrored",
                placement.part
            );
        }
    }
}

/// ADR 0486: laid again by `cargo run -p drawing --example stows -- --write`.
#[test]
fn her_data_holds_her_goods_where_they_are_drawn() {
    for name in common::FLEET {
        let layout = common::ship(name);
        let laid = stowed::laid(&layout);
        assert_eq!(laid.len(), layout.stows.len(), "{name}: goods laid, held");
        for (laid, held) in laid.iter().zip(&layout.stows) {
            let same = laid.area.position.distance_to(held.area.position) < 1e-3
                && laid.area.size.distance_to(held.area.size) < 1e-3
                && laid.bottom == held.bottom
                && laid.top == held.top;
            assert!(same, "{name}: {laid:?} laid, {held:?} held");
        }
    }
}

/// Every crate drawn is within a solid, or low enough to step over.
#[test]
fn a_body_walks_into_no_crate() {
    for name in ["steamer", "titanic", "trawler", "tug"] {
        let layout = common::ship(name);
        for piece in stowed::drawn(&layout) {
            let at = piece.place.transform_point3(glam::Vec3::new(0.0, 0.3, 0.0));
            let floor = layout.rooms[piece.room].floor_height;
            if piece.part != hold_dressing::CRATE || f64::from(at.y) < floor + stowed::LEAST {
                continue;
            }
            let middle = Vec2::new(f64::from(at.x), f64::from(at.z));
            let held = layout.stows.iter().any(|stow| {
                stow.area.has_point(middle)
                    && stow.bottom < floor + 0.1
                    && f64::from(at.y) < stow.top
            });
            assert!(
                held,
                "{name}: a crate at {at} in {}",
                layout.rooms[piece.room].name
            );
        }
    }
}

/// The Titanic's G deck stores: walls 6 cm thick that end at their corners, piers proud of them.
#[test]
fn a_store_within_thin_walls_is_stowed_and_its_doorway_left_clear() {
    let layout = common::ship("titanic");
    let stowed = pieces(&layout);
    let held = |name: &str| -> Vec<Vec2> {
        let index = layout
            .rooms
            .iter()
            .position(|room| room.name == name)
            .unwrap_or_else(|| panic!("no {name}"));
        stowed
            .iter()
            .filter(|piece| piece.room == index)
            .map(|piece| Vec2::new(piece.place.w_axis.x as f64, piece.place.w_axis.z as f64))
            .collect()
    };
    for name in [
        "egg store",
        "thawing store",
        "milk and butter store",
        "ice store",
    ] {
        let goods = held(name).len();
        assert!(goods >= 3, "{name} holds {goods} pieces");
    }

    // The egg store's door is in its forward wall, 1.1 m wide.
    let before_its_door = Rect2::from_xywh(-74.7, -6.3, 1.15, 1.15);
    for foot in held("egg store") {
        assert!(!before_its_door.has_point(foot), "goods at {foot:?}");
    }
}

const CRATE_HIGH: f32 = 0.6;
/// A shelf's half length and a piece's, in plan.
const UNDER_A_SHELF: f32 = 1.1;

/// Her provision stores named as service rooms (ADR 0256): the room dressing shelves their walls.
#[test]
fn a_provision_store_is_stowed_under_its_shelves() {
    let layout = common::ship("titanic");
    let stowed = pieces(&layout);
    let inside = indoors(&layout);
    let shelves: Vec<_> =
        drawing::room_dressing::placements(&Survey::new(&layout), Some(&*inside), None)
            .into_iter()
            .filter(|placed| placed.part == drawing::room_dressing::WALL_SHELF)
            .collect();
    let (mut stores, mut held) = (0, 0);
    let mut near = 0;
    for (index, room) in layout.rooms.iter().enumerate() {
        if !room_kinds::says(&room.name, room_kinds::Says::Provisions) {
            continue;
        }
        let goods: Vec<&Piece> = stowed.iter().filter(|piece| piece.room == index).collect();
        if room.area.size.x.min(room.area.size.y) > 2.5 {
            // One may be a whole stack under a tarpaulin.
            assert!(!goods.is_empty(), "{} is empty", room.name);
            held += goods.len();
            stores += 1;
        }
        for shelf in shelves.iter().filter(|shelf| shelf.room == index) {
            let foot = shelf.place.w_axis.y;
            for piece in &goods {
                let at = piece.place.w_axis;
                let apart = (at.x - shelf.place.w_axis.x).hypot(at.z - shelf.place.w_axis.z);
                if apart < UNDER_A_SHELF {
                    near += 1;
                    let top = at.y + piece.place.y_axis.length() * CRATE_HIGH;
                    assert!(
                        top < foot,
                        "{}: {} up to {top}, a shelf at {foot}",
                        room.name,
                        piece.part
                    );
                }
            }
        }
    }
    println!("{stores} provision stores, {near} pieces by a shelf");
    assert!(stores >= 4, "{stores} provision stores");
    assert!(held >= 3 * stores, "{held} pieces in {stores} stores");
}

/// Her house on the boat deck: roofed by a slab, its door in a side with the open deck beyond.
#[test]
fn the_deck_chair_store_holds_folded_chairs_clear_of_its_door() {
    let layout = common::ship("titanic");
    let index = layout
        .rooms
        .iter()
        .position(|room| room.name == "deck chair store")
        .expect("a deck chair store");
    let room = &layout.rooms[index];
    let door = layout
        .structure
        .as_ref()
        .expect("a structure")
        .openings
        .iter()
        .find(|opening| opening.name == "door_deck_chair_store_sky_0")
        .expect("its door");
    let before = Rect2::from_xywh(
        door.centre.x - 1.0,
        door.centre.z - door.size.z * 0.5,
        2.0,
        door.size.z,
    );
    let stacks: Vec<Piece> = pieces(&layout)
        .into_iter()
        .filter(|piece| piece.room == index)
        .collect();
    assert!(stacks.len() >= 4, "{} stacks", stacks.len());
    for stack in &stacks {
        assert_eq!(stack.part, hold_dressing::CHAIRS);
        let foot = Vec2::new(stack.place.w_axis.x as f64, stack.place.w_axis.z as f64);
        assert!(room.area.has_point(foot), "a stack at {foot:?}");
        assert!(
            !before.grow(0.35).has_point(foot),
            "a stack before its door, at {foot:?}"
        );
    }
}

/// ADR 0267: her mutton store held mail sacks and coils of rope.
#[test]
fn her_meat_hangs_from_rails_under_the_deckhead_clear_of_the_floor() {
    use hold_dressing::{CARCASS, CARCASS_LONG, MEAT_RAIL, RAIL_UNDER};
    let layout = common::ship("titanic");
    let kinds = room_kinds::of(&layout, None);
    let mut hung = vec![(0, 0); layout.rooms.len()];
    for piece in pieces(&layout) {
        if piece.part != CARCASS && piece.part != MEAT_RAIL {
            continue;
        }
        let room = &layout.rooms[piece.room];
        assert_eq!(
            hold_dressing::stowage(&layout, room, kinds[piece.room]),
            Some(Stowage::Meat),
            "{}",
            room.name
        );
        let floor = drawing::axes::point_of(0.0, room.floor_height, 0.0).y;
        let over = f64::from(piece.place.w_axis.y - floor);
        if piece.part == MEAT_RAIL {
            hung[piece.room].0 += 1;
            assert!(
                over >= 2.0 - RAIL_UNDER,
                "a rail {over} up in {}",
                room.name
            );
        } else {
            hung[piece.room].1 += 1;
            let foot = over - CARCASS_LONG * f64::from(hold_dressing::hung_scale(&room.name));
            assert!(
                foot > 0.3,
                "a carcass {foot} over the floor of {}",
                room.name
            );
        }
    }
    for name in [
        "mutton store",
        "W.B. beef store",
        "E.B. beef store",
        "poultry and game store",
    ] {
        let room = layout
            .rooms
            .iter()
            .position(|room| room.name == name)
            .unwrap_or_else(|| panic!("her {name}"));
        let (rails, carcasses) = hung[room];
        assert!(
            rails >= 2 && carcasses > rails,
            "{name}: {rails} rails, {carcasses} hung"
        );
    }
    for (index, room) in layout.rooms.iter().enumerate() {
        let meat = hold_dressing::stowage(&layout, room, kinds[index]) == Some(Stowage::Meat);
        assert!(meat || hung[index] == (0, 0), "{}", room.name);
    }
    for name in common::FLEET.iter().filter(|name| **name != "titanic") {
        let layout = common::ship(name);
        if layout.structure.is_none() {
            continue;
        }
        assert!(pieces(&layout).iter().all(|p| p.part != CARCASS), "{name}");
    }
}
