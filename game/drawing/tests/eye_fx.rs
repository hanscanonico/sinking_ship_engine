//! What the eye sees of the water, and the wreckage on the sea (C4): Unity's FlotsamTests,
//! LensDropsTests and EyeWaterTests (the EyeFill ones are C3's), with SwimVeil's steps.

use drawing::eye_water::{self, EyeWater};
use drawing::flotsam::{self, Flotsam, State};
use drawing::fx_cue::Piece;
use drawing::lens_drops::{self, LensDrops};
use drawing::swim_veil;
use glam::{Vec2, Vec3};
use sim::sinking::cell_map::CellMap;
use sim::sinking::ship_power::Power;

#[test]
fn a_piece_comes_down_where_it_was_sent_and_drifts_away() {
    let mut flotsam = Flotsam::new(None);
    flotsam.throw(
        Piece::Crate,
        Vec3::new(0.0, 4.0, 0.0),
        Vec3::new(3.0, 0.0, 0.0),
        Vec2::new(1.0, 0.0),
    );
    assert_eq!(flotsam.count(), 1);
    for _ in 0..60 {
        flotsam.advance(1.0 / 30.0);
    }

    let piece = flotsam.pieces()[0];
    assert_eq!(piece.state, State::Afloat);
    assert!(piece.at.y.abs() < 1e-4, "afloat on the sea");
    assert!(
        (3.0..=4.0).contains(&piece.at.x),
        "down where it was sent, drifting on away"
    );
    let landed = piece.at.x;
    flotsam.advance(5.0);
    assert!(flotsam.pieces()[0].at.x > landed, "and away from her");
}

#[test]
fn never_more_than_its_cap() {
    let mut flotsam = Flotsam::new(None);
    let pieces = [Piece::Plank, Piece::Crate, Piece::Chair, Piece::Lifebelt];
    for index in 0..flotsam::CAP + 5 {
        let x = index as f32;
        flotsam.throw(
            pieces[index % 4],
            Vec3::new(x, 2.0, 0.0),
            Vec3::new(x, 0.0, 3.0),
            Vec2::new(0.0, 1.0),
        );
        flotsam.advance(2.0);
    }

    assert_eq!(flotsam.count(), flotsam::CAP);
    flotsam.clear();
    assert_eq!(flotsam.count(), 0);
}

#[test]
fn a_piece_rides_the_seas_face_where_asked() {
    let mut flotsam = Flotsam::new(Some(Box::new(|at: Vec3| 0.5 + at.x * 0.01)));
    flotsam.throw(
        Piece::Plank,
        Vec3::new(0.0, 4.0, 0.0),
        Vec3::new(2.0, 0.0, 0.0),
        Vec2::X,
    );
    flotsam.advance(3.0);
    let piece = flotsam.pieces()[0];
    assert_eq!(piece.state, State::Afloat);
    assert!((piece.at.y - (0.5 + piece.at.x * 0.01)).abs() < 1e-5);
}

#[test]
fn its_meshes_are_small_and_low() {
    for (index, mesh) in flotsam::meshes().iter().enumerate() {
        let (corners, _) = mesh.to_mesh();
        assert!(!corners.is_empty(), "piece {index}");
        let top = corners.iter().map(|c| c.pos[1]).fold(f32::MIN, f32::max);
        assert!(top <= 0.15, "piece {index} stands {top} m out of the water");
    }
}

#[test]
fn the_lens_dries_off_over_its_seconds() {
    assert_eq!(lens_drops::wetness(0.0), 1.0);
    assert!((lens_drops::wetness(lens_drops::DRY_SECONDS * 0.5) - 0.5).abs() < 1e-6);
    assert_eq!(lens_drops::wetness(lens_drops::DRY_SECONDS), 0.0);
    assert_eq!(lens_drops::wetness(lens_drops::DRY_SECONDS * 2.0), 0.0);
    let mut s = 0.0;
    while s < lens_drops::DRY_SECONDS {
        assert!(
            lens_drops::wetness(s + 0.1) <= lens_drops::wetness(s),
            "only ever drying"
        );
        s += 0.1;
    }
}

#[test]
fn coming_up_wets_the_lens_and_a_cut_finds_it_dry() {
    let mut lens = LensDrops::new();
    lens.show_eye(3, false);
    assert_eq!(lens.shown(), 0.0, "a first look finds it dry");
    lens.show_eye(3, true);
    assert_eq!(lens.shown(), 0.0, "nothing on it under the water");
    lens.show_eye(3, false);
    assert_eq!(lens.shown(), 1.0, "coming up wets it");
    assert!(lens.wet());
    lens.dry(lens_drops::DRY_SECONDS * 0.5);
    assert!((lens.shown() - 0.5).abs() < 1e-6, "and it dries");
    lens.show_eye(3, true);
    assert_eq!(lens.shown(), 0.0, "going under dries it at once");
    lens.show_eye(3, false);
    lens.show_eye(5, false);
    assert_eq!(lens.shown(), 0.0, "a cut to another eye finds it dry");
    lens.hold_wet(0.5);
    lens.dry(10.0);
    assert_eq!(
        lens.shown(),
        lens_drops::wetness(0.5),
        "held, it never dries"
    );
}

