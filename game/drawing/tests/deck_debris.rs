//! Bits of wreckage on her decks (Unity's DeckDebrisTests; the Godot game's test_sinking_fx): a
//! collapse's planks land on open decks with footing, some before the eye, lie, shrink and are
//! gone; loose gear slides down a deck clear of what stands on it; never more than CAP, the one
//! out longest going again; and nothing left once cleared, as a replay is sought.

mod sinking_common;

use drawing::collapse_planner::DEBRIS_REACH;
use drawing::deck_debris::{self, DeckDebris};
use drawing::eye::EYE_HEIGHT;
use sim::basis::Basis;
use sim::ship_layout::ShipLayout;
use sim::sinking::cell_map::CellMap;
use sim::transform3d::Transform3D;
use sim::vec2::Vec2;
use sim::vec3::Vec3;
use std::sync::Arc;

const FRAME: f32 = 1.0 / 30.0;
const EPSILON: f64 = 0.001;
const EYE: f64 = EYE_HEIGHT as f64;

fn steamer() -> Arc<ShipLayout> {
    Arc::clone(&sinking_common::sim("steamer", "1701").0.ship)
}

/// Her drawn afloat, her main deck her freeboard over the sea.
fn afloat(layout: &ShipLayout) -> Transform3D {
    Transform3D::new(
        Basis::IDENTITY,
        Vec3::new(0.0, layout.freeboard as f32 as f64, 0.0),
    )
}

fn run(debris: &mut DeckDebris, seconds: f64) {
    for _ in 0..((seconds * 30.0) as f32).round() as i32 {
        debris.advance(FRAME);
    }
}

/// The highest deck at or under a height over a ship-plane point; NaN for none.
fn deck_under(layout: &ShipLayout, x: f64, z: f64, height: f64) -> f64 {
    let mut found = f64::NAN;
    for platform in &layout.platforms {
        if platform.height <= height + deck_debris::SLIVER
            && (found.is_nan() || platform.height > found)
            && platform.contains(x, z)
        {
            found = platform.height;
        }
    }

    found
}

fn outdoors(layout: &ShipLayout, point: Vec3) -> bool {
    CellMap::new(Arc::clone(layout.structure.as_ref().unwrap())).cell_at(point) < 0
}

/// The bridge giving way rains its planks on the open decks round it, and some on the poop
/// before an eye looking aft, away from it: all of them down on the planks under the open sky,
/// then gone.
#[test]
fn wreckage_rains_on_open_decks_and_before_the_eye() {
    let layout = steamer();
    let mut debris = DeckDebris::new(Arc::clone(&layout));
    let bridge = Vec3::new(-2.5, 4.7, 0.0);
    let eye = Vec3::new(-16.0, 1.2 + EYE, 0.0);
    let aft = Vec2::new(-1.0, 0.0);
    debris.rain(bridge, DEBRIS_REACH, Some(eye), aft);
    assert!(debris.count() > deck_debris::RAIN_ON_EYE, "a shower of it");
    let thrown = debris.count();
    run(&mut debris, 4.0);
    let lying = debris.lying();
    assert_eq!(lying.len(), thrown, "all of it down");
    let mut before_eye = 0;
    for piece in &lying {
        let deck = deck_under(&layout, piece.x, piece.z, piece.y);
        assert!(
            (piece.y - (deck + deck_debris::PIECE.y * 0.5)).abs() <= EPSILON,
            "on the planks"
        );
        assert!(
            outdoors(&layout, *piece + Vec3::new(0.0, 0.3, 0.0)),
            "under the open sky"
        );
        let off = Vec2::new(piece.x - eye.x, piece.z - eye.z);
        if off.dot(aft) > 0.0 && off.length() < deck_debris::BEFORE_EYE_MOST + 0.5 {
            before_eye += 1;
        }
    }

    assert!(before_eye > 0, "some before an eye looking away");
    run(&mut debris, deck_debris::REST + deck_debris::SHRINK + 0.1);
    assert_eq!(debris.count(), 0, "then gone");
}

/// Nothing lands where the deck under it reaches less than FOOTING round it, nor on a deck
/// that has given way.
#[test]
fn wreckage_lands_only_with_footing_and_never_on_a_fallen_deck() {
    let layout = steamer();
    let mut debris = DeckDebris::new(Arc::clone(&layout));
    debris.fallen(&["bridge".to_owned()]);
    debris.rain(Vec3::new(-2.5, 6.0, 0.0), 1.4, None, Vec2::new(1.0, 0.0));
    run(&mut debris, 3.0);
    for piece in debris.lying() {
        assert!(
            (piece.y - (4.7 + deck_debris::PIECE.y * 0.5)).abs() > EPSILON,
            "never on the bridge that went"
        );
        for corner in [
            Vec2::new(-1.0, -1.0),
            Vec2::new(1.0, -1.0),
            Vec2::new(1.0, 1.0),
            Vec2::new(-1.0, 1.0),
        ] {
            let at = Vec2::new(piece.x, piece.z) + (corner * deck_debris::FOOTING);
            let deck = deck_under(&layout, at.x, at.y, piece.y);
            assert!(
                (deck - (piece.y - deck_debris::PIECE.y * 0.5)).abs() <= EPSILON,
                "its deck all round it"
            );
        }
    }
}

