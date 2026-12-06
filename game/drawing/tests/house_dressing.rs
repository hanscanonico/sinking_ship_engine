//! A house's outside (ADR 0038): a casing on an open deck trimmed as a house is, its roof
//! covered; a house's face with no light of her data's given a row of windows, dressed as
//! hers are.

mod common;

use drawing::fittings::{EveryPart, Fittings, Indoors};
use drawing::house_trim::{self, PortLights};
use drawing::port_fittings;
use sim::ship_layout::ShipLayout;
use sim::sinking::cell_map::CellMap;
use std::sync::Arc;

fn indoors(layout: &ShipLayout) -> Indoors<'static> {
    let cells = CellMap::new(layout.structure.clone().expect("a structure"));
    Arc::new(move |point: glam::Vec3| cells.cell_at(drawing::axes::to_sim(point)) != CellMap::NONE)
}

/// (casing faces, house faces, made windows, roofs) of a ship.
fn tally(layout: &ShipLayout) -> (usize, usize, usize, usize) {
    let inside = indoors(layout);
    let lights = PortLights::new(layout.structure.as_deref());
    let (mut casings, mut houses, mut windows, mut roofs) = (0, 0, 0, 0);
    for wall in &layout.blockers {
        if house_trim::is_roof(layout, wall, &*inside) {
            roofs += 1;
        }
        for face in house_trim::faces(wall, Some(&*inside)) {
            if !face.room {
                casings += 1;
                assert!(
                    house_trim::windows(&face, &[]).is_empty(),
                    "a casing has none"
                );
                continue;
            }
            houses += 1;
            let lit = house_trim::ports_in(&face, &lights);
            let made = house_trim::windows(&face, &lit);
            for &along in &made {
                assert!(along >= face.from + house_trim::WINDOW_END - 1e-9);
                assert!(along <= face.to - house_trim::WINDOW_END + 1e-9);
            }
            if !lit.is_empty() {
                assert!(made.is_empty(), "her data's lights stand alone");
            }
            windows += made.len();
        }
    }
    (casings, houses, windows, roofs)
}

#[test]
fn the_titanics_boat_deck_casings_are_trimmed_and_roofed() {
    let layout = common::load_ship("titanic");
    let (casings, houses, _, roofs) = tally(&layout);
    assert!(casings >= 8, "{casings}");
    assert!(houses > 50, "{houses}");
    assert!(roofs >= 4, "{roofs}");
}

#[test]
fn houses_with_no_lights_of_her_data_have_windows() {
    let mut any = 0;
    for name in common::FLEET {
        let layout = common::load_ship(name);
        if layout.structure.is_none() {
            continue;
        }
        let (casings, houses, windows, roofs) = tally(&layout);
        println!("{name}: {casings} casing faces, {houses} house faces, {windows} windows, {roofs} roofs");
        any += windows;
    }
    assert!(any > 0);
}

/// The windows made are dressed as her data's are: a frame each, its pane on each face.
#[test]
fn made_windows_are_dressed_as_hers() {
    let layout = Arc::new(common::load_ship("steamer"));
    let (_, _, windows, _) = tally(&layout);
    let kit = EveryPart;
    let mut fittings = Fittings::new(&kit, &layout, Some(indoors(&layout)));
    port_fittings::dress(&mut fittings);
    let data = layout
        .structure
        .as_ref()
        .unwrap()
        .openings
        .iter()
        .filter(|o| o.kind == sim::sinking::ship_opening::OpeningKind::Window)
        .count();
    let frames = fittings
        .counts()
        .get(port_fittings::WINDOW)
        .copied()
        .unwrap_or(0);
    assert!(windows > 0, "the steamer's");
    assert!(
        frames >= data + windows,
        "{frames} frames, {data} + {windows} windows"
    );
}
