//! The meshes a ship is drawn with (ShipDrawing), held to her data: nothing of her is drawn
//! outside the box her layout and sections span, and her axes are the sim's on the way.

use crate::common;

use drawing::axes::{self, STARBOARD};
use drawing::hull_shape::HullShape;
use drawing::mesh_builder::{self, MeshBuilder};
use drawing::paint::ShipPaint;
use drawing::room_walls;
use drawing::ship_drawing::{self, BodyScope, PAINTS};
use drawing::stair_fittings;
use glam::{Vec2, Vec3};
use sim::basis::Basis;
use sim::ship_blocker::{BlockerShape, ShipBlocker};
use sim::ship_layout::ShipLayout;
use sim::sinking::piece_structure::PieceStructure;
use sim::vec2::Vec2 as SimVec2;
use sim::vec3::Vec3 as SimVec3;
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

/// Her body drawn whole into a builder, and the indoor builder it sorted into.
fn drawn(layout: &Arc<ShipLayout>) -> (MeshBuilder, MeshBuilder) {
    let mut open = MeshBuilder::new(PAINTS);
    ship_drawing::body(layout, &mut open, BodyScope::NO_KIT, None, None, None, None);
    let indoor = open
        .indoor
        .take()
        .map_or_else(|| MeshBuilder::new(PAINTS), |b| *b);
    (open, indoor)
}

/// A mesh's triangles, three corners and the normal of the first, each paint's in turn.
fn triangles(builder: &MeshBuilder) -> Vec<([Vec3; 3], Vec3, usize)> {
    let (vertices, paints) = builder.to_mesh();
    let mut all = Vec::new();
    for (paint, corners) in paints.iter().enumerate() {
        for t in corners.chunks(3) {
            let p = |i: usize| Vec3::from(vertices[t[i] as usize].pos);
            all.push((
                [p(0), p(1), p(2)],
                Vec3::from(vertices[t[0] as usize].normal),
                paint,
            ));
        }
    }
    all
}

/// A mesh's flat faces looking straight up or down, as triangles of three corners and their
/// way (1 up, -1 down), filed by every metre square of her plan they cross.
type Flats = HashMap<(i32, i32), Vec<([Vec3; 3], f32)>>;

fn flats(builder: &MeshBuilder) -> Flats {
    let mut flats: Flats = HashMap::new();
    for (corners, normal, _) in triangles(builder) {
        let y = normal.y;
        if y < 0.99 && y > -0.99 {
            continue;
        }
        let low = corners[0].min(corners[1]).min(corners[2]);
        let high = corners[0].max(corners[1]).max(corners[2]);
        for x in low.x.floor() as i32..=high.x.floor() as i32 {
            for z in low.z.floor() as i32..=high.z.floor() as i32 {
                flats.entry((x, z)).or_default().push((corners, y.signum()));
            }
        }
    }
    flats
}

fn side(p: Vec2, a: Vec2, b: Vec2) -> f32 {
    ((p.x - b.x) * (a.y - b.y)) - ((a.x - b.x) * (p.y - b.y))
}

/// Whether a triangle's plan holds a point of her plan.
fn holds(corners: &[Vec3; 3], over: Vec3) -> bool {
    let plan = |v: Vec3| Vec2::new(v.x, v.z);
    let p = plan(over);
    let d1 = side(p, plan(corners[0]), plan(corners[1]));
    let d2 = side(p, plan(corners[1]), plan(corners[2]));
    let d3 = side(p, plan(corners[2]), plan(corners[0]));
    let negative = d1 < 0.0 || d2 < 0.0 || d3 < 0.0;
    let positive = d1 > 0.0 || d2 > 0.0 || d3 > 0.0;
    !(negative && positive)
}