const LEVELS: [f64; 3] = [-3.0, -1.0, f64::NEG_INFINITY];

#[test]
fn the_eye_is_under_its_cells_water_only_below_that_cells_level() {
    assert!(
        eye_water::under_cell(1, -1.2, &LEVELS),
        "under the level of its own cell"
    );
    assert!(!eye_water::under_cell(1, -0.8, &LEVELS), "over it");
    assert!(
        !eye_water::under_cell(0, -1.2, &LEVELS),
        "another cell's water is not its"
    );
    assert!(
        !eye_water::under_cell(2, -50.0, &LEVELS),
        "a dry cell has none"
    );
}

#[test]
fn an_eye_in_no_cell_or_one_the_pose_has_no_level_for_is_not_under_a_cells_water() {
    assert!(
        !eye_water::under_cell(CellMap::NONE, -50.0, &LEVELS),
        "the sea's water is the sea's"
    );
    assert!(!eye_water::under_cell(3, -50.0, &LEVELS));
    assert!(
        !eye_water::under_cell(0, -50.0, &[]),
        "a pose with no water in her"
    );
}

fn luminance(colour: [f32; 3]) -> f32 {
    0.2126 * colour[0] + 0.7152 * colour[1] + 0.0722 * colour[2]
}

#[test]
fn the_murk_is_lit_as_its_cell_is() {
    let main = luminance(eye_water::murk(Power::Main));
    let emergency = luminance(eye_water::murk(Power::Emergency));
    let dark = luminance(eye_water::murk(Power::Dark));
    assert!(main > emergency);
    assert!(emergency > dark);
    assert!(
        dark > 0.0,
        "the fill lends the water before the eye a little"
    );
    let red = eye_water::murk(Power::Emergency);
    assert!(red[0] > red[1], "her emergency lamps burn red");
}

#[test]
fn under_the_water_the_eye_is_held_from_opening_wide() {
    // Less open than her lamp-lit rooms let it, and than the dusk; dulled; green, not cyan.
    const {
        assert!(eye_water::CELL_EXPOSURE > 4.4);
        assert!(eye_water::SEA_EXPOSURE > 9.0);
        assert!(eye_water::SATURATION < -30.0);
        assert!(eye_water::FILTER[2] < eye_water::FILTER[1]);
    }
    let mut water = EyeWater::new();
    let look = water.show(false, Power::Main, true);
    assert!(water.under_sea());
    assert_eq!(look.weight, 1.0, "on under the sea");
    assert_eq!(look.exposure_least, eye_water::SEA_EXPOSURE);
    assert!(!look.fog, "the sea's own murk is the sea renderer's");
    let look = water.show(true, Power::Main, false);
    assert_eq!(look.exposure_least, eye_water::CELL_EXPOSURE);
    assert!(look.fog);
    assert_eq!(
        water.show(false, Power::Main, false).weight,
        0.0,
        "off out of the water"
    );
}

#[test]
fn the_veils_come_in_from_the_edges_by_steps() {
    assert_eq!(swim_veil::step(0.0), 0);
    assert_eq!(swim_veil::step(1.0), swim_veil::LEVELS);
    assert_eq!(swim_veil::step(0.01), 1);
    assert_eq!(
        swim_veil::cold_gone(false, false, 0.0, 10.0),
        0.0,
        "on its feet, no frost"
    );
    assert_eq!(swim_veil::cold_gone(true, false, 2.5, 10.0), 0.75);
    assert_eq!(
        swim_veil::breath_left(true, 0.0, 10.0),
        1.0,
        "out, a full breath"
    );
    let frost = swim_veil::frost(swim_veil::LEVELS);
    assert_eq!(frost.len(), swim_veil::WIDE * swim_veil::HIGH);
    let middle = frost[swim_veil::HIGH / 2 * swim_veil::WIDE + swim_veil::WIDE / 2];
    assert_eq!(middle[3], 0.0, "the middle of the view stays clear");
    assert!(frost[0][3] > 0.5, "a corner frosted over");
    assert!(
        swim_veil::dark(0).iter().all(|p| p[3] == 0.0),
        "no dark on a full breath"
    );
    assert!((0..100)
        .all(|i| (0.0..=1.0).contains(&swim_veil::perlin(i as f32 * 0.37, i as f32 * 0.11))));
}
