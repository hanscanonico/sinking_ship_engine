//! Her lids: what keeps the drawn sea off her open decks and waist while they are clear of it.

use crate::common;

use drawing::axes;
use drawing::bodywork::{self, Bodywork};
use drawing::fittings::EveryPart;
use drawing::hull_drawing::BULWARK;
use drawing::kit_says::KitSays;
use drawing::mesh_builder::MeshBuilder;
use drawing::paint::ShipPaint;
use drawing::ship_drawing::{self, BodyScope, PAINTS};
use glam::Vec3;
use sim::ship_blocker::BlockerShape;
use sim::vec2::Vec2 as SimVec2;

fn planks(layout: &std::sync::Arc<sim::ship_layout::ShipLayout>) -> Vec<[Vec3; 3]> {
    let mut open = MeshBuilder::new(PAINTS);
    ship_drawing::body(layout, &mut open, BodyScope::NO_KIT, None, None, None, None);
    let (vertices, paints) = open.to_mesh();
    paints[ShipPaint::Deck.index()]
        .chunks(3)
        .map(|t| [0, 1, 2].map(|i| Vec3::from(vertices[t[i] as usize].pos)))
        .collect()
}

/// The triangle's height over the point's x and z, if it lies over it.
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

/// A lid at her sheer over a low working deck would cut every brawler on it at the chest.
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

/// Her body's level faces so many metres or more across both ways, drawn as the game draws her.
fn level_sheets(
    layout: &std::sync::Arc<sim::ship_layout::ShipLayout>,
    least: f32,
) -> Vec<[Vec3; 3]> {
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
            if across.y < 0.01 && across.x >= least && across.z >= least {
                sheets.push(t);
            }
        }
    }
    sheets
}

/// A barque's waist lid once ran across her forecastle break, chest high over her main deck.
#[test]
fn no_lid_is_drawn_within_a_bulwark_over_a_deck() {
    for name in common::FLEET {
        let layout = common::ship(name);
        for sheet in level_sheets(&layout, 1.0) {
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

/// No black slot down into her bow between her forecastle deck's end and her lid at her sheer.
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

/// Her shell is lidded where no deck is by her sheer, and a climbing one is a deck (ADR 0412).
#[test]
fn no_lid_shows_under_her_forecastles_slope() {
    let layout = common::ship("titanic");
    let slope = layout
        .ramps
        .iter()
        .find(|ramp| drawing::stair_steps::is_deck(ramp))
        .expect("her slope");
    for sheet in level_sheets(&layout, 0.1) {
        let middle = axes::to_sim((sheet[0] + sheet[1] + sheet[2]) / 3.0);
        let along = slope.area.position.x + 0.02..slope.area.end().x - 0.02;
        let over = middle.y - slope.base();
        // A lid runs from side to side of her; the tops of the walls under the slope are short.
        let [a, b, c] = sheet.map(|corner| corner.z);
        let broad = a.max(b).max(c) - a.min(b).min(c) > 4.0;
        assert!(
            !(broad && along.contains(&middle.x) && (0.01..0.7).contains(&over)),
            "a lid at {middle:?}"
        );
    }
}
