use drawing::flotsam::{self, Flotsam, State};
use drawing::fx_cue::Piece;
use drawing::swell::{Swell, Wave};
use glam::{Vec2, Vec3};

/// The match's and the sea's clocks run together from nothing.
fn run(flotsam: &mut Flotsam, rate: u32, from: u32, frames: u32, entries: &mut usize) {
    for frame in from + 1..=from + frames {
        flotsam.advance(1.0 / rate as f32);
        flotsam.ride(frame as f32 / rate as f32);
        *entries += flotsam.take_entries().len();
    }
}

/// One wave along world x.
fn one_wave(length: f32, amplitude: f32, steepness: f32) -> Swell {
    let k = std::f32::consts::TAU / length;
    Swell {
        waves: vec![Wave {
            dir: Vec2::X,
            k,
            omega: (9.81 * k).sqrt(),
            amplitude,
            steepness,
            phase: 0.3,
        }],
        wind: Vec2::X,
        ..Swell::flat(0.0)
    }
}

fn thrown(piece: Piece, swell: Swell) -> Flotsam {
    let mut flotsam = Flotsam::new();
    flotsam.set_swell(swell);
    flotsam.ride(0.0);
    flotsam.throw(
        piece,
        Vec3::new(0.0, 4.0, 0.0),
        Vec3::new(3.0, 0.0, 0.0),
        Vec2::new(1.0, 0.0),
    );
    flotsam
}

#[test]
fn a_piece_comes_down_where_it_was_sent_and_settles_at_its_float_line() {
    let mut flotsam = thrown(Piece::Crate, Swell::flat(0.0));
    let mut entries = 0;
    run(&mut flotsam, 30, 0, 30 * 8, &mut entries);
    let piece = flotsam.pieces()[0];
    assert_eq!(piece.state, State::Afloat);
    assert!(piece.at.y.abs() < 1e-3, "at its float line: {}", piece.at.y);
    assert!(piece.tilt().length() < 1e-3, "level: {:?}", piece.tilt());
    assert!(piece.velocity().y.abs() < 1e-3, "still");
    assert!(
        (3.0..=6.0).contains(&piece.at.x),
        "down where it was sent, drifting on: {}",
        piece.at.x
    );
    assert_eq!(entries, 1, "one splash");
}

#[test]
fn coming_down_it_plunges_under_its_float_line_and_pops_back() {
    for piece in [Piece::Plank, Piece::Crate, Piece::Chair, Piece::Lifebelt] {
        let mut flotsam = thrown(piece, Swell::flat(0.0));
        let (mut deepest, mut highest_after) = (0.0f32, f32::MIN);
        let mut entries = 0;
        let mut afloat = false;
        for frame in 1..=120 * 4 {
            run(&mut flotsam, 120, frame - 1, 1, &mut entries);
            let flot = flotsam.pieces()[0];
            if flot.state != State::Afloat {
                assert!(!afloat, "{piece:?} never back in the air");
                continue;
            }
            afloat = true;
            if flot.at.y < deepest {
                deepest = flot.at.y;
                highest_after = f32::MIN;
            } else {
                highest_after = highest_after.max(flot.at.y);
            }
        }

        assert!(deepest < -0.1, "{piece:?} plunges under: {deepest}");
        assert!(
            highest_after > 0.002,
            "{piece:?} overshoots back: {highest_after}"
        );
        assert!(highest_after < -deepest, "{piece:?} damped");
        let flot = flotsam.pieces()[0];
        assert!(
            flot.at.y.abs() < 0.01,
            "{piece:?} back at its line: {}",
            flot.at.y
        );
        assert_eq!(entries, 1);
    }
}

#[test]
fn out_of_a_boil_it_comes_up_through_the_face_and_never_hangs_over_it() {
    for piece in [Piece::Plank, Piece::Crate, Piece::Chair, Piece::Lifebelt] {
        let mut flotsam = Flotsam::new();
        flotsam.ride(0.0);
        flotsam.rise(piece, Vec3::new(2.0, 9.0, -1.0), Vec2::X);
        let start = flotsam.pieces()[0];
        assert_eq!(start.state, State::Afloat);
        assert!(start.at.y < -0.1, "{piece:?} from under it: {}", start.at.y);
        let (mut highest, mut entries) = (f32::MIN, 0);
        for frame in 1..=120 * 6 {
            run(&mut flotsam, 120, frame - 1, 1, &mut entries);
            highest = highest.max(flotsam.pieces()[0].at.y);
        }
        assert!(
            (0.0..0.15).contains(&highest),
            "{piece:?} breaks the face by {highest}"
        );
        assert!(flotsam.pieces()[0].at.y.abs() < 0.01, "{piece:?} settled");
        assert_eq!(entries, 0, "{piece:?} falls in from nowhere");
    }
}

