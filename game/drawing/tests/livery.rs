//! What she wears from outside (ADR 0038): her Titanic's B and A decks' sides her houses' white
//! over her black, her gold line under it, her ports in rows where her data has them, her name
//! on her bow and stern, her draft marks, her bilge keels; and each type its own scheme.

use crate::common;

use drawing::hull_drawing::{self, BOOT_ABOVE, TRANSOM_U};
use drawing::hull_shape::HullShape;
use drawing::livery::{self, ShipLivery, Srgb};
use drawing::ship_drawing::PAINTS;
use drawing::ship_looks;
use drawing::{MeshBuilder, ShipPaint};
use sim::sinking::ship_opening::{OpeningKind, ShipOpening};

/// A paint of the ships' looks, by its name there.
fn paint(name: &str) -> Srgb {
    ship_looks::all().paints[name]
}

const SHIPS: [&str; 8] = [
    "barque",
    "ferry",
    "freighter",
    "small_titanic",
    "steamer",
    "titanic",
    "trawler",
    "tug",
];

/// Her shell's corners of a paint: (place in her space, place on her paint).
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

/// Her shell over her B deck (`white_above`) is white where it stands a deck higher still, laid
/// out up from her waterline's datum as her houses' walls are; her black stops at it there, and
/// runs to her sheer where her shell stands lower (her forecastle).
#[test]
fn the_titanics_upper_decks_sides_are_white() {
    let layout = common::load_ship("titanic");
    let white = layout.white_above as f32;
    let white_side = corners_of("titanic", ShipPaint::House);
    assert!(
        white_side.len() > 1000,
        "her B and A decks' sides: {}",
        white_side.len()
    );
    for (pos, uv) in &white_side {
        assert!(pos[1] >= white - 1e-3, "white under her B deck at {pos:?}");
        // Upright there: its v is its height.
        assert!((uv[1] - pos[1]).abs() < 0.6, "{pos:?} {uv:?}");
    }
    let black = corners_of("titanic", ShipPaint::Hull);
    // Amidships her black stops at her B deck; at her forecastle it runs to her sheer.
    let amidships = black
        .iter()
        .filter(|(p, _)| p[0].abs() < 10.0)
        .map(|(p, _)| p[1])
        .fold(f32::MIN, f32::max);
    assert!((amidships - white).abs() < 1e-3, "{amidships}");
    let forecastle = black
        .iter()
        .filter(|(p, _)| p[0] > 115.0)
        .map(|(p, _)| p[1])
        .fold(f32::MIN, f32::max);
    assert!(forecastle > white + 1.5, "{forecastle}");
    // A ship with no white_above keeps her shell black to its top.
    assert!(corners_of("steamer", ShipPaint::House).is_empty());
}

/// Her flat stern is laid out from TRANSOM_U along `u`, apart from her sides.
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
    let boot = (layout.structure.as_ref().unwrap().waterline_y + BOOT_ABOVE) as f32;
    // A gold line a little under her B deck.
    let line = l.bands.last().expect("her sheer line");
    assert_eq!(line.colour, paint("gold"));
    let top = layout.white_above as f32 - boot;
    assert!(line.to < top && line.to > top - 0.5, "{line:?}");
    assert!((line.to - line.from - 0.12).abs() < 1e-4);
    // New: little weathering.
    assert!(l.scheme.age < 0.5);
    // Her ports in rows where her data has them, drawn far only (the kit's near), each row
    // over her waterline and under her black's top, the 0.4 m of a Titanic's.
    assert!(l.ports.len() >= 3, "{:?}", l.ports);
    for row in &l.ports {
        assert!(!row.near);
        assert!(row.v > 0.5 && row.v < top, "{row:?}");
        assert!(row.pitch > 0.0, "{row:?}");
    }
    assert!((2.0 * l.port_radius - 0.4).abs() < 0.01);
    // Her name on her bow, her stern's and her port's on her stern.
    let bow = l.bow.as_ref().expect("her name on her bow");
    assert_eq!(bow.words, "TITANIC");
    assert!(bow.at > 90.0 && bow.foot > line.to, "{bow:?}");
    assert!((bow.height - 0.455).abs() < 0.01);
    // Her anchors' hawse rusts down her bow.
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
        let s = livery::scheme(name);
        assert!(!s.bow.is_empty(), "{name}: her name");
        assert!((0.0..=2.0).contains(&s.age), "{name}");
        assert!(l.ports.len() <= livery::ROWS, "{name}");
        for band in &l.bands {
            assert!(band.to > band.from, "{name}: {band:?}");
        }
        let bow = l.bow.as_ref().unwrap_or_else(|| panic!("{name}: no name"));
        assert!(bow.foot > 0.0, "{name}: {bow:?}");
        if let Some(stern) = &l.stern {
            // Across her flat stern, or round her counter centred on her sternpost.
            let shape = HullShape::of(&layout);
            let at = shape.stern_u().map_or(TRANSOM_U, |u| u as f32);
            assert_eq!(stern.at, at, "{name}");
            assert!(stern.foot > 0.0, "{name}");
            if let Some(port) = &l.port_of {
                assert!(port.foot < stern.foot && port.foot > 0.0, "{name}");
            }
        }
        assert!(l.draft.is_some(), "{name}: draft marks");
    }
    // The working ships are more worn than the liner, the trawler most.
    let age = |n: &str| livery::scheme(n).age;
    assert!(age("titanic") < age("steamer") && age("steamer") < age("tug"));
    assert!(age("tug") < age("trawler"));
    // Each its own: the barque's bottom copper, the ferry's upper strake white, the tug's
    // funnel red.
    assert_eq!(livery::scheme("barque").bottom, Some(paint("copper")));
    assert!(livery::scheme("ferry").upper.is_some());
    assert_eq!(livery::scheme("tug").funnel, Some(paint("funnel_red")));
    // Her stern name fits across a broad stern.
    for name in ["freighter", "titanic", "tug"] {
        let l = ShipLivery::of(&common::load_ship(name));
        assert!(l.stern.is_some(), "{name}: her stern name");
    }
}

