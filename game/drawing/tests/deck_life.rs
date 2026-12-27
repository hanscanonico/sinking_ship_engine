//! What lies about her decks and flies over them (DeckLife, flags), held to her data.

use crate::common;
use drawing::rig_line::LineKind;
use drawing::sorting;

use drawing::deck_life::Placed;
use drawing::flag_pictures::Picture;
use drawing::flags::{self, Hold};
use drawing::gulls::{self, Sitting};
use drawing::ship_looks::{self, Trade};
use drawing::survey::Survey;
use drawing::{axes, cover, deck_life as life};
use sim::rect2::Rect2;
use sim::ship_blocker::{BlockerShape, ShipBlocker};
use sim::ship_layout::ShipLayout;
use sim::sinking::cell_map::CellMap;
use sim::vec2::Vec2;
use std::sync::Arc;

type Sorting = Arc<dyn Fn(glam::Vec3) -> bool + Send + Sync>;

fn sorting(layout: &Arc<ShipLayout>) -> Sorting {
    sorting::indoors(layout).unwrap_or_else(|| Arc::new(|_| false))
}

fn placements(layout: &Arc<ShipLayout>) -> Vec<Placed> {
    let survey = Survey::new(layout);
    life::placements(layout, &*sorting(layout), &[], survey.shell())
}

/// `flat_deck`, staged by the tests alone, has no trade.
fn traders() -> impl Iterator<Item = &'static str> {
    common::FLEET
        .into_iter()
        .filter(|ship| ship_looks::of(ship).trade != Trade::None)
}

fn plan_of(blocker: &ShipBlocker) -> Rect2 {
    if blocker.shape == BlockerShape::Cylinder {
        Rect2::new(blocker.centre, Vec2::new(0.0, 0.0)).grow(blocker.radius)
    } else {
        blocker.area
    }
}

fn count(placed: &[Placed], part: &str) -> usize {
    placed.iter().filter(|p| p.part == part).count()
}

#[test]
fn a_gull_sits_and_flies_off_outside_her_rooms() {
    for ship in traders() {
        let layout = common::ship(ship);
        let cells = layout.structure.clone().map(CellMap::new);
        let indoors = |at: glam::Vec3| cover::covered(cells.as_ref(), axes::to_sim(at));
        let perches = gulls::perches(&layout, 1.0);
        println!("{ship}: {} on her rails", perches.len());
        assert!(perches.len() >= 2, "{ship}: {} on her rails", perches.len());
        for perch in perches {
            for tenth in 0..110 {
                let gone = Sitting::Gone(tenth as f32 * 0.1);
                let bird = perch.seen(glam::Mat4::IDENTITY, gone, 0.0).flying.unwrap();
                let at = bird.body.w_axis.truncate();
                assert!(
                    !indoors(at),
                    "{ship}: from {} at {at}, in a room",
                    perch.feet
                );
            }
        }
    }
}

#[test]
fn every_ship_has_her_trades_things_about_her() {
    for ship in traders() {
        let layout = common::ship(ship);
        let placed = placements(&layout);
        let mut parts: Vec<&str> = placed.iter().map(|p| p.part).collect();
        parts.sort_unstable();
        parts.dedup();
        let said: Vec<String> = parts
            .iter()
            .map(|part| format!("{} {part}", count(&placed, part)))
            .collect();
        println!("{ship}: {}", said.join(", "));
        let lying = placed.iter().filter(|p| p.tall > 0.0).count();
        assert!(lying >= 4, "{ship}: {lying} things on her decks");
        assert!(count(&placed, life::STAFF) >= 1, "{ship}: no ensign staff");
    }
    for (ship, part) in [
        ("trawler", life::NET.part),
        ("tug", life::FENDER),
        ("titanic", life::CHAIR.part),
        ("ferry", life::SEARCH_LIGHT),
        ("freighter", life::SIGNAL_MAST),
    ] {
        assert!(
            count(&placements(&common::ship(ship)), part) > 0,
            "{ship}: no {part}"
        );
    }
}

