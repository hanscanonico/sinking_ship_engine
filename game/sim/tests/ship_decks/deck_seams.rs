//! C#'s DeckSeamsTests, from the Godot tests/unit/core/test_deck_seams.gd: pieces that meet
//! hold a body back as one (#566). Where two decks, or a deck and a wall, meet flush, the end of
//! one is a seam in their one edge, not a corner; true ends, steps and an L's outside still hold.

use crate::common::deck;
use crate::told;
use sim::rect2::Rect2;
use sim::ship_blocker::{BlockerShape, ShipBlocker};
use sim::ship_platform::ShipPlatform;
use sim::surfaces::ObstacleBody;
use sim::surfaces::{Contact, Surfaces};
use sim::{ShipLayout, SimMath, Vec2, Vec3};
use std::sync::Arc;

/// A deck a body cannot step onto, its top over the feet; every piece here stands that high.
const HIGH: f64 = 1.0;

const FEET: Vec3 = Vec3::ZERO;

/// Some platforms as decks HIGH up, some walls as box blockers as high.
fn layout(platforms: &[Rect2], walls: &[Rect2]) -> ShipLayout {
    ShipLayout {
        platforms: platforms
            .iter()
            .map(|&area| ShipPlatform {
                name: "deck".into(),
                area,
                height: HIGH,
                ..ShipPlatform::default()
            })
            .collect(),
        blockers: walls
            .iter()
            .map(|&area| ShipBlocker {
                shape: BlockerShape::Box,
                area,
                bottom: 0.0,
                top: HIGH,
                ..ShipBlocker::default()
            })
            .collect(),
        ..ShipLayout::default()
    }
}

fn rect(x: f64, y: f64, width: f64, height: f64) -> Rect2 {
    Rect2::from_xywh(x, y, width, height)
}

/// What holds back a body at (x, z) on a layout's Surfaces.
fn held(layout: &ShipLayout, x: f64, z: f64) -> Vec<Contact> {
    let rules = deck::rules();
    let at = (FEET + Vec3::new(x, 0.0, z).held()).held();
    let reference = deck::surfaces(&Arc::new(layout.clone()));
    reference.obstacle_contacts(
        &ObstacleBody {
            ship_point: at,
            radius: rules.body_radius,
            body_height: rules.body_height,
            step: rules.step_height,
            except_prop: Surfaces::NONE,
            crawl_height: f64::INFINITY,
            crawl_reach: -1.0,
            there: false,
        },
        None,
    )
}

#[track_caller]
fn assert_square(contacts: &[Contact], normal: Vec2, depth: f64) {
    assert_eq!(contacts.len(), 1, "held once: {}", told::contacts(contacts));
    assert!(
        contacts[0].normal.is_equal_approx(normal),
        "square off: {}",
        told::contacts(contacts)
    );
    assert!(
        (contacts[0].depth - depth).abs() <= 1e-5,
        "as deep as the edge: {}",
        told::contacts(contacts)
    );
}

#[test]
fn two_decks_flush_end_to_end_hold_a_body_square_off_their_one_edge() {
    let layout = layout(
        &[rect(-2.0, -2.0, 2.0, 2.0), rect(0.0, -2.0, 2.0, 2.0)],
        &[],
    );

    // Beside the seam on either side, its circle over the other deck's end: the edge alone.
    assert_square(&held(&layout, -0.2, 0.3), Vec2::new(0.0, 1.0), 0.1);
    assert_square(&held(&layout, 0.2, 0.3), Vec2::new(0.0, 1.0), 0.1);
    assert_square(&held(&layout, 0.0, 0.3), Vec2::new(0.0, 1.0), 0.1);

    // And from the side the decks meet along, across the seam's other face.
    let beside = self::layout(
        &[rect(-2.0, -2.0, 2.0, 2.0), rect(-2.0, 0.0, 2.0, 2.0)],
        &[],
    );
    assert_square(&held(&beside, 0.3, -0.2), Vec2::new(1.0, 0.0), 0.1);
}

#[test]
fn the_ends_of_their_one_edge_still_hold_as_corners() {
    let layout = layout(
        &[rect(-2.0, -2.0, 2.0, 2.0), rect(0.0, -2.0, 2.0, 2.0)],
        &[],
    );
    let contacts = held(&layout, 2.2, 0.2);
    assert_eq!(contacts.len(), 1);
    assert!(contacts[0]
        .normal
        .is_equal_approx(Vec2::new(1.0, 1.0).normalized().held()));
    assert!((contacts[0].depth - (0.4 - SimMath::sqrt(0.08))).abs() <= 1e-5);
}

#[test]
fn a_face_stepped_back_leaves_the_corner_standing() {
    // The second deck's face 2.5 cm back of the first's, as F deck's wall stands under E deck's
    // edge by ramp 52: a real step, its corner a corner.
    let layout = layout(
        &[rect(-2.0, -2.0, 2.0, 1.975), rect(0.0, -2.0, 2.0, 2.0)],
        &[],
    );
    let contacts = held(&layout, -0.2, 0.3);
    assert_eq!(
        contacts.len(),
        2,
        "the stepped face and the corner: {}",
        told::contacts(&contacts)
    );

    // Stepped back within a millimetre, it is one face.
    let flush = self::layout(
        &[rect(-2.0, -2.0, 2.0, 1.9995), rect(0.0, -2.0, 2.0, 2.0)],
        &[],
    );
    assert_eq!(held(&flush, -0.2, 0.3).len(), 1, "within SEAM, one edge");
}

#[test]
fn a_wall_flush_with_a_deck_holds_as_one_edge_with_it() {
    let layout = layout(&[rect(-2.0, -2.0, 2.0, 2.0)], &[rect(0.0, -0.1, 2.0, 0.1)]);
    assert_square(&held(&layout, -0.2, 0.3), Vec2::new(0.0, 1.0), 0.1);
    assert_square(&held(&layout, 0.2, 0.3), Vec2::new(0.0, 1.0), 0.1);
}

#[test]
fn a_corner_under_a_deck_holds_nothing_back() {
    // A wall's end under a deck's edge, 2.5 cm in from it.
    let layout = layout(
        &[rect(-2.0, -2.0, 2.0, 2.0)],
        &[rect(-1.0, -1.0, 0.1, 0.975)],
    );
    assert_square(&held(&layout, -0.7, 0.3), Vec2::new(0.0, 1.0), 0.1);
}

#[test]
fn two_walls_meeting_in_an_l_hold_round_its_outside_corner() {
    let layout = layout(&[], &[rect(0.0, 0.0, 3.0, 0.1), rect(0.0, 0.0, 0.1, 3.0)]);
    let contacts = held(&layout, -0.2, -0.2);
    assert_eq!(
        contacts.len(),
        1,
        "one corner: {}",
        told::contacts(&contacts)
    );
    assert!(contacts[0]
        .normal
        .is_equal_approx(Vec2::new(-1.0, -1.0).normalized().held()));

    // Inside the L, both walls' faces.
    assert_eq!(held(&layout, 0.4, 0.4).len(), 2, "inside, both faces");
}
