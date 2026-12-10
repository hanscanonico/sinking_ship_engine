//! The day through her panes and what her rooms show and mirror (Unity's LitPanesTests,
//! WindowDaylightTests and EyeReflectionTests).

use crate::common;

use drawing::eye_reflection::{self, EyeReflection, Probe};
use drawing::lit_panes;
use drawing::window_daylight::{self, Pane, WindowDaylight};
use glam::{EulerRot, Quat, Vec3 as GVec3};
use sim::ship_layout::ShipLayout;
use sim::ship_pose::ShipPose;
use sim::sinking::cell_map::CellMap;
use sim::sinking::ship_opening::OpeningKind;
use sim::sinking::ship_power::Power;
use sim::transform3d::Transform3D;
use sim::vec3::Vec3;
use std::sync::Arc;

/// A filament's colour, as Shoal's `kelvin(2900)` gives it near enough: warm.
const FILAMENT: GVec3 = GVec3::new(1.0, 0.42, 0.13);

#[test]
fn a_lit_rooms_pane_glows_only_as_the_day_goes() {
    let afternoon = window_daylight::nits(window_daylight::HIGH_SUN);
    assert_eq!(
        lit_panes::glow(afternoon),
        0.0,
        "in the afternoon's full day, dark glass"
    );
    assert_eq!(
        lit_panes::glow(0.0),
        lit_panes::NITS,
        "once the sun is down, the room's own light"
    );
    assert!(
        lit_panes::glow(window_daylight::nits(4.0)) > lit_panes::glow(window_daylight::nits(20.0))
    );
    const { assert!(lit_panes::LINING.z < lit_panes::LINING.x, "warm") };
    const { assert!(lit_panes::LINING.z > 0.5, "but not the filament's orange") };
}

#[test]
fn a_room_shows_through_its_pane_by_day_and_by_its_lamps() {
    let afternoon = window_daylight::nits(window_daylight::HIGH_SUN);
    let day = lit_panes::day_glow(afternoon);
    assert!(
        day > lit_panes::NITS * 0.25,
        "a room lit by the afternoon shows"
    );
    assert!(
        day < afternoon * 0.05,
        "but dim against the day through its glass"
    );
    let by_day = lit_panes::light(
        Power::Dark,
        false,
        lit_panes::glow(afternoon),
        day,
        FILAMENT,
    );
    assert!(
        by_day.max_element() > 0.0,
        "an unlit room still shows by day"
    );
    let dusk = lit_panes::light(
        Power::Main,
        false,
        lit_panes::glow(0.0),
        lit_panes::day_glow(0.0),
        FILAMENT,
    );
    assert!(dusk.z < dusk.x * 0.8, "lamplit: warm");
    assert!(
        lit_panes::light(Power::Emergency, false, lit_panes::NITS, 0.0, FILAMENT).max_element()
            < dusk.max_element(),
        "dim on her emergency power"
    );
    assert_eq!(
        lit_panes::light(Power::Main, true, lit_panes::NITS, day, FILAMENT),
        GVec3::ZERO
    );
}

#[test]
fn a_pane_under_the_sea_goes_out() {
    let mut pose = ShipPose::new(0.0, 0.0, 0.0, Transform3D::IDENTITY);
    pose.levels = vec![-100.0];
    pose.lit = vec![Power::Main as u8];
    assert_eq!(
        lit_panes::power_of(&pose, 0, Vec3::new(0.0, 3.0, 0.0)),
        Power::Main
    );
    assert_eq!(
        lit_panes::power_of(&pose, 0, Vec3::new(0.0, -0.5, 0.0)),
        Power::Dark
    );
    pose.levels[0] = 4.0;
    assert_eq!(
        lit_panes::power_of(&pose, 0, Vec3::new(0.0, 3.0, 0.0)),
        Power::Dark
    );
}

#[test]
fn a_cells_panes_are_shown_as_it_is_lit() {
    assert_eq!(lit_panes::cell_of(&lit_panes::key(12)), Some(12));
    assert!(lit_panes::is_lit(&lit_panes::key(3)));
    assert!(!lit_panes::is_lit("porthole_outer_broken 7"));
    let mut pose = ShipPose::new(0.0, 0.0, 0.0, Transform3D::IDENTITY);
    pose.levels = vec![-100.0, -100.0];
    pose.lit = vec![Power::Main as u8, Power::Dark as u8];
    let mut panes = lit_panes::LitPanes::new(vec![
        (0, Vec3::new(0.0, 3.0, 0.0)),
        (1, Vec3::new(5.0, 3.0, 0.0)),
    ]);
    let shown = panes.show(&pose, 0.0, FILAMENT);
    assert_eq!(shown.len(), 2, "every group set the first time");
    assert!(shown[0].shown && !shown[1].shown);
    assert_eq!(panes.lit(), 1);
    assert!(
        panes.show(&pose, 0.0, FILAMENT).is_empty(),
        "nothing changed, nothing set"
    );
    pose.levels[0] = 5.0;
    let shown = panes.show(&pose, 0.0, FILAMENT);
    assert_eq!(shown.len(), 1);
    assert!(!shown[0].shown, "flooded, hidden");
}