/// The heights of flat faces (flats) looking up (way 1) or down (-1) over a point, within a
/// reach of its height.
fn facing(flats: &Flats, over: Vec3, way: f32, reach: f32) -> Vec<f32> {
    let Some(filed) = flats.get(&(over.x.floor() as i32, over.z.floor() as i32)) else {
        return Vec::new();
    };
    filed
        .iter()
        .filter(|(corners, w)| *w == way && (corners[0].y - over.y).abs() <= reach)
        .filter(|(corners, _)| holds(corners, over))
        .map(|(corners, _)| corners[0].y)
        .collect()
}

/// Whether a mesh has a face looking up over a point at its height, as a roof's top.
fn topped(builder: &MeshBuilder, over: Vec3) -> bool {
    triangles(builder).iter().any(|(corners, normal, _)| {
        normal.y >= 0.99
            && (corners[0].y - over.y).abs() <= 0.01
            && (corners[1].y - over.y).abs() <= 0.01
            && holds(corners, over)
    })
}

/// The walls a rim stands on (ShipDrawing::rim): boxes rising from under it into it.
fn walls_under<'a>(layout: &'a ShipLayout, rim: &ShipBlocker) -> Vec<&'a ShipBlocker> {
    layout
        .blockers
        .iter()
        .filter(|wall| {
            !std::ptr::eq(*wall, rim)
                && wall.shape == BlockerShape::Box
                && wall.bottom < rim.bottom - 0.01
                && wall.top > rim.bottom + 0.01
                && wall.area.intersects(rim.area, false)
        })
        .collect()
}

/// The wall over a doorway, a box hanging from a deck with its foot a doorway's height over the
/// deck under it, is a wall (the house's white, lined as its room), never her dark steel of gear
/// on a deck, while a hatch on a deck still is.
#[test]
fn the_wall_over_a_door_is_a_wall_not_gear() {
    for ship in ["steamer", "ferry", "titanic"] {
        let layout = common::ship(ship);
        let mut heads = 0;
        for blocker in &layout.blockers {
            if blocker.shape != BlockerShape::Box
                || !drawing::deck_furniture::deck_on(&layout, blocker)
                || blocker.top - blocker.bottom >= ship_drawing::GEAR_HEIGHT as f64
            {
                continue;
            }
            let centre = blocker.area.get_center();
            let over_a_floor = layout.platforms.iter().any(|platform| {
                platform.contains(centre.x, centre.y)
                    && blocker.bottom - platform.height > 1.5
                    && blocker.bottom - platform.height < 3.0
            });
            if !over_a_floor {
                continue;
            }
            heads += 1;
            assert!(
                !ship_drawing::gear(&layout, blocker, blocker.bottom as f32, blocker.top as f32),
                "{ship}: the wall over a doorway at {:?}",
                blocker.area
            );
        }
        assert!(heads > 0, "{ship} has walls over her doorways");
        let gear = layout
            .blockers
            .iter()
            .filter(|blocker| {
                blocker.shape == BlockerShape::Box
                    && ship_drawing::gear(
                        &layout,
                        blocker,
                        blocker.bottom as f32,
                        blocker.top as f32,
                    )
            })
            .count();
        assert!(gear > 0, "{ship}'s gear on her decks is still gear");
    }
}

