//! What she wears from outside (ADR 0038).

use crate::common;
use drawing::black_line;
use drawing::her_measures::{BOOT_ABOVE, TRANSOM_U};

use drawing::hull_shape::{self, HullShape};
use drawing::livery::{self, ShipLivery};
use drawing::ship_drawing::PAINTS;
use drawing::ship_looks::{self, Srgb};
use drawing::{hull_drawing, MeshBuilder, ShipPaint};
use sim::sinking::ship_opening::{OpeningKind, ShipOpening};

fn paint(name: &str) -> Srgb {
    ship_looks::all().paints[name]
}

const SHIPS: [&str; 7] = [
    "barque",
    "ferry",
    "freighter",
    "steamer",
    "titanic",
    "trawler",
    "tug",
];

/// (place in her space, place on her paint).
fn corners_of(name: &str, paint: ShipPaint) -> Vec<([f32; 3], [f32; 2])> {
    let layout = common::load_ship(name);
    let shape = HullShape::of(&layout);
    let mut mesh = MeshBuilder::new(PAINTS);
    hull_drawing::draw(&mut mesh, &layout, &shape);
    let (corners, triangles) = mesh.to_mesh();
    triangles[paint.index()]
        .iter()
        .map(|&at| {
            let c = corners[at as usize];
            (c.pos, c.uv)
        })
        .collect()
}

/// Laid out up from her waterline's datum, as her houses' walls are.
#[test]
fn the_titanics_white_comes_down_to_a_sheered_line_over_a_gilt_one() {
    let layout = common::load_ship("titanic");
    let line = ship_looks::scheme("titanic").white_line.expect("her line");
    let waterline = layout.structure.as_ref().unwrap().waterline_y;
    let foot = |x: f32| (waterline + line.over_water(x as f64)) as f32;
    let near = 1e-3;
    let white_side = corners_of("titanic", ShipPaint::House);
    assert!(
        white_side.len() > 1000,
        "her decks' sides over it: {}",
        white_side.len()
    );
    let shape = HullShape::of(&layout);
    let top = |station: usize| {
        let line = &shape.lines[0][station];
        line[line.len() - 1].y
    };
    // Where her side steps a deck, the return in to the house's wall is white from that deck up.
    let steps: Vec<f32> = (1..shape.stations.len())
        .filter(|&at| (top(at) - top(at - 1)).abs() > 1.0)
        .map(|at| ((shape.stations[at - 1] + shape.stations[at]) * 0.5) as f32)
        .collect();
    assert_eq!(steps.len(), 6, "a step a deck: {steps:?}");
    for (pos, uv) in &white_side {
        if steps.iter().any(|step| (step - pos[0]).abs() < 0.2) {
            continue;
        }
        assert!(pos[1] >= foot(pos[0]) - near, "white under it at {pos:?}");
        // Upright amidships: its v is its height.
        if pos[0].abs() < 60.0 {
            assert!((uv[1] - pos[1]).abs() < 0.6, "{pos:?} {uv:?}");
        }
    }
    let gilt = line.gilt as f32;
    for (pos, _) in &corners_of("titanic", ShipPaint::Hull) {
        assert!(
            pos[1] <= foot(pos[0]) - gilt + near,
            "black over it at {pos:?}"
        );
    }
    let between = corners_of("titanic", ShipPaint::Gilt);
    assert!(between.len() > 500, "{}", between.len());
    for (pos, _) in &between {
        let under = foot(pos[0]) - pos[1];
        // It runs out at her forward well's edge, a hair under it.
        assert!(
            (-near..=gilt + 6.0 * near).contains(&under),
            "gilt at {pos:?}"
        );
    }
    // Lowest amidships, highest at her stem.
    assert!(foot(0.0) + 2.0 < foot(125.0) && foot(0.0) + 1.0 < foot(-139.0));
    // A ship with no white of her own keeps her shell black to its top.
    assert!(corners_of("steamer", ShipPaint::House).is_empty());
}

#[test]
fn her_flat_stern_is_laid_out_apart() {
    let layout = common::load_ship("freighter");
    let aft = HullShape::of(&layout).stations[0] as f32;
    let corners = corners_of("freighter", ShipPaint::Hull);
    let stern: Vec<_> = corners
        .iter()
        .filter(|(_, uv)| uv[0] > TRANSOM_U - 50.0)
        .collect();
    assert!(!stern.is_empty());
    for (pos, uv) in stern {
        assert!((pos[0] - aft).abs() < 1e-3, "{pos:?}");
        assert!((uv[0] - TRANSOM_U - pos[2]).abs() < 1e-3);
    }
}