#[test]
fn the_day_through_a_pane_dims_as_the_sun_goes_down() {
    use window_daylight::{nits, DAY_NITS, HIGH_SUN, THROUGH};
    assert!((nits(HIGH_SUN) - DAY_NITS * THROUGH).abs() < 0.01);
    assert_eq!(
        nits(60.0),
        nits(HIGH_SUN),
        "no brighter than the afternoon's"
    );
    assert!(nits(5.0) < nits(20.0));
    assert_eq!(nits(-3.0), 0.0, "none once the sun is down");

    // Unity's Euler(38, 35, 0) × forward: its light pitched 38° down.
    let forward =
        Quat::from_euler(EulerRot::YXZ, 35f32.to_radians(), 38f32.to_radians(), 0.0) * GVec3::Z;
    assert!((window_daylight::sun_degrees(forward) - 38.0).abs() < 0.01);
}

/// The steamer's panes that show the day, as `port_fittings` lays them on her portholes and
/// windows (its kit is the client's, so laid here from her openings: each facing into a cell).
fn panes_of(layout: &ShipLayout) -> Vec<Pane> {
    let structure = layout.structure.clone().unwrap();
    let cells = CellMap::new(structure.clone());
    let mut panes = Vec::new();
    for opening in &structure.openings {
        if opening.kind != OpeningKind::Porthole && opening.kind != OpeningKind::Window {
            continue;
        }

        for way in [-1.0, 1.0] {
            let inward = match opening.facing() {
                0 => Vec3::new(way, 0.0, 0.0),
                2 => Vec3::new(0.0, 0.0, way),
                _ => continue,
            };
            if cells.cell_at(opening.centre + inward * 0.5) == CellMap::NONE {
                continue;
            }

            panes.push(Pane {
                at: drawing::axes::point(opening.centre),
                inward: drawing::axes::point(inward),
                wide: 0.3,
                high: 0.3,
            });
        }
    }

    panes
}

#[test]
fn the_steamers_panes_let_the_day_into_her_rooms() {
    let layout = common::load_ship("steamer");
    let panes = panes_of(&layout);
    assert!(
        panes.len() > 10,
        "her ports and windows let the day in: {}",
        panes.len()
    );
    let day = WindowDaylight::new(panes.clone());
    let structure = layout.structure.clone().unwrap();
    let cells = structure.cells.len();
    let mut pose = ShipPose::new(0.0, 0.0, 0.0, Transform3D::IDENTITY);
    pose.levels = vec![-100.0; cells];
    pose.lit = vec![0; cells];
    pose.cells = Some(Arc::new(CellMap::new(structure)));
    let eye = panes[0].at + panes[0].inward;
    let lit = day.show(&pose, eye, window_daylight::nits(window_daylight::HIGH_SUN));
    assert!(!lit.is_empty(), "the panes near the eye let the day in");
    assert!(lit.len() <= window_daylight::MOST);
    for light in &lit {
        assert!((light.at - eye).length() < window_daylight::REACH);
    }

    assert!(day.show(&pose, eye, 0.0).is_empty(), "no day at night");
    pose.levels = vec![100.0; cells];
    assert!(
        day.show(&pose, eye, window_daylight::nits(window_daylight::HIGH_SUN))
            .is_empty(),
        "a flooded room lets no day in"
    );
}

#[test]
fn the_probe_lies_over_the_eyes_room_and_is_off_out_of_it() {
    let layout = common::ship("steamer");
    let cells = Arc::new(CellMap::new(layout.structure.clone().unwrap()));
    let mut reflection = EyeReflection::new(layout.clone(), Some(cells.clone()));
    assert!(
        (eye_reflection::multiplier() * eye_reflection::SKY - eye_reflection::SEEN).abs() < 1e-4
    );
    let mut tried = 0;
    for room in &layout.rooms {
        if tried >= 6 {
            break;
        }

        if room.crawl_space || room.area.size.x < 2.0 || room.area.size.y < 2.0 {
            continue;
        }

        let middle = room.area.get_center();
        let eye = Vec3::new(middle.x, room.floor_height + 1.6, middle.y);
        let renders = reflection.renders;
        let now = tried as f32 * 10.0;
        let probe = reflection.show(eye, now);
        if reflection.room() < 0 {
            continue;
        }

        tried += 1;
        assert_eq!(
            reflection.renders,
            renders + 1,
            "{}: one capture as the eye comes in",
            room.name
        );
        let Probe::Capture(captured) = probe else {
            panic!("{}: captured", room.name);
        };
        let (min, max) = eye_reflection::box_of(&layout.rooms[captured.room], Some(&cells));
        assert_eq!((captured.box_min, captured.box_max), (min, max));
        let at = drawing::axes::point(eye);
        assert!(
            at.cmpge(min).all() && at.cmple(max).all(),
            "{}: the eye stands in its box",
            room.name
        );
        assert!(max.y - min.y > 1.8, "{}: floor to deckhead", room.name);
        assert!(captured.capture.cmpge(min).all() && captured.capture.cmple(max).all());
        assert_eq!(
            reflection.show(eye, now + 1.0),
            Probe::Keep,
            "not again within AGAIN"
        );
    }

    assert!(tried > 2, "the steamer's rooms are mirrored");
    assert_eq!(
        reflection.show(Vec3::new(0.0, 60.0, 0.0), 100.0),
        Probe::Off
    );
    assert_eq!(reflection.room(), -1);
}