fn normal(swell: &Swell, at: Vec3, t: f32) -> Vec3 {
    let h = |x: f32, z: f32| swell.height(Vec2::new(x, z), t);
    let d = 0.05;
    let along = (h(at.x + d, at.z) - h(at.x - d, at.z)) / (2.0 * d);
    let across = (h(at.x, at.z + d) - h(at.x, at.z - d)) / (2.0 * d);
    Vec3::new(-along, 1.0, -across).normalize()
}

#[test]
fn afloat_it_follows_the_slope_of_a_long_wave() {
    for (piece, steepness) in [
        (Piece::Crate, 0.0),
        (Piece::Plank, 0.6),
        (Piece::Lifebelt, 0.6),
    ] {
        let swell = one_wave(40.0, 0.5, steepness);
        let mut flotsam = thrown(piece, swell.clone());
        let mut entries = 0;
        run(&mut flotsam, 60, 0, 60 * 10, &mut entries);
        let (mut steepest, mut worst_tilt, mut worst_height) = (0.0f32, 0.0f32, 0.0f32);
        for frame in 0..60 * 6 {
            run(&mut flotsam, 60, 60 * 10 + frame, 1, &mut entries);
            let flot = flotsam.pieces()[0];
            let t = (60 * 10 + frame + 1) as f32 / 60.0;
            let face = normal(&swell, flot.at, t);
            let up = flot.turn * Vec3::Y;
            steepest = steepest.max(face.angle_between(Vec3::Y));
            worst_tilt = worst_tilt.max(up.angle_between(face));
            worst_height = worst_height
                .max((flot.at.y - swell.height(Vec2::new(flot.at.x, flot.at.z), t)).abs());
        }

        assert!(steepest > 3f32.to_radians(), "the wave slopes");
        // A crate, slow to heave, rides the swell a little higher and lower than the face.
        let (slack, rise): (f32, f32) = if piece == Piece::Crate {
            (1.5, 0.07)
        } else {
            (0.8, 0.03)
        };
        assert!(
            worst_tilt < slack.to_radians(),
            "{piece:?} tilts with the face: off by {}°",
            worst_tilt.to_degrees()
        );
        assert!(
            worst_height < rise,
            "{piece:?} rises and falls with it: off by {worst_height}"
        );
    }
}

/// Crest to trough, once it rides the wave.
fn heave(piece: Piece, swell: &Swell) -> f32 {
    let mut flotsam = thrown(piece, swell.clone());
    let mut entries = 0;
    run(&mut flotsam, 60, 0, 60 * 8, &mut entries);
    let (mut low, mut high) = (f32::MAX, f32::MIN);
    for frame in 0..60 * 4 {
        run(&mut flotsam, 60, 60 * 8 + frame, 1, &mut entries);
        let y = flotsam.pieces()[0].at.y;
        low = low.min(y);
        high = high.max(y);
    }
    high - low
}

#[test]
fn a_lifebelt_rides_short_waves_a_crate_wallows_and_both_ride_the_swell() {
    let chop = one_wave(1.5, 0.04, 0.0);
    let belt = heave(Piece::Lifebelt, &chop);
    let crate_ = heave(Piece::Crate, &chop);
    assert!(belt > 0.05, "a lifebelt rides the chop: {belt}");
    assert!(
        crate_ < belt * 0.5,
        "a crate bobs less on it: {crate_} to {belt}"
    );

    let swell = one_wave(48.0, 0.5, 0.0);
    for piece in [Piece::Lifebelt, Piece::Crate] {
        let rode = heave(piece, &swell);
        assert!(
            (rode - 1.0).abs() < 0.1,
            "{piece:?} rides the swell: {rode}"
        );
    }
}

#[test]
fn the_waves_carry_it_to_and_fro_and_the_wind_and_her_drift_take_it_on() {
    let swell = one_wave(30.0, 0.5, 0.8);
    let mut flotsam = thrown(Piece::Plank, swell);
    let mut entries = 0;
    run(&mut flotsam, 60, 0, 60 * 5, &mut entries);
    let start = flotsam.pieces()[0].at.x;
    let (mut back, mut on) = (false, false);
    let mut last = start;
    for frame in 0..60 * 20 {
        run(&mut flotsam, 60, 60 * 5 + frame, 1, &mut entries);
        let x = flotsam.pieces()[0].at.x;
        back |= x < last;
        on |= x > last;
        last = x;
    }
    assert!(back && on, "to and fro with the waves");
    assert!(
        last - start > 2.0,
        "and on downwind, away from her: {}",
        last - start
    );
}