/// The rim over the Titanic's deckhouse forward of her second funnel (a 0.2 m slab at 10.8 m on
/// walls up to 11 m, flush with their faces) stands proud of them, so it doesn't fight them for
/// their plane; a hatch on a deck and a wall are no rims.
#[test]
fn a_roofs_rim_stands_proud_of_the_walls_under_it() {
    let titanic = common::ship("titanic");
    let mut rim = None;
    let mut wall = None;
    for blocker in &titanic.blockers {
        let here = blocker.shape == BlockerShape::Box
            && (blocker.area.position.x + 36.6).abs() < 0.001
            && (blocker.area.position.y + 6.7875).abs() < 0.001;
        if here && (blocker.bottom - 10.8).abs() < 0.001 {
            rim = Some(blocker);
        } else if here && (blocker.bottom - 8.375).abs() < 0.001 {
            wall = Some(blocker);
        }
    }

    assert!(
        ship_drawing::rim(&titanic, rim.expect("the rim")),
        "the deckhouse's rim"
    );
    assert!(
        !ship_drawing::rim(&titanic, wall.expect("the wall")),
        "a wall"
    );
    let steamer = common::ship("steamer");
    let mut gear = 0;
    for blocker in &steamer.blockers {
        if blocker.shape == BlockerShape::Box
            && steamer.platforms.iter().any(|platform| {
                (platform.height - blocker.bottom).abs() < 0.01
                    && platform.area.intersects(blocker.area, false)
            })
        {
            gear += 1;
            assert!(
                !ship_drawing::rim(&steamer, blocker),
                "what stands on a deck is no rim"
            );
        }
    }
    assert!(gear > 10);
}

/// A roof's rim stands over the tops of the walls under it, which rise to its own: in one
/// plane, their white fought its steel in ragged patches over a deckhouse's roof.
#[test]
fn a_roofs_rim_stands_over_the_tops_of_its_walls() {
    for ship in ["trawler", "tug", "barque", "ferry"] {
        let layout = common::ship(ship);
        let (open, indoor) = drawn(&layout);
        let meshes = [flats(&open), flats(&indoor)];
        let mut tops = 0;
        for rim in &layout.blockers {
            // Under a deck (decked) a rim's top is the deck's to show, not its own.
            if !ship_drawing::rim(&layout, rim) || ship_drawing::decked(&layout, rim) {
                continue;
            }

            for wall in walls_under(&layout, rim) {
                let x = (wall.area.position.x.max(rim.area.position.x)
                    + wall.area.end().x.min(rim.area.end().x))
                    * 0.5;
                let z = (wall.area.position.y.max(rim.area.position.y)
                    + wall.area.end().y.min(rim.area.end().y))
                    * 0.5;
                let at = axes::point_of(x, rim.top, z);
                let mut heights: Vec<f32> = meshes
                    .iter()
                    .flat_map(|mesh| facing(mesh, at, 1.0, 0.05))
                    .collect();
                heights.sort_by(f32::total_cmp);
                assert!(
                    !heights.is_empty(),
                    "{ship}: a top over the wall under the rim at {at}"
                );
                assert!(
                    *heights.last().unwrap() > wall.top as f32 + 0.002,
                    "{ship}: the rim's top over its wall's at {at}, faces at {heights:?}"
                );
                tops += 1;
            }
        }
        assert!(tops > 0, "{ship}: no wall under a rim");
    }
}

/// A doorway's head within a deckhouse's roof, rising to its top: both are rims, and over every
/// head one face looks up within a hand of its top, the roof's, so the two don't fight in one
/// plane (the barque's charthouse door).
#[test]
fn a_doorways_head_under_a_roof_leaves_its_top_to_the_roof() {
    for ship in ["barque", "trawler", "tug"] {
        let layout = common::ship(ship);
        let (open, indoor) = drawn(&layout);
        let meshes = [flats(&open), flats(&indoor)];
        let mut heads = 0;
        for head in &layout.blockers {
            if !ship_drawing::roofed(&layout, head) || head.top - head.bottom > room_walls::WALL_MAX
            {
                continue;
            }

            let middle = head.area.get_center();
            let at = axes::point_of(middle.x, head.top, middle.y);
            let heights: Vec<f32> = meshes
                .iter()
                .flat_map(|mesh| facing(mesh, at, 1.0, 0.03))
                .collect();
            assert_eq!(
                heights.len(),
                1,
                "{ship}: over the head at {at}, faces at {heights:?}"
            );
            heads += 1;
        }

        if ship == "barque" {
            assert!(heads >= 2, "the charthouse's two doorways' heads");
        }
    }
}