/// Loose gear sent sliding toward the low side stays on its deck and never goes through a wall.
#[test]
fn loose_gear_slides_down_the_deck_clear_of_what_stands_on_it() {
    let layout = steamer();
    let mut debris = DeckDebris::new(Arc::clone(&layout));
    debris.place(afloat(&layout));
    let promenade = &layout.platforms[0];
    let eye = Vec3::new(-10.0, EYE, -4.0);
    let run_found = debris.slide(
        promenade.area,
        promenade.height,
        Vec2::new(0.0, -1.0),
        eye,
        Vec2::new(1.0, 0.0),
    );
    assert!(debris.count() > 0, "gear sliding toward the low side");
    assert!(
        (deck_debris::SLIDE_LEAST..=deck_debris::SLIDE_REACH).contains(&run_found.z),
        "the longest run it found: {}",
        run_found.z
    );
    run(&mut debris, deck_debris::SLIDE_SECONDS + 0.1);
    assert_eq!(debris.lying().len(), debris.count(), "fetched up and lying");
    for piece in debris.lying() {
        assert!(promenade.contains(piece.x, piece.z), "still on its deck");
        assert!(
            outdoors(&layout, piece + Vec3::new(0.0, 0.3, 0.0)),
            "never through a wall"
        );
    }
}

/// Run till every piece out lies still, at most so long; how long it took.
fn till_lying(debris: &mut DeckDebris, most: f64) -> f64 {
    let mut seconds = 0.0;
    while debris.lying().len() < debris.count() && seconds < most {
        debris.advance(FRAME);
        seconds += FRAME as f64;
    }

    seconds
}

/// A piece lies still for REST, then shrinks away over SHRINK and is gone.
#[test]
fn a_piece_rests_then_shrinks_away() {
    let layout = steamer();
    let mut debris = DeckDebris::new(Arc::clone(&layout));
    debris.place(afloat(&layout));
    let promenade = &layout.platforms[0];
    debris.slide(
        promenade.area,
        promenade.height,
        Vec2::new(0.0, -1.0),
        Vec3::new(-10.0, EYE, -4.0),
        Vec2::new(1.0, 0.0),
    );
    assert!(debris.count() > 0);
    let slid = till_lying(&mut debris, deck_debris::SLIDE_MOST_SECONDS);
    assert!(
        slid < deck_debris::SLIDE_SECONDS,
        "friction stops it on a level deck: {slid}"
    );
    run(&mut debris, deck_debris::REST * 0.5);
    for (_, scale) in debris.shown() {
        assert!((scale - 1.0).abs() < 1e-5, "lying whole a while");
    }

    run(
        &mut debris,
        deck_debris::REST * 0.5 + deck_debris::SHRINK * 0.5,
    );
    assert!(!debris.shown().is_empty());
    for (_, scale) in debris.shown() {
        assert!((0.05..=0.95).contains(&scale), "then shrinking: {scale}");
    }

    run(&mut debris, deck_debris::SHRINK + slid);
    assert_eq!(debris.count(), 0, "and gone");
    assert!(debris.shown().is_empty());
    assert!(debris.pieces().is_empty(), "nothing drawn");
}

/// Her drawn afloat, heeled so many degrees down to port (her -z side).
fn heeled(layout: &ShipLayout, degrees: f64) -> Transform3D {
    Transform3D::new(
        Basis::from_axis_angle(Vec3::new(1.0, 0.0, 0.0), -degrees.to_radians()),
        Vec3::new(0.0, layout.freeboard as f32 as f64, 0.0),
    )
}

/// How far each piece slid down a deck heeled so far, from a slide toward her low side.
fn slid_on(degrees: f64) -> Vec<f64> {
    let layout = steamer();
    let mut debris = DeckDebris::new(Arc::clone(&layout));
    debris.place(heeled(&layout, degrees));
    let promenade = &layout.platforms[0];
    debris.slide(
        promenade.area,
        promenade.height,
        Vec2::new(0.0, -1.0),
        Vec3::new(-10.0, EYE, -4.0),
        Vec2::new(1.0, 0.0),
    );
    let from: Vec<Vec3> = debris.shown().iter().map(|(at, _)| *at).collect();
    assert!(!from.is_empty());
    till_lying(&mut debris, deck_debris::SLIDE_MOST_SECONDS + 0.1);
    assert_eq!(debris.lying().len(), debris.count(), "fetched up and lying");
    for piece in debris.lying() {
        assert!(promenade.contains(piece.x, piece.z), "still on its deck");
        assert!(
            outdoors(&layout, piece + Vec3::new(0.0, 0.3, 0.0)),
            "never through a wall"
        );
    }

    let to: Vec<Vec3> = debris.shown().iter().map(|(at, _)| *at).collect();
    from.iter()
        .zip(&to)
        .map(|(from, to)| {
            assert!(to.z <= from.z + 1e-9, "only ever down the deck");
            from.z - to.z
        })
        .collect()
}