/// Her ports drawn far stand exactly where the kit's models of her data's stand near, side by
/// side, one for one: every model's middle is a port of a run on its side, and every port of a
/// run is a model's, so the two are never seen out of step as one gives way to the other.
#[test]
fn her_ports_drawn_far_are_her_models_places() {
    for name in ["titanic", "small_titanic", "steamer"] {
        let layout = common::load_ship(name);
        let l = ShipLivery::of(&layout);
        let structure = layout.structure.as_ref().unwrap();
        let boot = (structure.waterline_y + BOOT_ABOVE) as f32;
        let black = livery::black_top(&layout) as f32;
        let shape = HullShape::of(&layout);
        // The models' places, each side's: (v, u), `u` as her shell's paint has it there.
        let mut models: [Vec<(f32, f32)>; 2] = [Vec::new(), Vec::new()];
        for opening in &structure.openings {
            let y = opening.centre.y as f32;
            if opening.kind == OpeningKind::Porthole
                && opening.facing() == 2
                && opening.joins.iter().any(|j| j == ShipOpening::SEA)
                && y >= boot + livery::PORT_CLEAR as f32
                && y <= black - livery::PORT_CLEAR as f32
            {
                for port in drawing::house_trim::ports(opening) {
                    let side = usize::from(opening.centre.z > 0.0);
                    models[side].push((y - boot, shape.paint_u(port.centre.x) as f32));
                }
            }
        }
        assert!(models.iter().all(|m| !m.is_empty()), "{name}");
        assert!(l.ports.len() <= livery::ROWS, "{name}: {}", l.ports.len());
        for (side, models) in models.iter().enumerate() {
            let way = if side == 1 { 1 } else { -1 };
            let drawn: Vec<(f32, f32)> = l
                .ports
                .iter()
                .filter(|r| r.side == 0 || r.side == way)
                .flat_map(|r| r.middles().into_iter().map(move |u| (r.v, u)))
                .collect();
            assert_eq!(drawn.len(), models.len(), "{name} side {way}");
            let near = |a: &(f32, f32), b: &(f32, f32)| {
                (a.0 - b.0).abs() < 1e-3 && (a.1 - b.1).abs() < 2e-3
            };
            for model in models {
                assert!(
                    drawn.iter().any(|d| near(d, model)),
                    "{name}: a model at {model:?} with no port drawn far on it"
                );
            }
            for port in &drawn {
                assert!(
                    models.iter().any(|m| near(m, port)),
                    "{name}: a port drawn far at {port:?} with no model under it"
                );
            }
        }
    }
}

/// Her starboard side's plating has a positive hand, her port side's a negative: the side a
/// run of her ports is laid on is told to Shoal as the hand of the faces it is drawn on.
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

/// Ships with no portholes in her data have rows where her lived-in rooms meet her side,
/// drawn at every distance.
#[test]
fn rooms_by_her_side_have_ports() {
    let l = ShipLivery::of(&common::load_ship("tug"));
    assert!(!l.ports.is_empty(), "the tug's");
    assert!(l.ports.iter().all(|r| r.near));
}

/// The block font's words are worked out the same on both sides of the client's glue.
#[test]
fn a_stern_line_is_as_wide_as_the_font_letters_it() {
    assert!((livery::lettered_width("LIVERPOOL", 0.7) - 5.3).abs() < 1e-9);
    assert_eq!(livery::lettered_width("", 1.0), 0.0);
}

/// A bilge keel stands out from her bottom either side along her middle, in her bottom's paint.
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