/// ADR 0280: laid again by `cargo run -p drawing --example wares -- --write`.
#[test]
fn her_data_holds_her_wares_where_they_are_laid() {
    for ship in traders() {
        let layout = common::ship(ship);
        let laid = life::laid_wares(&layout);
        let held: Vec<_> = (layout.props.iter())
            .filter(|prop| life::is_ware(&prop.kind))
            .collect();
        assert!(!laid.is_empty(), "{ship}: no wares");
        assert_eq!(laid.len(), held.len(), "{ship}: wares laid and held");
        for (laid, held) in laid.iter().zip(held) {
            let same = laid.kind == held.kind
                && laid.pos.distance_to(held.pos) < 1e-3
                && laid.half.distance_to(held.half) < 1e-3
                && (laid.radius - held.radius).abs() < 1e-3;
            assert!(same, "{ship}: {laid:?} laid, {held:?} held");
        }
    }
}

#[test]
fn nothing_lies_in_her_solids_on_a_start_nor_on_another() {
    for ship in traders() {
        let layout = common::ship(ship);
        let placed = placements(&layout);
        let lying: Vec<&Placed> = placed.iter().filter(|p| p.tall > 0.0).collect();
        for (index, piece) in lying.iter().enumerate() {
            let at = piece.footprint.get_center();
            let inner = piece.footprint.grow(-0.02);
            for blocker in &layout.blockers {
                let over =
                    blocker.top > piece.height + 0.02 && blocker.bottom < piece.height + piece.tall;
                assert!(
                    !over || !plan_of(blocker).intersects(inner, false),
                    "{ship}: {} in {:?} at {at:?}",
                    piece.part,
                    blocker.name
                );
            }
            for spawn in &layout.spawns {
                let near = (spawn.y - piece.height).abs() < 0.5
                    && piece
                        .footprint
                        .grow(0.5)
                        .has_point(Vec2::new(spawn.x, spawn.z));
                assert!(!near, "{ship}: {} on a start at {at:?}", piece.part);
            }
            for other in &lying[..index] {
                let level = (other.height - piece.height).abs() < 0.5;
                assert!(
                    !level || !other.footprint.intersects(piece.footprint, false),
                    "{ship}: {} in {} at {at:?}",
                    piece.part,
                    other.part
                );
            }
        }
    }
}

#[test]
fn every_ship_flies_her_ensign_at_her_stern() {
    for ship in traders() {
        let layout = common::ship(ship);
        let cloths = flags::cloths(&layout, Some(&*sorting(&layout)));
        let hung = cloths.iter().filter(|c| c.hold != Hold::Staff).count();
        println!("{ship}: {} cloths, {hung} on lines", cloths.len());
        let wanted = if ship == "titanic" {
            Picture::BlueEnsign
        } else {
            Picture::RedEnsign
        };
        let ensign = cloths
            .iter()
            .find(|c| c.picture == wanted)
            .unwrap_or_else(|| panic!("{ship}: no ensign"));
        let aft = layout
            .platforms
            .iter()
            .map(|p| p.area.position.x)
            .fold(0.0, f64::min);
        assert!(
            (ensign.edge[0].x as f64 - aft).abs() < 4.0,
            "{ship}: her ensign at {:?}, her stern at {aft}",
            ensign.edge[0]
        );
        assert!(cloths.iter().all(|c| c.edge.iter().all(|e| e.is_finite())));
    }
}

#[test]
fn pleasure_boats_are_dressed_overall_and_working_ones_hang_their_washing() {
    for ship in ["steamer", "ferry"] {
        let layout = common::ship(ship);
        let lines = flags::lines(&layout, Some(&*sorting(&layout)));
        assert!(lines.len() >= 2, "{ship}: {} strings", lines.len());
        assert!(lines.iter().all(|l| l.kind == LineKind::Bunting));
    }
    for ship in ["barque", "trawler"] {
        let layout = common::ship(ship);
        let lines = flags::lines(&layout, Some(&*sorting(&layout)));
        assert_eq!(lines.len(), 1, "{ship}: no washing line");
        assert_eq!(lines[0].kind, LineKind::Washing);
    }
}