#[test]
fn a_sea_that_goes_by_her_takes_it_along() {
    let swell = Swell {
        going: Vec2::new(-5.0, 1.0),
        ..Swell::flat(0.0)
    };
    let mut flotsam = thrown(Piece::Crate, swell);
    let mut entries = 0;
    run(&mut flotsam, 30, 0, 30 * 12, &mut entries);
    let goes = flotsam.pieces()[0].velocity();
    let off = Vec2::new(goes.x, goes.z).distance(Vec2::new(-5.0, 1.0));
    assert!(off < 0.4, "with the water, but for wind and drift: {goes}");
}

#[test]
fn it_moves_the_same_at_any_frame_rate() {
    let swell = Swell {
        waves: vec![
            one_wave(40.0, 0.5, 0.6).waves[0],
            Wave {
                dir: Vec2::new(0.6, 0.8),
                ..one_wave(7.0, 0.1, 0.5).waves[0]
            },
        ],
        ..one_wave(40.0, 0.5, 0.6)
    };
    for piece in [Piece::Plank, Piece::Crate, Piece::Chair, Piece::Lifebelt] {
        let mut slow = thrown(piece, swell.clone());
        let mut fast = thrown(piece, swell.clone());
        let (mut slow_entries, mut fast_entries) = (0, 0);
        for second in 0..6 {
            run(&mut slow, 30, second * 30, 30, &mut slow_entries);
            run(&mut fast, 120, second * 120, 120, &mut fast_entries);
            let (one, other) = (slow.pieces()[0], fast.pieces()[0]);
            assert_eq!(one.state, other.state);
            assert!(
                one.at.distance(other.at) < 1e-3,
                "{piece:?} at {:?} and {:?}",
                one.at,
                other.at
            );
            for axis in [Vec3::X, Vec3::Y] {
                let (a, b) = (one.turn * axis, other.turn * axis);
                assert!(a.distance(b) < 1e-3, "{piece:?} turned alike: {a} and {b}");
            }
        }
        assert_eq!((slow_entries, fast_entries), (1, 1));
    }
}

#[test]
fn each_piece_coming_down_splashes_once_scaled_by_its_fall() {
    let mut flotsam = Flotsam::new();
    flotsam.ride(0.0);
    flotsam.throw(
        Piece::Crate,
        Vec3::new(0.0, 12.0, 0.0),
        Vec3::new(4.0, 0.0, 0.0),
        Vec2::X,
    );
    flotsam.throw(
        Piece::Lifebelt,
        Vec3::new(0.0, 1.0, 5.0),
        Vec3::new(2.0, 0.0, 5.0),
        Vec2::X,
    );
    let mut seen = Vec::new();
    for frame in 1..=90 {
        flotsam.advance(1.0 / 30.0);
        flotsam.ride(frame as f32 / 30.0);
        seen.extend(flotsam.take_entries());
    }
    assert_eq!(seen.len(), 2, "one each");
    let crate_ = seen.iter().find(|e| e.at.z < 2.0).unwrap();
    let belt = seen.iter().find(|e| e.at.z > 2.0).unwrap();
    assert!(crate_.strength > belt.strength, "the longer fall harder");
    assert!(crate_.size > belt.size, "the crate's bigger");
    assert!(crate_.at.y.abs() < 1e-4, "on the face");
    assert!(flotsam.take_entries().is_empty());
}

#[test]
fn far_from_the_eye_it_rides_only_the_waves_drawn_there() {
    let mut swell = one_wave(40.0, 0.5, 0.0);
    swell.waves.push(one_wave(1.2, 0.05, 0.0).waves[0]);
    swell.fade_start = 400.0;
    swell.fade_end = 2500.0;
    let mut near = thrown(Piece::Lifebelt, swell.clone());
    let mut far = thrown(Piece::Lifebelt, swell.clone());
    near.see_from(Vec3::new(3.0, 2.0, 2.0));
    far.see_from(Vec3::new(3.0, 2.0, 120.0));
    let mut entries = 0;
    run(&mut near, 60, 0, 60 * 6, &mut entries);
    run(&mut far, 60, 0, 60 * 6, &mut entries);
    let only_swell = one_wave(40.0, 0.5, 0.0);
    let t = 6.0;
    let at = far.pieces()[0].at;
    assert!(
        (at.y - only_swell.height(Vec2::new(at.x, at.z), t)).abs() < 0.02,
        "far off, on the swell alone"
    );
    let at = near.pieces()[0].at;
    assert!(
        (at.y - swell.height(Vec2::new(at.x, at.z), t)).abs() < 0.03,
        "by the eye, on every wave"
    );
}

#[test]
fn never_more_than_its_cap() {
    let mut flotsam = Flotsam::new();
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
        flotsam.ride(2.0 * (index + 1) as f32);
    }

    assert_eq!(flotsam.count(), flotsam::CAP);
    flotsam.clear();
    assert_eq!(flotsam.count(), 0);
    assert!(flotsam.take_entries().is_empty(), "nothing left to splash");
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