#[test]
fn the_titanic_wears_a_white_star_liners_livery() {
    let layout = common::load_ship("titanic");
    let l = ShipLivery::of(&layout);
    assert!(
        l.bands.is_empty(),
        "her gilt is on her plates: {:?}",
        l.bands
    );
    assert!(l.scheme.age < 0.5);
    // Drawn far only (the kit's near).
    assert!(l.ports.len() >= 3, "{:?}", l.ports);
    for row in &l.ports {
        assert!(!row.near);
        assert!(row.span()[0] > 0.5, "{row:?}");
        assert!(row.ports.windows(2).all(|two| two[0][0] < two[1][0]));
    }
    assert!((2.0 * l.port_radius - 0.4).abs() < 0.01);
    // Her names stand on her plates, letter by letter (ADR 0385).
    assert!(l.bow.is_none() && l.stern.is_none() && l.port_of.is_none());
    let hawse = l.hawse.expect("her hawse");
    assert!(hawse[0] > 110.0 && hawse[1] > 0.0, "{hawse:?}");
    let draft = l.draft.expect("her draft marks");
    assert!(draft.fore > 100.0 && draft.aft < -100.0);
    assert!(draft.keel < -9.0 && draft.top > 1.0);
}

#[test]
fn every_ship_wears_her_types_livery() {
    for name in SHIPS {
        let layout = common::load_ship(name);
        let l = ShipLivery::of(&layout);
        let s = ship_looks::scheme(name);
        assert!(!s.bow.is_empty(), "{name}: her name");
        assert!((0.0..=2.0).contains(&s.age), "{name}");
        assert!(l.ports.len() <= livery::ROWS, "{name}");
        for band in &l.bands {
            assert!(band.to > band.from, "{name}: {band:?}");
        }
        if name != "titanic" {
            let bow = l.bow.as_ref().unwrap_or_else(|| panic!("{name}: no name"));
            assert!(bow.foot > 0.0, "{name}: {bow:?}");
        }
        if let Some(stern) = &l.stern {
            // Across her flat stern, or round her counter centred on her sternpost.
            let shape = HullShape::of(&layout);
            let at = shape.stern_u().map_or(TRANSOM_U, |u| u as f32);
            assert_eq!(stern.at, at, "{name}");
            assert!(stern.foot > 0.0, "{name}");
            let line = &shape.lines[0][0];
            let top = line.iter().map(|p| p.y).fold(f64::NEG_INFINITY, f64::max);
            let over = top - l.boot as f64 - (stern.foot + stern.height) as f64;
            assert!(
                over <= stern.foot as f64 + 1e-6,
                "{name}: low on her stern: {stern:?}, {over:.2} over it"
            );
            if let Some(port) = &l.port_of {
                assert!(port.foot < stern.foot && port.foot > 0.0, "{name}");
            }
        }
        assert!(l.draft.is_some(), "{name}: draft marks");
    }
    let age = |n: &str| ship_looks::scheme(n).age;
    assert!(age("titanic") < age("steamer") && age("steamer") < age("tug"));
    assert!(age("tug") < age("trawler"));
    assert_eq!(ship_looks::scheme("barque").bottom, Some(paint("copper")));
    assert!(ship_looks::scheme("ferry").upper.is_some());
    assert_eq!(ship_looks::scheme("tug").funnel, Some(paint("funnel_red")));
    for name in ["freighter", "steamer", "tug"] {
        let l = ShipLivery::of(&common::load_ship(name));
        assert!(l.stern.is_some(), "{name}: her stern name");
    }
}

