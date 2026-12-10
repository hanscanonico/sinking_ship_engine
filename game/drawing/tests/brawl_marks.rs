//! A brace's scuffs (C4): Unity's BrawlMarksTests.

use crate::sinking_common;

use drawing::brawl_marks::{self, Braced, BrawlMarks, Standing};
use sim::faces::Up;
use sim::match_sim::MatchSim;
use sim::player_state::PlayerBody;
use sim::vec3::Vec3;
use std::f64::consts::PI;

fn match_sim() -> MatchSim {
    let (config, _) = sinking_common::sim("", "1701");
    sinking_common::match_sim(&config)
}

/// A seat's entry of a snapshot, braced on the floor under its feet.
/// Standing on a piece and face, at a facing of 0.
fn at(piece: i32, up: i32, feet: Vec3) -> Standing {
    Standing {
        piece,
        up,
        feet,
        facing: 0.0,
    }
}

fn braced(sim: &mut MatchSim, feet: Vec3) -> Braced {
    let snapshot = sim.snapshot();
    let seats = snapshot["seats"].as_records();
    let mut entry = Braced::of(&seats[0]);
    entry.bracing = true;
    entry.out = false;
    entry.state = PlayerBody::Grounded as i32;
    entry.surface = sim.surfaces.borrow().landing(feet, -1);
    entry
}

#[test]
fn the_scuffs_fade_out_to_every_edge_within_their_reach_and_arc() {
    let sim = match_sim();
    let half_arc = sim.config.rules.brace_arc_deg * PI / 180.0;
    let size = brawl_marks::PICTURE_SIZE;
    let picture = brawl_marks::picture(size, half_arc);
    assert_eq!(picture.len(), size * size);
    let mut darkest = 0u8;
    for row in 0..size {
        for column in 0..size {
            let alpha = picture[row * size + column][3];
            darkest = darkest.max(alpha);
            let across = 2.0 * (column as f64 + 0.5) / size as f64 - 1.0;
            let along = 2.0 * (row as f64 + 0.5) / size as f64 - 1.0;
            let reach = (along * along + across * across).sqrt();
            let angle = across.atan2(along).abs();
            if reach >= brawl_marks::SCUFF_TO - 0.01 || angle >= half_arc - 0.01 {
                assert!(alpha <= 8, "its edges fade out: row {row}, column {column}");
            }

            if row == 0 || column == 0 || row == size - 1 || column == size - 1 || along <= 0.0 {
                assert_eq!(
                    alpha, 0,
                    "nothing behind the feet nor at the picture's edge"
                );
            }
        }
    }

    assert!(darkest as f64 / 255.0 > 0.3, "and it shows");
    assert!(
        brawl_marks::at(0.94, 0.0, half_arc)[0] > brawl_marks::at(0.45, 0.0, half_arc)[0],
        "a pale crescent past the dark smudge"
    );
}

#[test]
fn a_brace_scuffs_a_flat_dry_floor_alone() {
    let mut sim = match_sim();
    let feet = Vec3::new(-9.0, 0.0, -4.2);
    let entry = braced(&mut sim, feet);
    let schedule = sim.config.schedule();
    let surfaces = sim.surfaces.borrow();
    let pose = schedule.pose_at(0);
    assert!(
        brawl_marks::scuffed(&entry, feet, &surfaces, &pose),
        "on the main deck"
    );
    let stair = Braced {
        surface: surfaces.ramp_surface(0),
        ..entry
    };
    assert!(
        !brawl_marks::scuffed(&stair, feet, &surfaces, &pose),
        "never on a stair"
    );
    let unbraced = Braced {
        bracing: false,
        ..entry
    };
    assert!(!brawl_marks::scuffed(&unbraced, feet, &surfaces, &pose));
    let swimming = Braced {
        state: PlayerBody::Swimming as i32,
        ..entry
    };
    assert!(!brawl_marks::scuffed(&swimming, feet, &surfaces, &pose));
    let gone = Braced { out: true, ..entry };
    assert!(!brawl_marks::scuffed(&gone, feet, &surfaces, &pose));

    // Her sinking puts that deck under the sea at last: never scuffed there, however shallow.
    let awash = (0..=schedule.end_tick())
        .step_by(30)
        .find(|&tick| {
            let late = schedule.pose_at(tick);
            late.pieces.len() <= 1 && surfaces.wet(feet, &late)
        })
        .expect("her main deck goes under");
    assert!(awash > 0);
    assert!(
        !brawl_marks::scuffed(&entry, feet, &surfaces, &schedule.pose_at(awash)),
        "never under the sea"
    );
}