/// The lip a roof's rim overhangs its walls by is drawn as what it looks down into: the
/// Titanic's aft deckhouse's, a tenth of a metre past its aft wall, in the open air, not a black
/// stripe on the indoor layer. Her rims alone are drawn.
#[test]
fn a_roofs_lip_looks_down_into_the_open_air() {
    let layout = common::ship("titanic");
    let mut open = MeshBuilder::new(PAINTS);
    open.indoors = ship_drawing::indoors(&layout);
    open.indoor = Some(Box::new(MeshBuilder::new(PAINTS)));
    // A roof's rim, not a header over a doorway or an opening: a metre and more each way.
    let roofs: Vec<&ShipBlocker> = layout
        .blockers
        .iter()
        .filter(|rim| {
            ship_drawing::rim(&layout, rim) && rim.area.size.x > 1.0 && rim.area.size.y > 1.0
        })
        .collect();
    for rim in &roofs {
        ship_drawing::blocker(&mut open, &layout, rim);
    }

    let indoors = open.indoors.clone().unwrap();
    let inside = flats(open.indoor.as_ref().unwrap());
    let outside = flats(&open);
    let mut lips = 0;
    let mut outward = 0;
    for rim in &roofs {
        // A hair in from each of its edges, where the walls under it all stand further in.
        let walls = walls_under(&layout, rim);
        let area = rim.area;
        let middle = area.get_center();
        let edges = [
            (
                SimVec2::new(area.position.x + 0.02, middle.y),
                walls
                    .iter()
                    .all(|w| w.area.position.x > area.position.x + 0.03),
            ),
            (
                SimVec2::new(area.end().x - 0.02, middle.y),
                walls.iter().all(|w| w.area.end().x < area.end().x - 0.03),
            ),
            (
                SimVec2::new(middle.x, area.position.y + 0.02),
                walls
                    .iter()
                    .all(|w| w.area.position.y > area.position.y + 0.03),
            ),
            (
                SimVec2::new(middle.x, area.end().y - 0.02),
                walls.iter().all(|w| w.area.end().y < area.end().y - 0.03),
            ),
        ];
        for (edge, lip) in edges {
            if !lip {
                continue;
            }

            // On the layer of what it looks down into, not of the middle of its underside.
            let under = axes::point_of(edge.x, rim.bottom, edge.y);
            let looks_in = indoors(under + Vec3::NEG_Y * mesh_builder::PROBE);
            let (theirs, other) = if looks_in {
                (&inside, &outside)
            } else {
                (&outside, &inside)
            };
            assert!(
                !facing(theirs, under, -1.0, 0.01).is_empty(),
                "the rim's lip at {under} (indoors: {looks_in})"
            );
            assert!(
                facing(other, under, -1.0, 0.01).is_empty(),
                "the rim's lip at {under} drawn on both sides (indoors: {looks_in})"
            );
            lips += 1;
            outward += usize::from(!looks_in);
        }
    }

    assert!(
        outward > 0,
        "no roof of hers overhangs its walls in the open air"
    );
    println!(
        "{lips} lips of {} roofs, {outward} in the open air",
        roofs.len()
    );
}

/// The box her drawn corners stand in.
fn bounds(builder: &MeshBuilder) -> (Vec3, Vec3) {
    let (vertices, _) = builder.to_mesh();
    vertices.iter().fold(
        (Vec3::splat(f32::INFINITY), Vec3::splat(f32::NEG_INFINITY)),
        |(low, high), v| {
            let p = Vec3::from(v.pos);
            (low.min(p), high.max(p))
        },
    )
}

