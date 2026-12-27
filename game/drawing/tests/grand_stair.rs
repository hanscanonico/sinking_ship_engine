//! Her grand staircases held to her data and to the models they are drawn with (ADR 0404).

use crate::common;
use drawing::part_kit::EveryPart;
use drawing::sorting;

use drawing::fittings::{Fittings, Pane};
use drawing::grand_stair::{self, Grand, Storey, DEEP, RUN};
use drawing::lamp_places::{self, Overhead};
use drawing::room_daylight::{Beyond, RoomDaylight};
use drawing::room_kinds;
use glam::Vec3;
use sim::rect2::Rect2;
use sim::ship_blocker::ShipBlocker;
use sim::ship_layout::ShipLayout;
use sim::sinking::cell_map::CellMap;
use sim::vec2::Vec2;
use sim::vec3::Vec3 as SimVec3;
use std::collections::BTreeMap;
use std::sync::Arc;

const FORWARD: f64 = 30.8125;
const AFTER: f64 = -41.3125;

fn dressed(layout: &Arc<ShipLayout>) -> (BTreeMap<String, usize>, Vec<Pane>) {
    let mut fittings = Fittings::new(&EveryPart, layout, sorting::indoors(layout));
    grand_stair::dress(&mut fittings);
    let mut counts = BTreeMap::new();
    for placed in &fittings.placements {
        *counts.entry(placed.part.to_string()).or_insert(0) += 1;
    }
    (counts, fittings.daylit.clone())
}

#[test]
fn a_storey_climbs_from_each_deck_to_the_next_forward_and_aft() {
    let layout = common::ship("titanic");
    let grand = Grand::of(&layout);
    let climbs = |foot: f64| -> Vec<(f64, f64, &str)> {
        let here = grand.storeys.iter().filter(|s| s.foot == foot);
        here.map(|s| (s.deck, s.top(), s.kind.part)).collect()
    };
    assert_eq!(
        climbs(FORWARD),
        [
            (-5.9375, -3.1875, "grand_stair_narrow"),
            (-3.1875, 0.0, "grand_stair_dining"),
            (0.0, 2.75, "grand_stair_main"),
            (2.75, 5.5, "grand_stair_main"),
            (5.5, 8.375, "grand_stair_top"),
        ]
    );
    assert_eq!(
        climbs(AFTER),
        [
            (0.0, 2.75, "grand_stair_aft"),
            (2.75, 5.5, "grand_stair_aft"),
        ]
    );
    assert_eq!(grand.storeys.len(), 7);

    let (counts, _) = dressed(&layout);
    for (part, count) in [
        ("grand_clock", 1),
        ("grand_cherub", 1),
        ("grand_candelabrum", 1),
        ("grand_dome", 1),
        ("grand_dome_roof", 1),
        ("grand_dome_aft", 1),
        ("grand_dome_aft_roof", 1),
    ] {
        assert_eq!(counts.get(part), Some(&count), "{part}");
    }
    let drawn = grand_stair::drawn(&layout);
    for (index, blocker) in layout.blockers.iter().enumerate() {
        if blocker.name == ShipBlocker::STAIR_RAIL || blocker.name == ShipBlocker::STAIR_DOME {
            assert!(drawn.contains(&index), "{} {index} drawn", blocker.name);
        }
    }
}

#[test]
fn every_railing_round_a_well_is_drawn_by_its_bays() {
    let layout = common::ship("titanic");
    let grand = Grand::of(&layout);
    for bay in &grand.bays {
        assert!(!bay.spans.is_empty(), "{:?} stands for no railing", bay);
        for &span in &bay.spans {
            let middle = drawing::axes::point(layout.railing_middle(span as i32, 0.5));
            assert_eq!(bay.span_at(&layout, middle), Some(span));
        }
    }
    let mut round = 0;
    for storey in &grand.storeys {
        let outer = storey.kind.outer;
        // As far aft as the furthest of her bowed galleries.
        let well = Rect2::from_xywh(
            storey.foot - 3.0,
            storey.middle - outer - 0.1,
            3.0 + RUN + 0.05,
            2.0 * outer + 0.2,
        );
        for (index, rail) in layout.railings.iter().enumerate() {
            let level = layout.platforms[rail.platform as usize].height;
            if (level - storey.top()).abs() > 0.01 || !well.has_point((rail.from + rail.to) * 0.5) {
                continue;
            }
            round += 1;
            let drawn = grand.bays.iter().any(|bay| bay.spans.contains(&index));
            assert!(drawn, "railing {index}, {:?} to {:?}", rail.from, rail.to);
        }
    }
    assert!(round > 40, "her wells' railings: {round}");
}

