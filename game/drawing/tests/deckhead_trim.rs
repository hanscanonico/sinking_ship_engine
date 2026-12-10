//! What trims a room under its deckhead and along its walls (Unity's `DeckheadTrimTests`): the
//! beams across it (DeckheadBeams), the cornice at its deckhead (Cornices), and the rail along
//! its dado — on her shell too, where her shell is the room's wall (MeshBuilder.dado_rail).

use crate::common;

use drawing::axes;
use drawing::cornices;
use drawing::deckhead_beams::{self, Make};
use drawing::mesh_builder::{self, MeshBuilder};
use drawing::paint::ShipPaint;
use drawing::room_kind::RoomKind;
use drawing::room_lining::{self, RoomLining};
use drawing::room_sides;
use drawing::ship_drawing::{self, BodyScope, PAINTS};
use glam::{Vec2, Vec3};
use sim::brawl_rules::BrawlRules;
use sim::ship_layout::ShipLayout;
use sim::sinking::cell_map::CellMap;
use sim::vec2::Vec2 as SimVec2;
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

fn room(layout: &ShipLayout, name: &str) -> usize {
    layout
        .rooms
        .iter()
        .position(|room| room.name == name)
        .unwrap_or_else(|| panic!("no room {name}"))
}

fn cells(layout: &ShipLayout) -> CellMap {
    CellMap::new(Arc::clone(layout.structure.as_ref().unwrap()))
}

#[test]
fn no_beam_hangs_where_a_body_stands() {
    let body = BrawlRules::load_default(&common::data_root())
        .expect("the brawl's rules")
        .body_height;
    for ship in ["steamer", "titanic"] {
        let layout = common::ship(ship);
        let mut linings = RoomLining::new(Arc::clone(&layout), None);
        let beams = deckhead_beams::of(
            &layout,
            &mut linings,
            &cells(&layout),
            None,
            0..usize::MAX,
            None,
            None,
        );
        assert!(!beams.is_empty());
        for beam in &beams {
            let underfoot = deckhead_beams::underfoot(&layout, beam.area, beam.bottom);
            assert!(
                beam.bottom - underfoot >= body + 0.1,
                "a beam in {} over a head",
                layout.rooms[beam.room].name
            );
            assert!((beam.top - beam.bottom - deckhead_beams::DEPTH).abs() < 1e-9);
            assert!(
                layout.rooms[beam.room].area.grow(1e-6).encloses(beam.area),
                "within its room"
            );
        }
    }
}

#[test]
fn each_room_beams_its_deckhead_as_its_kind_is_made() {
    let layout = common::ship("titanic");
    let mut linings = RoomLining::new(Arc::clone(&layout), None);
    let beams = deckhead_beams::of(
        &layout,
        &mut linings,
        &cells(&layout),
        None,
        0..usize::MAX,
        None,
        None,
    );
    let mut made: HashMap<RoomKind, HashSet<Make>> = HashMap::new();
    let mut named: HashSet<String> = HashSet::new();
    for beam in &beams {
        let kind = linings.kinds()[beam.room];
        made.entry(kind).or_default().insert(beam.make);
        named.insert(layout.rooms[beam.room].name.clone());
        if kind == RoomKind::Hold {
            // A hold's beams stand at its frames.
            let hold = &layout.rooms[beam.room];
            let frames = (beam.area.get_center().x
                - hold.area.position.x
                - (deckhead_beams::FRAME_SPACING * 0.5))
                / deckhead_beams::FRAME_SPACING;
            assert!(
                (frames - frames.round()).abs() < 1e-4,
                "on a frame of {}",
                hold.name
            );
        }
    }

    let only = |kind: RoomKind, make: Make| {
        assert_eq!(made[&kind], HashSet::from([make]), "{kind:?}");
    };
    only(RoomKind::Public, Make::Cased);
    only(RoomKind::Dining, Make::Cased);
    only(RoomKind::Boiler, Make::Steel);
    only(RoomKind::Berths, Make::Steel);
    only(RoomKind::Hold, Make::Timber);
    assert!(
        !made.contains_key(&RoomKind::Squash),
        "a court's ceiling is plaster"
    );
    assert!(named.contains("first-class smoking room"));
    assert!(named.contains("firemen's quarters"));
}

#[test]
fn a_cornice_runs_along_a_fine_rooms_walls_at_its_deckhead() {
    let layout = common::ship("titanic");
    let mut linings = RoomLining::new(Arc::clone(&layout), None);
    let cells = cells(&layout);
    let indoors = ship_drawing::indoors(&layout).unwrap();
    let runs = cornices::of(
        &layout,
        &mut linings,
        &cells,
        Some(&*indoors),
        None,
        0..usize::MAX,
        None,
    );
    let smoking = room(&layout, "first-class smoking room");
    let mut found = 0;
    for run in &runs {
        let room = &layout.rooms[run.room];
        assert!(cornices::has(linings.kinds()[run.room]), "{}", room.name);
        assert_eq!(run.from.y, run.to.y, "level");
        assert!(
            run.from.y - room.floor_height > room_sides::HEADROOM,
            "over a head"
        );
        let point = SimVec2::new(run.from.x, run.from.z) + (run.inward * 0.05);
        let over = deckhead_beams::over(&layout, point, room.floor_height).expect("a deck over it");
        assert!(
            (run.from.y - (over.height - ship_drawing::DECK_THICKNESS as f64)).abs() < 1e-6,
            "at the deckhead's underside"
        );
        found += usize::from(run.room == smoking);
    }
    assert!(found > 0, "round the smoking room");
}