#[test]
fn the_steamer_is_drawn_within_her_data() {
    let layout = common::ship("steamer");
    let (mut open, indoor) = drawn(&layout);
    ship_drawing::railings(&mut open, &layout, 1.0, &HashSet::new());

    let structure = layout.structure.as_ref().unwrap();
    let first = &structure.sections[0];
    let aft = first.x - (first.length * 0.5);
    let last = &structure.sections[structure.sections.len() - 1];
    let fore = last.x + (last.length * 0.5);
    let beam = structure
        .sections
        .iter()
        .flat_map(|section| section.outline.iter())
        .fold(0.0f64, |beam, point| beam.max(point.x.abs()));
    let top = layout
        .blockers
        .iter()
        .fold(0.0f64, |top, blocker| top.max(blocker.top));

    // In the sim's axes: her length along x, her breadth along z.
    let slack = 0.2;
    for builder in [&open, &indoor] {
        let (low, high) = bounds(builder);
        assert!(low.x as f64 > aft - slack, "aft of her stern: {low}");
        assert!((high.x as f64) < fore + slack, "ahead of her stem: {high}");
        assert!(low.z as f64 > -beam - slack, "outboard to port: {low}");
        assert!(
            (high.z as f64) < beam + slack,
            "outboard to starboard: {high}"
        );
        assert!(
            low.y as f64 > structure.keel_y - (2.0 * ship_drawing::LADDER_DRAFT as f64),
            "under her keel: {low}"
        );
        assert!(
            (high.y as f64) < top + slack,
            "over her tallest blocker: {high}"
        );
    }

    assert!(!indoor.is_empty(), "the faces that look into her cells");
}

/// A roof that is a blocker with no deck on it (the freighter's officers' cabins') is drawn its
/// whole thickness, its top out of doors: not a 4 cm sliver leaking the sun's shadow onto the
/// walls under it, nor black from above on the indoor layer.
#[test]
fn a_roof_with_no_deck_on_it_is_whole_and_its_top_out_of_doors() {
    let layout = common::ship("freighter");
    let roof = layout
        .blockers
        .iter()
        .find(|each| each.bottom == 5.3 && each.top == 5.4 && each.area.size.x > 10.0)
        .expect("the officers' cabins' roof");
    assert!(!ship_drawing::decked(&layout, roof));
    let (open, indoor) = drawn(&layout);
    let centre = roof.area.get_center();
    let over = axes::point_of(centre.x, roof.top, centre.y);
    assert!(topped(&open, over), "its top at its height, out of doors");
    assert!(!topped(&indoor, over), "no top of it indoors");

    // A wall a deck stands on still stops short of it.
    assert!(
        layout
            .blockers
            .iter()
            .any(|each| ship_drawing::decked(&layout, each)),
        "a blocker a deck stands on"
    );
}

/// Unity's `StarboardIsUnitysRightOfAnEyeLookingAtHerBow`, in the sim's axes: a list to
/// starboard — the sim turns her about her bow's axis — takes her starboard side down in the
/// drawing too, and a look yaw of a quarter turn looks there.
#[test]
fn starboard_is_the_sims_and_a_turn_turns_the_same_way() {
    let starboard = axes::point(SimVec3::new(0.0, 0.0, 1.0));
    assert_eq!(starboard, STARBOARD);
    let listed = Basis::from_axis_angle(SimVec3::new(1.0, 0.0, 0.0), 10f64.to_radians());
    let side = axes::rotation(&listed) * starboard;
    let sim_side = axes::point(listed * SimVec3::new(0.0, 0.0, 1.0));
    assert!(side.distance(sim_side) < 1e-5);
    assert!(
        side.y < 0.0,
        "listed to starboard, her starboard side goes down"
    );
    assert!(axes::point(axes::ahead(std::f64::consts::PI * 0.5)).distance(starboard) < 1e-6);
    assert_eq!(
        axes::to_sim(axes::point(SimVec3::new(1.0, 2.0, 3.0))),
        SimVec3::new(1.0, 2.0, 3.0)
    );
}

