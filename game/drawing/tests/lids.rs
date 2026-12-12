//! Her lids: her open decks and a ship under sail's waist kept from the drawn sea while clear
//! of it, and her shell closed over at her sheer; held on each lid's corners and whether it
//! shows where her node stands.

use crate::common;

use drawing::axes;
use drawing::bodywork::{self, Bodywork};
use drawing::deck_lids;
use drawing::fittings::EveryPart;
use drawing::hull_drawing::BULWARK;
use drawing::hull_shape::HullShape;
use drawing::kit_says::KitSays;
use drawing::mesh_builder::MeshBuilder;
use drawing::paint::ShipPaint;
use drawing::ship_drawing::{self, BodyScope, PAINTS};
use drawing::waist_lids;
use glam::Vec3;
use sim::ship_blocker::BlockerShape;
use sim::vec2::Vec2 as SimVec2;

#[test]
fn her_open_decks_are_lidded_and_no_room_is() {
    for ship in ["tug", "trawler", "steamer"] {
        let layout = common::ship(ship);
        let indoors = ship_drawing::indoors(&layout).unwrap();
        let tiles = deck_lids::tiles(&layout, Some(&*indoors));
        assert!(tiles.len() > 2, "{ship}'s open decks have no lids");
        for tile in &tiles {
            let middle = (tile[0] + tile[1] + tile[2] + tile[3]) * 0.25;
            assert!(
                !indoors(middle + Vec3::Y * 0.5),
                "{ship}: a lid over a room's floor"
            );
            assert!(tile[0].distance(tile[2]) <= (deck_lids::TILE * 2f64.sqrt()) as f32 + 1e-3);
        }
    }
}

/// Every lid is the one square set over its tile and stretched to it (deck_lids::square): its
/// corners, where it is drawn, are its tile's, and it faces her up.
#[test]
fn each_lid_is_drawn_over_its_tile_facing_up() {
    let (corners, triangles) = deck_lids::square();
    for ship in ["tug", "steamer"] {
        let layout = common::ship(ship);
        let indoors = ship_drawing::indoors(&layout).unwrap();
        for (lid, tile) in deck_lids::tiles(&layout, Some(&*indoors))
            .iter()
            .enumerate()
        {
            let (middle, scale) = deck_lids::placed(tile);
            let at = |corner: Vec3| middle + corner * scale;
            for corner in 0..4 {
                assert!(
                    at(corners[corner]).distance(tile[corner]) < 1e-4,
                    "{ship}: lid {lid}, corner {corner}"
                );
            }
            let a = at(corners[triangles[0] as usize]);
            let b = at(corners[triangles[1] as usize]);
            let c = at(corners[triangles[2] as usize]);
            assert!((b - a).cross(c - a).y > 0.0, "{ship}: lid {lid} faces up");
        }
    }
}

#[test]
fn a_lid_shows_only_while_its_deck_is_clear_of_the_sea() {
    let layout = common::ship("tug");
    let indoors = ship_drawing::indoors(&layout).unwrap();
    let tiles = deck_lids::tiles(&layout, Some(&*indoors));
    assert!(tiles.len() > 2);
    // Floating as loaded: her waterline on the sea's mean face.
    let afloat = Vec3::Y * -layout.structure.as_ref().unwrap().waterline_y as f32;
    let shown = tiles
        .iter()
        .filter(|tile| deck_lids::shown(tile, |p| p + afloat))
        .count();
    assert!(shown > 0, "her dry deck is the sea's");
    let sunk = Vec3::NEG_Y * 20.0;
    assert!(
        tiles
            .iter()
            .all(|tile| !deck_lids::shown(tile, |p| p + sunk)),
        "a deck under the sea kept from it"
    );
}

#[test]
fn her_waist_is_lidded_while_her_bulwark_stands_over_the_sea() {
    let shell = HullShape::of(&common::load_ship("barque"));
    let lids = waist_lids::lids(&shell);
    assert!(lids.len() > 4, "a lid each half over her waist");

    // Afloat as built, her waist's bulwark (her main deck's sheer at 0, the sea's face under
    // her waterline) stands over the sea: every lid shown.
    let afloat = Vec3::new(0.0, 1.5, 0.0);
    assert!(lids
        .iter()
        .all(|lid| waist_lids::shown(lid, |p| p + afloat)));

    // Sunk till her bulwark is under the sea: none.
    let sunk = Vec3::new(0.0, -2.0, 0.0);
    assert!(lids.iter().all(|lid| !waist_lids::shown(lid, |p| p + sunk)));
}

#[test]
fn a_steamer_has_none() {
    for name in ["steamer", "trawler"] {
        let shell = HullShape::of(&common::load_ship(name));
        assert!(waist_lids::lids(&shell).is_empty(), "{name}");
    }
}

/// Her open faces' deck planks, as triangles.
fn planks(layout: &std::sync::Arc<sim::ship_layout::ShipLayout>) -> Vec<[Vec3; 3]> {
    let mut open = MeshBuilder::new(PAINTS);
    ship_drawing::body(layout, &mut open, BodyScope::NO_KIT, None, None, None, None);
    let (vertices, paints) = open.to_mesh();
    paints[ShipPaint::Deck.index()]
        .chunks(3)
        .map(|t| [0, 1, 2].map(|i| Vec3::from(vertices[t[i] as usize].pos)))
        .collect()
}