/// On a deck near level friction stops loose gear within a metre or so of its jolt; heeled past
/// what friction holds, it runs on down to what stands in its way.
#[test]
fn loose_gear_slides_as_far_as_her_heel_and_friction_let_it() {
    let level = slid_on(3.0);
    let most = deck_debris::KICK_MOST.powi(2) / (2.0 * 9.8 * (0.3 * 0.99 - 0.05));
    for slid in &level {
        assert!(*slid <= most + 0.01, "friction stops it: {slid}");
    }

    // Every run found is at least SLIDE_LEAST of clear deck: steep, each goes all of it.
    let steep = slid_on(35.0);
    for slid in &steep {
        assert!(
            *slid > deck_debris::SLIDE_LEAST - 0.05,
            "steep, it runs on to what stands in its way: {slid}"
        );
    }
    let mean = |runs: &[f64]| runs.iter().sum::<f64>() / runs.len() as f64;
    assert!(mean(&steep) > mean(&level), "further than on the level");
}

/// Splinters come down on a deck steeper than they can hold to slip off down it.
#[test]
fn splinters_come_down_on_a_steep_deck_slip_down_it() {
    let layout = steamer();
    let mut debris = DeckDebris::new(Arc::clone(&layout));
    let bridge = Vec3::new(-2.5, 4.7, 0.0);
    debris.place(heeled(&layout, 2.0));
    debris.rain(bridge, DEBRIS_REACH, None, Vec2::new(1.0, 0.0));
    run(&mut debris, 3.0);
    let held: Vec<Vec3> = debris.lying();
    assert!(!held.is_empty());

    let mut debris = DeckDebris::new(Arc::clone(&layout));
    debris.place(heeled(&layout, 2.0));
    debris.rain(bridge, DEBRIS_REACH, None, Vec2::new(1.0, 0.0));
    run(&mut debris, 1.2);
    debris.place(heeled(&layout, 40.0));
    run(&mut debris, 1.5);
    let slipped = debris.shown();
    assert_eq!(slipped.len(), held.len());
    let mut moved = 0;
    for ((at, _), was) in slipped.iter().zip(&held) {
        assert!(at.z <= was.z + 1e-9, "only ever down to port");
        moved += (was.z - at.z > 0.2) as usize;
    }
    assert!(moved > 0, "some slipped down the deck");
}

/// However many collapses rain on her, at most CAP pieces are out; once all are, the one out
/// longest goes again.
#[test]
fn never_more_than_cap_and_the_oldest_goes_again() {
    let layout = steamer();
    let mut debris = DeckDebris::new(Arc::clone(&layout));

    // Afloat, so her main deck is out of the sea to come down on too.
    debris.place(afloat(&layout));
    let bridge = Vec3::new(-2.5, 4.7, 0.0);
    debris.rain(bridge, DEBRIS_REACH, None, Vec2::new(1.0, 0.0));
    let first = debris.count();
    assert!(first > 0);
    run(&mut debris, 2.5);
    assert!(!debris.lying().is_empty(), "the first come down");
    for _ in 0..8 {
        debris.rain(bridge, DEBRIS_REACH, None, Vec2::new(1.0, 0.0));
        assert!(
            debris.count() <= deck_debris::CAP,
            "never more than its cap"
        );
    }

    assert_eq!(debris.count(), deck_debris::CAP, "every piece out");
    assert!(
        debris.lying().is_empty(),
        "the first, out longest, thrown again"
    );
}

/// A deck's own wreckage falls to the floor beneath it and is gone there.
#[test]
fn a_decks_wreckage_falls_to_the_floor_beneath_and_is_gone() {
    let layout = steamer();
    let mut debris = DeckDebris::new(Arc::clone(&layout));
    debris.fall(
        Vec3::new(-2.5, 4.7, 0.0),
        Vec3::new(1.5, 0.0, 1.5),
        4.7 - 2.5,
    );
    assert!(debris.falling() > 0, "planks falling");
    assert_eq!(debris.chunks().len(), debris.falling(), "each drawn");
    run(&mut debris, deck_debris::CHUNK_SECONDS + 0.1);
    assert_eq!(debris.falling(), 0, "gone where the deck lies wrecked");
}

/// Cleared — a replay sought —, nothing is left on her decks.
#[test]
fn cleared_nothing_is_left() {
    let layout = steamer();
    let mut debris = DeckDebris::new(Arc::clone(&layout));
    debris.rain(
        Vec3::new(-2.5, 4.7, 0.0),
        DEBRIS_REACH,
        None,
        Vec2::new(1.0, 0.0),
    );
    debris.fall(Vec3::new(-2.5, 4.7, 0.0), Vec3::new(1.5, 0.0, 1.5), 2.2);
    run(&mut debris, 0.5);
    debris.clear();
    assert_eq!(debris.count(), 0);
    assert_eq!(debris.falling(), 0);
    assert!(debris.pieces().is_empty(), "every piece hidden");
    assert!(debris.chunks().is_empty(), "every chunk hidden");
}
