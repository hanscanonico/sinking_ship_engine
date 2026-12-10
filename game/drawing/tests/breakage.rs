//! What breaks leaves drawn (Unity's BreakageTests, the Godot game's test_railing_remains and
//! test_deck_wreck): a broken railing span's remains (`railing_remains`), and a collapsing deck
//! in pieces (`DeckWreck`).

use crate::sinking_common;

use drawing::deck_wreck::{self, DeckWreck};
use drawing::drawn_apart::DrawnApart;
use drawing::mesh_builder::MeshBuilder;
use drawing::railing_remains;
use drawing::ship_drawing;
use sim::ship_layout::ShipLayout;
use sim::ship_platform::ShipPlatform;
use sim::vec2::Vec2;
use sim::vec3::Vec3;
use std::collections::HashSet;
use std::sync::Arc;

fn layout(ship: &str, seed: &str) -> Arc<ShipLayout> {
    Arc::clone(&sinking_common::sim(ship, seed).0.ship)
}

fn corners(mesh: &MeshBuilder) -> Vec<Vec3> {
    mesh.to_mesh()
        .0
        .iter()
        .map(|vertex| {
            Vec3::new(
                vertex.pos[0] as f64,
                vertex.pos[1] as f64,
                vertex.pos[2] as f64,
            )
        })
        .collect()
}

/// A span's end hangs on its post while a span beside it stands, and snaps off once that one
/// has gone too.
#[test]
fn a_railing_end_is_held_only_while_the_span_beside_it_stands() {
    let layout = layout("steamer", "1701");
    let railings = &layout.railings;
    let mut found = 0;
    for index in 0..railings.len() {
        for other in 0..railings.len() {
            let beside = &railings[other];
            if other == index
                || beside.platform != railings[index].platform
                || !(beside.to == railings[index].from || beside.from == railings[index].from)
            {
                continue;
            }

            found += 1;
            assert_eq!(
                railing_remains::held(&layout, index, &HashSet::from([index])) & 1,
                1,
                "held on the post it shares"
            );
            let both: HashSet<usize> = (0..railings.len())
                .filter(|&each| {
                    railings[each].from == railings[index].from
                        || railings[each].to == railings[index].from
                })
                .chain([index])
                .collect();
            assert_eq!(
                railing_remains::held(&layout, index, &both) & 1,
                0,
                "snapped once every span there has gone"
            );
        }
    }

    assert!(found > 0, "the steamer has spans sharing posts");
}

/// No span's remains reach further into the gap than a stub and its torn shreds, nor stand
/// inboard of its line: nothing seems to bar the way the rules leave open.
#[test]
fn a_railings_remains_keep_out_of_the_gap() {
    let layout = layout("steamer", "1701");
    for (index, railing) in layout.railings.iter().enumerate() {
        for held in [0, 3] {
            let mut mesh = MeshBuilder::new(ship_drawing::PAINTS);
            railing_remains::draw(&mut mesh, &layout, index, held, 1.0);
            let span = railing.to - railing.from;
            let length = span.length();
            let along = span / length;
            let outward = railing_remains::outward(&layout, railing);
            let reach = railing_remains::reach(railing) + railing_remains::SHRED + 0.05;
            let deck = layout.platforms[railing.platform as usize].height;
            for corner in corners(&mesh) {
                let flat = Vec2::new(corner.x, corner.z) - railing.from;
                let at = flat.dot(along);
                assert!(
                    at <= reach || at >= length - reach,
                    "railing {index} reaches {at} into its {length} m span"
                );
                assert!(flat.dot(outward) > -0.06, "railing {index} stands inboard");
                assert!(
                    corner.y < deck + 1.05,
                    "railing {index} stands over a railing's height"
                );
            }
        }
    }
}

/// A broken span leaves its remains in the railings' mesh where its rails were.
#[test]
fn a_broken_span_leaves_remains() {
    let layout = layout("steamer", "1701");
    let mut whole = MeshBuilder::new(ship_drawing::PAINTS);
    ship_drawing::railings(&mut whole, &layout, 1.0, &HashSet::new());
    let mut broken = MeshBuilder::new(ship_drawing::PAINTS);
    ship_drawing::railings(&mut broken, &layout, 1.0, &HashSet::from([0]));
    assert_ne!(
        broken.to_mesh().0.len(),
        whole.to_mesh().0.len(),
        "the span's rails are gone"
    );
    let mut only = MeshBuilder::new(ship_drawing::PAINTS);
    let held = railing_remains::held(&layout, 0, &HashSet::from([0]));
    railing_remains::draw(&mut only, &layout, 0, held, 1.0);
    assert!(!only.is_empty(), "and something of it is left");
}

fn collapsing(ship: &str, seed: &str) -> (Arc<ShipLayout>, Vec<ShipPlatform>) {
    let (config, schedule) = sinking_common::sim(ship, seed);
    let apart = DrawnApart::of(&config.ship, Some(&schedule));
    let platforms = apart
        .collapses
        .keys()
        .map(|&platform| config.ship.platforms[platform].clone())
        .collect();
    (Arc::clone(&config.ship), platforms)
}

