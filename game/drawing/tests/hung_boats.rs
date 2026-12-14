//! Lifeboats hung from their davits, held to her data.

use crate::common;

use drawing::boat_fittings;
use drawing::fittings::{EveryPart, Fittings};
use drawing::hinge_swing::{Swing, STEP};
use drawing::hung_boats::{self as hung, plumb, swing_step};
use sim::vec2::Vec2;
use sim::vec3::Vec3;
use std::f64::consts::PI;

#[test]
fn the_steamer_hangs_boats_each_side_of_her_boat_deck() {
    let steamer = common::ship("steamer");
    let (mut port, mut starboard) = (0, 0);
    for run in hung::runs(&steamer) {
        assert!((run.deck - 2.5).abs() < 1e-6, "off her boat deck");
        assert!(
            (run.limit - 15.0 * PI / 180.0).abs() < 1e-9,
            "her boats' list limit"
        );
        if run.side < 0 {
            port += run.boats.len();
        } else {
            starboard += run.boats.len();
        }
    }
    assert!(port > 0, "to port");
    assert!(starboard > 0, "to starboard");
    let hanging = hung::hang(&EveryPart, &steamer);
    let pieces: usize = hanging.iter().map(|(_, pieces)| pieces.len()).sum();
    assert_eq!(
        pieces,
        (port + starboard) * 8,
        "a boat, its cover, and a davit, blocks and fall at each end"
    );
}

/// Never planted where bodies walk through it, nor nearer the deck beneath than its headroom.
#[test]
fn no_boat_hangs_over_a_deck() {
    for ship in common::FLEET {
        let layout = common::ship(ship);
        for run in hung::runs(&layout) {
            for &at in &run.boats {
                let named = format!("{ship}'s boat at {at} off {}", run.deck);
                for across in [run.middle() - 0.5, run.middle(), run.middle() + 0.5] {
                    let beneath = hung::deck_under(&layout, Vec2::new(at, across), run.deck - 0.01);
                    assert!(
                        beneath.is_nan() || run.deck - beneath >= hung::HEADROOM,
                        "{named} hangs over a deck {} m down",
                        run.deck - beneath
                    );
                }
                for platform in &layout.platforms {
                    let over = platform.contains(at, run.middle());
                    assert!(
                        !(over && platform.height >= run.deck - 0.01),
                        "{named} hangs over {}",
                        platform.name
                    );
                }
            }
        }
    }
}

#[test]
fn a_boat_is_stowed_only_under_the_sky() {
    let mut titanic = 0;
    for ship in common::FLEET {
        let layout = common::ship(ship);
        for blocker in &layout.blockers {
            if !boat_fittings::is_boat(&layout, blocker) {
                continue;
            }
            for platform in &layout.platforms {
                assert!(
                    !(platform.height > blocker.bottom
                        && platform.area.intersects(blocker.area, false)),
                    "{ship}'s box at {:?} off {} is under {}, not on an open deck",
                    blocker.area,
                    blocker.bottom,
                    platform.name
                );
            }
            let scale = boat_fittings::scale(blocker.area, (blocker.top - blocker.bottom) as f32);
            assert!(
                scale.min_element() > 0.5,
                "{ship}'s box at {:?} off {} makes a boat of {scale}, squashed flat",
                blocker.area,
                blocker.bottom
            );
            if ship == "titanic" {
                titanic += 1;
            }
        }
    }
    assert_eq!(
        titanic, 16,
        "the Titanic's 14 boats and 2 cutters, not A deck's walls"
    );
}

#[test]
fn a_boat_hangs_plumb_no_further_in_than_its_limit() {
    let limit = 15.0 * PI / 180.0;
    let list = 10.0 * PI / 180.0;

    // Listing to starboard.
    let down = Vec3::new(0.0, -list.cos(), list.sin());
    assert!(
        (plumb(down, 1, limit) - list).abs() < 1e-9,
        "her starboard boats swing out"
    );
    assert!(
        (plumb(down, -1, limit) - list).abs() < 1e-9,
        "her port boats swing in"
    );
    let heeled = 25.0 * PI / 180.0;
    let over = Vec3::new(0.0, -heeled.cos(), heeled.sin());
    assert!(
        (plumb(over, 1, limit) - heeled).abs() < 1e-9,
        "out as far as she heels"
    );
    assert!(
        (plumb(over, -1, limit) - limit).abs() < 1e-9,
        "in no further than they lie against her"
    );
}

#[test]
fn a_lurch_sets_a_boat_swinging_and_it_settles() {
    let (mut swing, mut swinging) = (0.0, 0.0);
    let target = 0.2;
    let mut most: f64 = 0.0;
    for _ in 0..600 {
        swing_step(&mut swing, &mut swinging, target, 1.0 / 60.0, 1, 0.3);
        most = most.max(swing);
    }
    assert!(most > target, "swung past plumb");
    assert!((swing - target).abs() < 0.01, "and settled");
    let (mut swing, mut swinging) = (0.0, 0.0);
    for _ in 0..600 {
        swing_step(&mut swing, &mut swinging, -0.3, 1.0 / 60.0, 1, 0.1);
        assert!(
            swing >= -0.1 - 1e-12,
            "never in past where it lies against her"
        );
    }
}

/// The hinge the client swings comes to rest where `plumb` says.
#[test]
fn a_boat_on_its_hinge_settles_plumb_and_lies_against_her_past_her_limit() {
    let steamer = common::ship("steamer");
    for run in hung::runs(&steamer) {
        let hinge = hung::hinge(&run, run.boats[0]);
        for heel in [-25.0f64, -10.0, 0.0, 10.0, 25.0] {
            let list = heel * PI / 180.0;
            let down = Vec3::new(0.0, -list.cos(), list.sin());
            let felt = glam::Vec3::new(0.0, -list.cos() as f32, list.sin() as f32) * 9.8;
            let plumb = plumb(down, run.side, run.limit) as f32;
            assert!(
                (hinge.hangs(felt) - plumb).abs() < 1e-4,
                "side {} at {heel}°: {} against {plumb}",
                run.side,
                hinge.hangs(felt)
            );
            let mut swing = Swing::default();
            let mut most = 0f32;
            for _ in 0..(40.0 / STEP) as i32 {
                swing.step(&hinge, |_| felt);
                most = most.max((swing.angle - plumb).abs());
            }
            assert!(
                (swing.angle - plumb).abs() < 0.01,
                "settled: {}",
                swing.angle
            );
            assert!(most < 1.0, "bounded: {most}");
        }
    }
}

/// Hull, cover, blocks and falls swing on the hinge; the davits' bars stand on her.
#[test]
fn her_hung_boats_are_dressed_with_their_hinges() {
    let steamer = common::ship("steamer");
    let mut fittings = Fittings::new(&EveryPart, &steamer, None);
    hung::dress(&mut fittings);
    let boats: usize = hung::runs(&steamer).iter().map(|r| r.boats.len()).sum();
    let hinged = fittings
        .placements
        .iter()
        .filter(|p| p.hinge.is_some())
        .count();
    assert_eq!(fittings.placements.len(), boats * 8);
    assert_eq!(
        hinged,
        boats * 6,
        "the boat, its cover, two blocks and two falls"
    );
    let pins: std::collections::BTreeSet<[u32; 3]> = fittings
        .placements
        .iter()
        .filter_map(|p| p.hinge.map(|h| h.pin.to_array().map(f32::to_bits)))
        .collect();
    assert_eq!(pins.len(), boats, "a hinge to each boat");
}
