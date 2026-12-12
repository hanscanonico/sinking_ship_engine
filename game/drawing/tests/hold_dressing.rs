//! Her working spaces stowed (ADR 0046): a fish hold's pounds, a hold's cargo, a bunker's coal,
//! a sail locker's sails, a car deck's chains and chocks, a crew's sea chests; along the walls,
//! clear of her doorways, stairs, hatches and rails, on her floors, the same every time.

use crate::common;

use drawing::fittings::{EveryPart, Fittings, Indoors};
use drawing::hold_dressing::{self, Piece, Stowage};
use drawing::room_kinds;
use drawing::survey::Survey;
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

/// How many pieces of each part a ship's rooms of each stowage hold.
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

/// Each ship's working spaces stowed with what they held: told per ship.
#[test]
fn her_working_spaces_are_stowed() {
    let mut told = Vec::new();
    for name in [
        "trawler",
        "steamer",
        "barque",
        "ferry",
        "tug",
        "small_titanic",
        "freighter",
    ] {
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
    let small = get("small_titanic");
    assert!(
        of(small, Stowage::Coal, hold_dressing::HEAP) > 0,
        "the small Titanic's bunkers"
    );
    // The freighter's middle hold, opened as a room of hers (ADR 0117), holds her cargo.
    assert!(
        of(get("freighter"), Stowage::Cargo, hold_dressing::CRATE) > 0,
        "the freighter's hold"
    );
}

/// Every piece stands in its room, over her floor, clear of her stairs, the hatches in her
/// floors, her doorways and her rails: the middle of each piece's foot kept out of them.
#[test]
fn every_piece_keeps_clear_of_her_ways() {
    for name in [
        "trawler",
        "steamer",
        "barque",
        "ferry",
        "tug",
        "small_titanic",
        "freighter",
    ] {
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
                let low = ramp.start_height.min(ramp.end_height);
                let high = ramp.start_height.max(ramp.end_height);
                if low < room.floor_height + hold_dressing::STAIR_OVER
                    && high > room.floor_height - 0.1
                    && ramp.area.intersects(room.area, false)
                {
                    assert!(
                        !ramp
                            .area
                            .grow(hold_dressing::STAIR_CLEAR - 0.1)
                            .has_point(foot),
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

/// Nothing stands in the trawler's fish hold within a body's reach of the door aft it is
/// entered by, nor in the middle of her hold, where her hatch is over it.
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

/// The same pieces every time, set down as HoldDressing within ShipFittings.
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