/// The middles of a part's upward linoleum faces, in its own space.
fn treads(part: &str) -> Vec<Vec3> {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../assets/models/staircase.glb"
    );
    let (doc, buffers, _) = gltf::import(path).unwrap_or_else(|e| panic!("{path}: {e}"));
    let named = format!("{part}.Lino");
    let node = doc.nodes().find(|node| node.name() == Some(&named));
    let mesh = node.and_then(|node| node.mesh()).expect("its treads");
    let mut found = Vec::new();
    for primitive in mesh.primitives() {
        let reader = primitive.reader(|b| Some(&buffers[b.index()]));
        let points: Vec<Vec3> = reader
            .read_positions()
            .expect("positions")
            .map(Vec3::from)
            .collect();
        let corners: Vec<u32> = reader.read_indices().expect("indices").into_u32().collect();
        for face in corners.as_chunks::<3>().0 {
            let [a, b, c] = [0, 1, 2].map(|k| points[face[k] as usize]);
            let way = (b - a).cross(c - a);
            if way.y > 0.9 * way.length() {
                found.push((a + b + c) / 3.0);
            }
        }
    }
    found
}

#[test]
fn feet_stand_on_the_steps_as_they_are_modelled() {
    let layout = common::ship("titanic");
    let grand = Grand::of(&layout);
    for storey in &grand.storeys {
        let treads = treads(storey.kind.part);
        assert!(treads.len() > 20, "{}'s treads", storey.kind.part);
        for tread in treads {
            let at = SimVec3::new(
                storey.foot + tread.x as f64,
                storey.deck + tread.y as f64,
                storey.middle + tread.z as f64,
            );
            if tread.x < 0.0 {
                continue;
            }
            let step = grand.step(at).expect("a step under a foot");
            assert!(
                (step - at.y).abs() < 0.015,
                "{} at {tread}: a foot at {:.3}",
                storey.kind.part,
                step - storey.deck
            );
        }
    }
}

#[test]
fn no_lamp_hangs_in_a_well_and_each_flame_has_a_lamp_of_its_own() {
    let layout = common::ship("titanic");
    let grand = Grand::of(&layout);
    let cells = CellMap::new(layout.structure.clone().unwrap());
    let kinds = room_kinds::of(&layout, None);
    let overhead = Overhead::new(&layout);
    let flames: Vec<_> = grand.flames().collect();
    assert_eq!(flames.len(), 2, "her cherub and her candelabrum");
    let mut lit = vec![0; flames.len()];
    for (room, kind) in layout.rooms.iter().zip(&kinds) {
        let floor = room.floor_height;
        for lamp in lamp_places::all_of_kind(&layout, room, Some(&cells), *kind, Some(&overhead)) {
            if let Some(flame) = flames.iter().position(|f| f.light == lamp.light) {
                lit[flame] += 1;
                continue;
            }
            let at = Vec2::new(lamp.mount.x, lamp.mount.z);
            assert!(
                !lamp.fitted || !grand.takes(at, floor),
                "{}: a lamp over the stair at {at:?}",
                room.name
            );
        }
    }
    assert_eq!(lit, [1, 1]);
}

/// Of the boxes that hold a place, the one of the highest floor.
fn box_at(found: &RoomDaylight, at: Vec3) -> usize {
    let boxes = found.boxes().iter().enumerate();
    let holding = boxes.filter(|(_, b)| b.min.cmple(at).all() && b.max.cmpge(at).all());
    let highest = holding.max_by(|a, b| a.1.min.y.total_cmp(&b.1.min.y));
    highest.expect("a box of light there").0
}

fn over_landing(storey: &Storey) -> Vec3 {
    Vec3::new(
        (storey.foot + RUN + DEEP * 0.5) as f32,
        (storey.landing() + 0.8) as f32,
        storey.middle as f32,
    )
}

#[test]
fn a_landing_is_lit_from_the_deck_over_it_and_a_domes_drum_by_its_glass() {
    let layout = common::ship("titanic");
    let grand = Grand::of(&layout);
    let (_, panes) = dressed(&layout);
    let found = RoomDaylight::new(&layout, panes);
    let opens = |from: usize| found.openings().iter().filter(move |o| o.room == from);
    for storey in &grand.storeys {
        let landing = box_at(&found, over_landing(storey));
        let up = opens(landing).any(|opening| match opening.beyond {
            Beyond::Room(room) => {
                let floor = found.boxes()[room].min.y as f64;
                opening.up.y == 0.0 && (floor - storey.top()).abs() < 0.05
            }
            Beyond::Open => false,
        });
        assert!(up, "the landing up to {} takes no light", storey.top());
    }
    assert_eq!(grand.domes.len(), 2);
    for dome in &grand.domes {
        let (x, z) = (dome.middle.x as f32, dome.middle.y as f32);
        let drum = box_at(&found, Vec3::new(x, dome.glass as f32, z));
        let hall = box_at(&found, Vec3::new(x, dome.ceiling as f32 - 0.5, z));
        assert_ne!(drum, hall);
        for (under, what) in [(drum, "drum"), (hall, "hall")] {
            let glass = opens(under).any(|o| o.beyond == Beyond::Open && o.up.y == 0.0);
            assert!(glass, "a dome's {what} sees its glass");
        }
        assert!(opens(drum).any(|o| o.beyond == Beyond::Room(hall)));
    }
}