/// One for one, so the two are never seen out of step as one gives way to the other.
#[test]
fn her_ports_drawn_far_are_her_models_places() {
    for name in ["titanic", "steamer"] {
        let layout = common::load_ship(name);
        let l = ShipLivery::of(&layout);
        let structure = layout.structure.as_ref().unwrap();
        let boot = structure.waterline_y + BOOT_ABOVE;
        let shape = HullShape::of(&layout);
        let hers = structure.openings.iter().filter(|opening| {
            opening.kind == OpeningKind::Porthole
                && opening.facing() == 2
                && opening.joins.iter().any(|j| j == ShipOpening::SEA)
        });
        let hers = hers.flat_map(|opening| drawing::house_windows::ports(&layout, opening));
        let traced = drawing::traced_lights::others(&layout).into_iter();
        let traced = traced.filter(|light| light.kind == OpeningKind::Porthole);
        // Each side's (u, v), as her shell's paint has them there.
        let mut models: [Vec<[f32; 2]>; 2] = [Vec::new(), Vec::new()];
        for port in hers.chain(traced) {
            let (x, y, side) = (port.centre.x, port.centre.y, port.centre.z > 0.0);
            let high = black_line::black_at(&layout, x) - livery::PORT_CLEAR;
            if (boot + livery::PORT_CLEAR..=high).contains(&y) {
                let way = if side { 1 } else { -1 };
                let v = hull_shape::paint_v(&shape, x, y, way, boot);
                models[usize::from(side)].push([shape.paint_u(x) as f32, v as f32]);
            }
        }
        assert!(models.iter().all(|m| !m.is_empty()), "{name}");
        assert!(l.ports.len() <= livery::ROWS, "{name}: {}", l.ports.len());
        for (side, models) in models.iter().enumerate() {
            let way = if side == 1 { 1 } else { -1 };
            let drawn: Vec<[f32; 2]> = l
                .ports
                .iter()
                .filter(|r| r.side == 0 || r.side == way)
                .flat_map(|r| r.ports.iter().copied())
                .collect();
            let near = |a: &[f32; 2], b: &[f32; 2], within: f32| {
                (a[0] - b[0]).abs() < within && (a[1] - b[1]).abs() < within
            };
            // Two of her builders' ports a rim apart are one so far off.
            let rim = 2.0 * l.port_radius;
            for model in models {
                assert!(
                    drawn.iter().any(|d| near(d, model, rim)),
                    "{name}: a model at {model:?} with no port drawn far on it"
                );
            }
            for port in &drawn {
                assert!(
                    models.iter().any(|m| near(m, port, 2e-3)),
                    "{name}: a port drawn far at {port:?} with no model under it"
                );
            }
        }
    }
}

/// The side a run of ports is laid on is told to Shoal as the hand of its faces.
#[test]
fn her_sides_are_told_apart_by_their_hand() {
    let layout = common::load_ship("titanic");
    let shape = HullShape::of(&layout);
    let mut mesh = MeshBuilder::new(PAINTS);
    hull_drawing::draw(&mut mesh, &layout, &shape);
    let (corners, triangles) = mesh.to_mesh();
    let (mut starboard, mut port) = (0, 0);
    for &at in &triangles[ShipPaint::Hull.index()] {
        let c = corners[at as usize];
        if c.uv[0] > TRANSOM_U - 50.0 || c.pos[0].abs() > 100.0 {
            continue;
        }
        if c.pos[2] > 1.0 {
            assert!(c.tangent[3] > 0.0, "{c:?}");
            starboard += 1;
        } else if c.pos[2] < -1.0 {
            assert!(c.tangent[3] < 0.0, "{c:?}");
            port += 1;
        }
    }
    assert!(starboard > 100 && port > 100);
}

/// Ships with no portholes in her data, drawn at every distance.
#[test]
fn rooms_by_her_side_have_ports() {
    let l = ShipLivery::of(&common::load_ship("tug"));
    assert!(!l.ports.is_empty(), "the tug's");
    assert!(l.ports.iter().all(|r| r.near));
}

/// WCAG's relative luminance.
fn luminance(colour: Srgb) -> f32 {
    let linear = colour.map(|c| {
        if c <= 0.04045 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    });
    0.2126 * linear[0] + 0.7152 * linear[1] + 0.0722 * linear[2]
}