#[test]
fn every_corner_has_its_place_on_its_paint_in_metres() {
    let layout = common::ship("steamer");
    let (open, indoor) = drawn(&layout);
    for builder in [&open, &indoor] {
        let (vertices, _) = builder.to_mesh();
        for v in &vertices {
            let tangent = Vec3::new(v.tangent[0], v.tangent[1], v.tangent[2]);
            assert!((tangent.length() - 1.0).abs() < 1e-3, "a unit tangent");
            assert_eq!(v.tangent[3].abs(), 1.0);
        }
    }

    // A deck's planks run fore and aft: on a face that looks up, a metre along her is a metre
    // along its paint, and a metre across her a metre across it.
    let (vertices, paints) = open.to_mesh();
    let mut planked = 0;
    for &corner in &paints[ShipPaint::Deck.index()] {
        let v = &vertices[corner as usize];
        if v.normal[1] > 0.99 {
            assert!((v.uv[0] - v.pos[0]).abs() < 1e-4, "along her: {v:?}");
            assert!((v.uv[1] - v.pos[2]).abs() < 1e-4, "across her: {v:?}");
            planked += 1;
        }
    }
    assert!(planked > 0, "a deck in the open air");
}

#[test]
fn a_face_inside_her_takes_the_coat_of_its_room() {
    let layout = common::ship("steamer");
    let (open, indoor) = drawn(&layout);
    let (_, inside) = indoor.to_mesh();
    let (_, outside) = open.to_mesh();
    for paint in [
        ShipPaint::CabinWall,
        ShipPaint::CabinFloor,
        ShipPaint::HoldWall,
        ShipPaint::HoldFloor,
        ShipPaint::EngineFloor,
    ] {
        assert!(!inside[paint.index()].is_empty(), "{paint:?} inside her");
        assert!(
            outside[paint.index()].is_empty(),
            "{paint:?} in the open air"
        );
    }

    // No weather deck's planks and no deckhouse's paint indoors: each became its room's.
    assert!(inside[ShipPaint::Deck.index()].is_empty());
    assert!(inside[ShipPaint::House.index()].is_empty());
}

#[test]
fn her_ends_close_on_her_centreline_up_to_her_sheer() {
    let layout = common::load_ship("steamer");
    let shape = HullShape::new(layout.structure.as_ref().unwrap(), false, false, None);
    let last = shape.stations.len() - 1;
    for station in [0, last] {
        for point in &shape.lines[0][station] {
            assert!(point.x.abs() < 1e-9, "her end is a line on her centreline");
        }
    }

    // Her counter and her bow stand as high as the whole section inboard of them: a poop and a
    // forecastle over them, not a pod past a cut-off hull. A fifth of the way round her
    // counter's quarter circle in plan (HullShape::ROUND_STEPS).
    let counter = &shape.lines[0][2];
    let bow = &shape.lines[0][last - 1];
    assert!((counter[counter.len() - 1].y - 1.2).abs() < 1e-6);
    assert!((bow[bow.len() - 1].y - 1.8).abs() < 1e-6);
    assert!(
        counter[counter.len() - 1].x > 1.0,
        "her counter has breadth at her sheer"
    );
}

#[test]
fn a_piece_is_open_where_her_hull_parted() {
    let layout = common::load_ship("steamer");
    let whole = layout.structure.as_ref().unwrap();
    let ends = PieceStructure::span_of(whole);
    let cut = (ends.x + ends.y) * 0.5;
    let aft = HullShape::new(&PieceStructure::cut(whole, ends.x, cut), false, false, None);
    let fore = HullShape::new(&PieceStructure::cut(whole, cut, ends.y), false, false, None);
    let her = HullShape::new(whole, false, false, None);
    assert!(!(her.torn_aft || her.torn_fore), "her own ends are no cut");
    assert_eq!((aft.torn_aft, aft.torn_fore), (false, true));
    assert_eq!((fore.torn_aft, fore.torn_fore), (true, false));

    // At the cut her side stands as wide as the section there: no stem, no counter.
    let aft_cut = &aft.lines[0][aft.stations.len() - 1];
    let fore_cut = &fore.lines[0][0];
    assert!((aft.stations[aft.stations.len() - 1] - cut).abs() < 1e-9);
    assert!((fore.stations[0] - cut).abs() < 1e-9);
    assert!(
        aft_cut[aft_cut.len() - 1].x > 1.0,
        "the aft piece's cut end has breadth"
    );
    assert!(
        fore_cut[fore_cut.len() - 1].x > 1.0,
        "the fore piece's cut end has breadth"
    );

    // Her own ends are as they were: closed on her centreline.
    assert!(aft.lines[0][0][0].x.abs() < 1e-9);
    let bow = &fore.lines[0][fore.stations.len() - 1];
    assert!(bow[bow.len() - 1].x.abs() < 1e-9);
}