#[test]
fn the_scuffs_stop_short_of_a_wall_and_a_railing() {
    let sim = match_sim();
    let rules = &sim.config.rules;
    let surfaces = sim.surfaces.borrow();
    let open = Vec3::new(-9.0, 0.0, 1.2);
    assert_eq!(
        brawl_marks::fitted(open, 0.0, surfaces.landing(open, -1), &surfaces, rules),
        1.0,
        "open deck"
    );
    let walls = [
        (
            "the deckhouse's aft wall",
            Vec3::new(-7.35, 0.0, 1.2),
            0.0,
            0.45,
        ),
        (
            "the port railing",
            Vec3::new(-9.0, 0.0, -4.55),
            -PI * 0.5,
            0.45,
        ),
        (
            "the poop deck's forward edge",
            Vec3::new(-14.45, 1.2, 0.0),
            0.0,
            0.45,
        ),
    ];
    for (wall, feet, facing, room) in walls {
        let fit = brawl_marks::fitted(feet, facing, surfaces.landing(feet, -1), &surfaces, rules);
        assert!(fit * brawl_marks::SCUFF_REACH < room, "short of {wall}");
        assert!(
            fit * brawl_marks::SCUFF_REACH >= rules.body_radius - 0.0001,
            "never under the body's radius: {wall}"
        );
    }
}

#[test]
fn one_mark_to_a_seat_shown_while_it_braces_and_gone_on_a_seek() {
    let mut sim = match_sim();
    let seats = sim.config.seats as usize;
    let open = Vec3::new(-9.0, 0.0, 1.2);
    let wall = Vec3::new(-7.35, 0.0, 1.2);
    let entry = braced(&mut sim, open);
    let at_wall = braced(&mut sim, wall);
    let pose = sim.config.schedule().pose_at(0);
    let surfaces = sim.surfaces.borrow();
    let mut marks = BrawlMarks::new(seats, &sim.config.rules);
    assert_eq!(marks.count(), seats, "one to a seat");
    let deck = Up::Deck as i32;
    for seat in 0..seats as i32 {
        assert!(
            marks.show(seat, &entry, at(0, deck, open), false, &surfaces, &pose),
            "every seat bracing has its own"
        );
    }

    assert!(
        !marks.show(
            seats as i32,
            &entry,
            at(0, deck, open),
            false,
            &surfaces,
            &pose
        ),
        "none past the seats"
    );
    assert_eq!(marks.fit(0), 1.0);
    let decal = marks.decal(0).expect("drawn");
    assert!((decal.size - (2.0 * brawl_marks::SCUFF_REACH) as f32).abs() < 1e-4);
    assert_eq!(decal.at, open, "at the feet, in her ship space");
    assert!(
        !marks.show(1, &entry, at(0, deck, open), true, &surfaces, &pose),
        "never the eyes' own"
    );
    assert!(
        !marks.show(2, &entry, at(1, deck, open), false, &surfaces, &pose),
        "never once she has broken"
    );
    assert!(
        !marks.show(3, &entry, at(0, deck + 1, open), false, &surfaces, &pose),
        "never on another face"
    );
    let unbraced = Braced {
        bracing: false,
        ..entry
    };
    assert!(
        !marks.show(0, &unbraced, at(0, deck, open), false, &surfaces, &pose),
        "gone as the brace ends"
    );
    assert!(marks.decal(0).is_none());

    // Planted against the deckhouse's wall, the mark is fitted short of it, at once.
    assert!(marks.show(4, &at_wall, at(0, deck, wall), false, &surfaces, &pose));
    assert!(marks.fit(4) < 1.0, "fitted again as the body is moved");
    marks.clear();
    for seat in 0..seats {
        assert!(!marks.shown(seat), "every mark gone on a seek");
        assert!(marks.decal(seat).is_none());
    }
}