/// The shards and the rim between them cover the deck once, and no more: the shards are its
/// inside cut on jagged lines.
#[test]
fn the_shards_tile_the_decks_inside() {
    let mut decks = 0;
    let (_, platforms) = collapsing("steamer", "2");
    for platform in &platforms {
        let wreck = DeckWreck::new(platform);
        if !wreck.breaks {
            continue;
        }

        decks += 1;
        assert_eq!(
            wreck.outlines.len(),
            3,
            "after, forward port and forward starboard"
        );
        let mut area = 0.0;
        for outline in &wreck.outlines {
            for (a, b, c) in deck_wreck::triangulate(outline) {
                area += (outline[b] - outline[a])
                    .cross(outline[c] - outline[a])
                    .abs()
                    * 0.5;
            }
        }

        let whole = platform.area;
        let inner = (whole.size.x - (2.0 * deck_wreck::RIM))
            * (whole.size.y - (2.0 * (deck_wreck::RIM + deck_wreck::GAP)));
        assert!(
            (area - inner).abs() <= inner * 0.001,
            "{}'s shards cover its inside: {area} of {inner}",
            platform.name
        );
    }

    assert!(decks > 0, "the steamer has a deck that breaks up");
}

/// Wherever a shard comes to rest it lies within a plank and a little of the floor beneath,
/// inside the deck's own area: wreckage on the floor, never through it.
#[test]
fn the_shards_land_on_the_floor_beneath() {
    for seed in ["2", "42"] {
        let (layout, platforms) = collapsing("steamer", seed);
        for platform in &platforms {
            let wreck = DeckWreck::new(platform);
            let floor = deck_wreck::floor_beneath(&layout, platform);
            let down = deck_wreck::wrecked(platform, floor, 1.0);
            for (index, outline) in wreck.outlines.iter().enumerate() {
                let rest = down * wreck.rests[index];
                for point in outline {
                    for height in [platform.height, platform.height - deck_wreck::PLANK] {
                        let lies = rest * Vec3::new(point.x, height, point.y);
                        let named =
                            format!("the steamer's ({seed}) {} shard {index}", platform.name);
                        assert!(lies.y > floor - 0.01, "{named} sinks through the floor");
                        assert!(lies.y < floor + 0.35, "{named} stands off the floor");
                        assert!(
                            platform
                                .area
                                .grow(0.05)
                                .has_point(Vec2::new(lies.x, lies.z)),
                            "{named} lies outside its room"
                        );
                    }
                }
            }
        }
    }
}

/// The shards hold together till halfway down, then come apart to lie where they rest.
#[test]
fn the_shards_come_apart_from_halfway_down() {
    assert_eq!(DeckWreck::apart(0.0), 0.0);
    assert_eq!(DeckWreck::apart(deck_wreck::BREAK_AT), 0.0);
    assert!((DeckWreck::apart(0.75) - 0.5).abs() < 1e-9);
    assert_eq!(DeckWreck::apart(1.0), 1.0);
}

/// The torn ends left on the walls lie under the deck's height, which the rules no longer
/// have, and jut no further than over its room.
#[test]
fn the_torn_ends_stay_under_the_deck() {
    let (_, platforms) = collapsing("steamer", "2");
    for platform in &platforms {
        let wreck = DeckWreck::new(platform);
        if !wreck.breaks {
            continue;
        }

        let mut torn = MeshBuilder::new(ship_drawing::PAINTS);
        wreck.draw_torn(&mut torn);
        assert!(!torn.is_empty(), "{} leaves torn ends", platform.name);
        for corner in corners(&torn) {
            assert!(
                corner.y < platform.height - deck_wreck::PLANK + 0.05,
                "{}'s torn end stands where the deck was",
                platform.name
            );
            assert!(
                platform
                    .area
                    .grow(deck_wreck::RIM + 0.05)
                    .has_point(Vec2::new(corner.x, corner.z)),
                "{}'s torn end juts out of its room",
                platform.name
            );
        }
    }
}

/// Every piece of a deck that breaks up draws something: the rim, each shard and the loose
/// planks.
#[test]
fn every_piece_of_a_wreck_is_drawn() {
    let (_, platforms) = collapsing("steamer", "2");
    for platform in &platforms {
        let wreck = DeckWreck::new(platform);
        let mut rim = MeshBuilder::new(ship_drawing::PAINTS);
        wreck.draw_rim(&mut rim);
        assert!(!rim.is_empty(), "{}'s rim", platform.name);
        if !wreck.breaks {
            continue;
        }

        for index in 0..wreck.outlines.len() {
            let mut shard = MeshBuilder::new(ship_drawing::PAINTS);
            wreck.draw_shard(&mut shard, index);
            assert!(!shard.is_empty(), "{}'s shard {index}", platform.name);
        }

        let mut loose = MeshBuilder::new(ship_drawing::PAINTS);
        wreck.draw_loose(&mut loose);
        assert!(!loose.is_empty(), "{}'s loose planks", platform.name);
    }
}