/// A face of a curved skin the dado crosses is cut along it, its pieces coated under it or
/// over it, and carries the rail.
#[test]
fn a_curved_wall_is_cut_at_its_dado_and_railed() {
    const UNDER: usize = 1;
    const OVER: usize = 2;
    const RAIL: usize = 3;
    let mut mesh = MeshBuilder::new(4);
    mesh.indoors = Some(Arc::new(|_| true));
    mesh.dado = Some(Arc::new(|_| 1.0));
    mesh.dado_rail = Some(Arc::new(|_, _| Some(RAIL)));
    mesh.coat = Some(Arc::new(|_, _, paint, top| {
        if paint == RAIL {
            RAIL
        } else if top <= 1.005 {
            UNDER
        } else {
            OVER
        }
    }));
    let a = Vec3::new(0.0, 0.0, 0.0);
    let b = Vec3::new(2.0, 0.2, 0.1);
    let c = Vec3::new(1.0, 2.0, 0.2);
    let normal = (b - a).cross(c - a).normalize();
    mesh.curved(0, [a, b, c], [normal; 3], [Vec2::ZERO, Vec2::X, Vec2::Y]);
    let (vertices, paints) = mesh.to_mesh();
    let y = |corner: &u32| vertices[*corner as usize].pos[1];
    assert!(paints[UNDER].iter().all(|c| y(c) <= 1.0001));
    assert!(paints[OVER].iter().all(|c| y(c) >= 0.9999));
    assert!(!paints[UNDER].is_empty());
    assert!(!paints[OVER].is_empty());
    assert!(!paints[RAIL].is_empty(), "the rail along the cut");
    assert!(
        paints[RAIL].iter().all(|c| (y(c) - 1.0).abs() < 0.03),
        "on the dado's line"
    );
}

/// Her shell, where it is a lined room's wall, carries the dado and its rail as a wall of the
/// room does.
#[test]
fn her_shell_is_panelled_to_the_dado_where_it_is_a_rooms_wall() {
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
    let indoor = open.indoor.take().unwrap();
    let (vertices, paints) = indoor.to_mesh();
    let point = |c: u32| Vec3::from(vertices[c as usize].pos);
    let mut linings = RoomLining::new(Arc::clone(&layout), None);
    let mut shell = 0;
    let mut railed = 0;
    for t in paints[ShipPaint::Panelling.index()].chunks(3) {
        // Her shell's corners each have their own normal, leaning off her axes: across her
        // here (Unity's x was her starboard).
        let n = Vec3::from(vertices[t[0] as usize].normal);
        let curved = n.z.abs() > 0.05 && n.z.abs() < 0.999 && n.y.abs() < 0.5;
        if !curved {
            continue;
        }

        let middle = (point(t[0]) + point(t[1]) + point(t[2])) / 3.0;
        let room = linings.room_at(axes::to_sim(middle + n * mesh_builder::PROBE));
        if room == -1 {
            continue;
        }

        let line = (layout.rooms[room as usize].floor_height + room_lining::DADO_HEIGHT) as f32;
        let top = point(t[0]).y.max(point(t[1]).y).max(point(t[2]).y);
        assert!(top <= line + 0.03, "panelled no higher than its rail");
        shell += 1;
        railed += usize::from(top > line + 0.005);
    }

    assert!(
        shell > 0,
        "her shell panelled to the dado in a cabin against it"
    );
    assert!(railed > 0, "and railed along it");
}

/// A straight wall of a room with a dado carries a rail along its cut, and a counter's side
/// the cut crosses does not.
#[test]
fn a_wall_carries_its_rail_and_a_counter_none() {
    const RAIL: usize = 3;
    let railed = |high: f32| {
        let mut mesh = MeshBuilder::new(4);
        mesh.indoors = Some(Arc::new(|_| true));
        mesh.dado = Some(Arc::new(|_| 0.95));
        mesh.dado_rail = Some(Arc::new(|_, _| Some(RAIL)));
        mesh.quad(
            0,
            Vec3::new(0.0, 0.0, 0.0),
            Vec3::new(3.0, 0.0, 0.0),
            Vec3::new(3.0, high, 0.0),
            Vec3::new(0.0, high, 0.0),
            Vec3::NEG_Z,
        );
        mesh.to_mesh().1[RAIL].len()
    };
    assert!(railed(2.4) > 0, "a wall's rail");
    assert_eq!(railed(1.1), 0, "no rail on a counter's side");
}