/// On paint it stands out from, clear of her anchor, and wholly on her side.
#[test]
fn her_name_is_read_at_her_bow_and_stern() {
    for name in SHIPS {
        if ship_looks::of(name).cut_letters.is_some() {
            continue;
        }
        let layout = common::load_ship(name);
        let livery = ShipLivery::of(&layout);
        let scheme = ship_looks::scheme(name);
        let bow = livery.bow.as_ref().expect("her name at her bow");
        for line in [Some(bow), livery.stern.as_ref(), livery.port_of.as_ref()] {
            let Some(line) = line else { continue };
            let middle = line.foot + 0.5 * line.height;
            let bands = livery.bands.iter().rev();
            let mut over = bands.filter(|band| band.from <= middle && band.to >= middle);
            let behind = over.next().map_or(scheme.hull, |band| Some(band.colour));
            // The client's own black.
            let behind = behind.unwrap_or([0.19, 0.19, 0.2]);
            let (one, other) = (luminance(scheme.lettering), luminance(behind));
            let contrast = (one.max(other) + 0.05) / (one.min(other) + 0.05);
            println!("{name}: {} at {contrast:.1} to 1", line.words);
            assert!(contrast > 4.5, "{name}: {} at {contrast:.1}", line.words);
        }
        let shape = HullShape::of(&layout);
        let boot = layout.structure.as_ref().unwrap().waterline_y + BOOT_ABOVE;
        let half = 0.5 * livery::lettered_width(&bow.words, bow.height as f64);
        for along in [-half, 0.0, half] {
            let sheer = shape.sheer(bow.at as f64 + along) - boot;
            let head = (bow.foot + bow.height) as f64;
            assert!(head < sheer, "{name}: {head:.2} over {sheer:.2}");
        }
        let [hawse, up, radius] = livery.hawse.expect("her hawse pipe");
        let beside = (hawse - bow.at).abs() > half as f32 + radius;
        let under = up + radius < bow.foot || up - radius > bow.foot + bow.height;
        assert!(beside || under, "{name}: her hawse pipe over her name");
    }
}

/// White plate seen from her deck stands out at her side, never lofted in over her planks.
#[test]
fn nothing_of_her_shell_leans_in_over_the_tugs_towing_deck() {
    let layout = common::load_ship("tug");
    let deck = &layout.platforms[0];
    let mut plates = 0;
    for plate in corners_of("tug", ShipPaint::Ceiling).chunks(3) {
        let [a, b, c] = [plate[0].0, plate[1].0, plate[2].0].map(glam::Vec3::from);
        let middle = (a + b + c) / 3.0;
        let along = (middle.x as f64) < deck.area.end().x && a.max(b).max(c).y > 0.05;
        if !along || middle.y < deck.height as f32 {
            continue;
        }
        plates += 1;
        let (out, aft) = (middle.z.abs() as f64, middle.x as f64);
        let edge = deck.area.end().y;
        assert!(
            out > edge || aft < deck.area.position.x,
            "{middle:?} stands in over her deck"
        );
    }
    assert!(plates > 10, "{plates} plates of her bulwark");
}

/// Her stem goes on up at her keel's rake to her sheer, with no box standing out past it.
#[test]
fn her_raked_stem_runs_up_to_her_sheer() {
    for name in ["tug", "trawler", "ferry"] {
        let shape = HullShape::of(&common::load_ship(name));
        let last = shape.stations.len() - 1;
        let foot = |station: usize| shape.lines[0][station][0].y;
        let rises = (last - 4..=last).all(|station| foot(station) > foot(station - 1));
        assert!(rises, "{name}: her stem falls short of her end");
        let sheer = shape.sheer(shape.stations[last]);
        assert!(
            sheer - foot(last) < 0.1,
            "{name}: {sheer} over {}",
            foot(last)
        );
    }
}

#[test]
fn a_stern_line_is_as_wide_as_the_font_letters_it() {
    assert!((livery::lettered_width("LIVERPOOL", 0.7) - 5.3).abs() < 1e-9);
    assert_eq!(livery::lettered_width("", 1.0), 0.0);
}

#[test]
fn she_has_bilge_keels() {
    let layout = common::load_ship("titanic");
    let shape = HullShape::of(&layout);
    let gear = drawing::hull_gear::HullGear::of(&layout, Some(&shape)).expect("her gear");
    let mut mesh = MeshBuilder::new(PAINTS);
    gear.bilge_keels(&mut mesh);
    let (corners, triangles) = mesh.to_mesh();
    let bottom = &triangles[ShipPaint::HullBottom.index()];
    assert!(bottom.len() > 100, "{}", bottom.len());
    let waterline = layout.structure.as_ref().unwrap().waterline_y as f32;
    let (mut port, mut starboard) = (false, false);
    for &at in bottom {
        let p = corners[at as usize].pos;
        assert!(p[1] < waterline, "under her waterline: {p:?}");
        assert!(p[0].abs() < 60.0, "along her middle: {p:?}");
        port |= p[2] < -5.0;
        starboard |= p[2] > 5.0;
    }
    assert!(port && starboard);
}

#[test]
#[ignore = "prints each ship's livery"]
fn print_liveries() {
    for name in SHIPS {
        let l = ShipLivery::of(&common::load_ship(name));
        println!("{name}: {l:?}");
    }
}