/// The height of a triangle over a point of her plane (x and z), if it lies over it.
fn over(point: Vec3, [a, b, c]: [Vec3; 3]) -> Option<f32> {
    let d = ((b.z - c.z) * (a.x - c.x)) + ((c.x - b.x) * (a.z - c.z));
    if d.abs() < 1e-9 {
        return None;
    }

    let u = (((b.z - c.z) * (point.x - c.x)) + ((c.x - b.x) * (point.z - c.z))) / d;
    let v = (((c.z - a.z) * (point.x - c.x)) + ((a.x - c.x) * (point.z - c.z))) / d;
    let w = 1.0 - u - v;
    if u < 0.0 || v < 0.0 || w < 0.0 {
        return None;
    }

    Some((u * a.y) + (v * b.y) + (w * c.y))
}

/// Over every place a body is put down on her open decks, nothing is drawn facing up within a
/// body's height that her data does not have there: a lid at her sheer over a low working deck
/// would cut every brawler on it at the chest.
#[test]
fn no_deck_is_drawn_over_her_open_decks_at_a_bodys_height() {
    for name in ["trawler", "tug", "steamer"] {
        let layout = common::ship(name);
        let planks = planks(&layout);
        let mut standing = 0;
        for spawn in &layout.spawns {
            let mut roofed = layout.platforms.iter().any(|platform| {
                platform.height > spawn.y + 0.1 && platform.contains(spawn.x, spawn.z)
            });
            for blocker in &layout.blockers {
                let under = if blocker.shape == BlockerShape::Box {
                    spawn.x >= blocker.area.position.x
                        && spawn.x <= blocker.area.end().x
                        && spawn.z >= blocker.area.position.y
                        && spawn.z <= blocker.area.end().y
                } else {
                    SimVec2::new(spawn.x, spawn.z).distance_to(blocker.centre) <= blocker.radius
                };
                roofed |= under && blocker.top > spawn.y + 0.1;
            }
            if roofed {
                continue;
            }

            standing += 1;
            let at = axes::point(*spawn);
            for plank in &planks {
                if let Some(height) = over(at, *plank) {
                    assert!(
                        height <= at.y + 0.3 || height >= at.y + 1.8,
                        "{name}: planks drawn {} m over the deck at {spawn}",
                        height - at.y
                    );
                }
            }
        }
        assert!(standing > 0, "{name}: some of her spawns stand in the open");
    }
}

/// Her body as the game draws it (her stairs, boats and vents left to the kit), open and indoor
/// alike: its level faces a metre or more across both ways, as triangles.
fn level_sheets(layout: &std::sync::Arc<sim::ship_layout::ShipLayout>) -> Vec<[Vec3; 3]> {
    let says = KitSays::of(Some(&EveryPart));
    let furnished = says.furnished(layout);
    let scope = BodyScope {
        apart: None,
        stairs: says.stairs,
        boats: says.boats,
        vents: says.vents,
        furnished: furnished.as_ref(),
    };
    let mut body = Bodywork::of(layout, scope, None, &bodywork::threads).builder();
    let indoor = body.indoor.take();
    let mut sheets = Vec::new();
    for builder in std::iter::once(&body).chain(indoor.as_deref()) {
        let (vertices, paints) = builder.to_mesh();
        for triangle in paints.iter().flat_map(|paint| paint.chunks(3)) {
            let t = [0, 1, 2].map(|i| Vec3::from(vertices[triangle[i] as usize].pos));
            let (low, high) = (t[0].min(t[1]).min(t[2]), t[0].max(t[1]).max(t[2]));
            let across = high - low;
            if across.y < 0.01 && across.x >= 1.0 && across.z >= 1.0 {
                sheets.push(t);
            }
        }
    }
    sheets
}

/// No sheet but a deck (a lid at her sheer) lies within a bulwark's height over a deck of hers:
/// at a barque's forecastle break a lid at her waist's sheer ran across the step, a floor at
/// chest height over her main deck, through her forecastle's front wall and door.
#[test]
fn no_lid_is_drawn_within_a_bulwark_over_a_deck() {
    for name in common::FLEET {
        let layout = common::ship(name);
        for sheet in level_sheets(&layout) {
            let height = sheet[0].y as f64;
            // A deck's top, or its underside DECK_THICKNESS under it.
            let a_deck = layout.platforms.iter().any(|platform| {
                let under = platform.height - f64::from(ship_drawing::DECK_THICKNESS);
                (platform.height - height).abs() < 0.05 || (under - height).abs() < 0.05
            });
            let a_blocker = layout.blockers.iter().any(|blocker| {
                (blocker.top - height).abs() < 0.05 || (blocker.bottom - height).abs() < 0.05
            });
            if a_deck || a_blocker {
                continue;
            }

            for (u, v) in [(1.0, 1.0), (4.0, 1.0), (1.0, 4.0), (2.0, 2.0)] {
                let at = (sheet[0] * u + sheet[1] * v + sheet[2] * (6.0 - u - v)) / 6.0;
                let point = axes::to_sim(at);
                for platform in &layout.platforms {
                    let over = height - platform.height;
                    assert!(
                        !(platform.contains(point.x, point.z) && over > 0.3 && over <= BULWARK),
                        "{name}: a sheet drawn {over:.2} m over her deck at x {:.2}, z {:.2}",
                        point.x,
                        point.z
                    );
                }
            }
        }
    }
}

/// Her forecastle deck ends at its wall short of her next section, and from there to the stem
/// her lid closes her at her sheer: no slot is left open between them, down into her bow,
/// black at the foot of the wall.
#[test]
fn no_slot_opens_between_her_forecastle_and_her_bow() {
    let layout = common::ship("steamer");
    let planks = planks(&layout);
    let mut x = 19.6;
    while x < 22.0 {
        let at = axes::point_of(x, 1.8, 0.0);
        let closed = planks
            .iter()
            .any(|plank| over(at, *plank).is_some_and(|height| (height - 1.8).abs() < 0.05));
        assert!(closed, "no deck at her sheer at x {x:.1}");
        x += 0.1;
    }
}