/// The stepped boxes beside a stair that hold a body on it are its flight's side rails
/// (StairFittings::is_side_rail), not drawn where her stairs' models are — they had stood as a
/// saw of black and white steps over every deck stair — and no wall of hers is one.
#[test]
fn a_flights_stepped_side_rails_are_not_drawn_with_her_stairs() {
    let layout = common::ship("steamer");
    let mut stepped = 0;
    for blocker in &layout.blockers {
        let area = blocker.area;

        // Her boat deck's two flights down to her main deck, six steps of 0.86 m a side.
        let beside = area.size.y < 0.11
            && area.position.x >= 2.99
            && area.end().x <= 8.17
            && [-3.5, -2.0, 1.9, 3.4]
                .iter()
                .any(|z| (area.position.y - z).abs() < 1e-6);
        if beside {
            stepped += 1;
            assert!(
                stair_fittings::is_side_rail(&layout, blocker),
                "the step at {area:?} off {}",
                blocker.bottom
            );
        }

        if blocker.shape == BlockerShape::Box && area.size.x.min(area.size.y) >= 0.2 {
            assert!(
                !stair_fittings::is_side_rail(&layout, blocker),
                "her wall at {area:?} off {}",
                blocker.bottom
            );
        }
    }

    assert_eq!(stepped, 24, "six steps a side of two flights");
}

/// A funnel that rises out of a roof stands, under it, in a room: that much of it is drawn
/// with the room (lit by its lamps, not by the sun) and the rest out of doors.
#[test]
fn a_funnel_under_a_roof_is_drawn_with_its_room() {
    let funnel = ShipPaint::Funnel.index();
    let heights = |mesh: &MeshBuilder| {
        let (corners, triangles) = mesh.to_mesh();
        let of = |&i: &u32| corners[i as usize].pos[1];
        triangles[funnel].iter().map(of).collect::<Vec<f32>>()
    };
    let mut roofed = Vec::new();
    for ship in common::FLEET {
        let layout = common::ship(ship);
        let Some(frame) = ship_drawing::BodyFrame::bare(&layout) else {
            continue;
        };
        for blocker in &layout.blockers {
            let roof = ship_drawing::funnel_roof(&layout, blocker) as f32;
            if roof <= blocker.bottom as f32 {
                continue;
            }
            let mut mesh = MeshBuilder::new(PAINTS);
            ship_drawing::inside(&layout, &mut mesh, Some(&frame));
            ship_drawing::blocker(&mut mesh, &layout, blocker);
            let open = heights(&mesh);
            assert!(!open.is_empty(), "{ship}: none of it out of doors");
            assert!(open.iter().all(|&y| y >= roof - 1e-3), "{ship}: {open:?}");
            let indoor = heights(mesh.indoor.as_ref().expect("an indoor builder"));
            assert!(indoor.iter().all(|&y| y <= roof + 1e-3), "{ship}");
            if !indoor.is_empty() {
                roofed.push(ship);
            }
        }
    }
    assert!(
        roofed.contains(&"small_titanic"),
        "her funnels stand in her officers' quarters: {roofed:?}"
    );
}
