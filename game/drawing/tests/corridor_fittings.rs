//! Her passages and corridors (CorridorFittings), held to her data (Unity's
//! CorridorFittingsTests): a handrail along their long walls at a hand's height, flat on the
//! wall; nothing under a head's height set down off a wall; a sign over each doorway out of one,
//! on its head, naming the room beyond. Unity measured the parts' drawn corners from the kit's
//! models and lettered with the baked font; here a part's place is held to its wall, and the
//! signs are lettered with a font of even glyphs.

mod common;

use drawing::corridor_fittings::{self as corridors, Placed};
use drawing::machinery_fittings::BUCKETS;
use drawing::room_kind::RoomKind;
use drawing::room_walls::{RoomWalls, HEADROOM};
use drawing::ship_drawing::DECK_THICKNESS;
use drawing::sign_font::{Rect, SignFont};
use std::collections::BTreeSet;
use std::sync::Arc;

const TOLERANCE: f64 = 0.02;
const WALL_FITTING: f64 = 0.21;

/// A font of every letter a name may need, each half an em wide.
fn font() -> SignFont {
    let baked: String = (' '..='~').chain("éèàçñÉáíóúêôâ".chars()).collect();
    let count = baked.chars().count();
    let mut font = SignFont::default();
    font.fill(
        &baked,
        vec![Rect::new(0.0, 0.0, 0.01, 0.01); count],
        vec![Rect::new(0.02, 0.0, 0.46, 0.7); count],
        vec![0.5; count],
        0.7,
    );
    font
}

fn placements(layout: &Arc<sim::ship_layout::ShipLayout>) -> (RoomWalls, Vec<Placed>) {
    let mut walls = RoomWalls::new(Arc::clone(layout));
    let placed = corridors::placements(&mut walls, None, None);
    (walls, placed)
}

#[test]
fn nothing_under_a_heads_height_stands_out_of_a_wall() {
    for ship in ["steamer", "small_titanic", "titanic"] {
        let layout = common::ship(ship);
        let mut rails = 0;
        for placed in placements(&layout).1 {
            let room = &layout.rooms[placed.room];
            let at = placed.place.w_axis.truncate();
            if placed.overhead {
                continue;
            }
            rails += (placed.part == corridors::RAIL) as usize;
            let area = room.area;
            let (x, z) = (at.x as f64, at.z as f64);
            let off = (x - area.position.x)
                .min(area.end().x - x)
                .min(z - area.position.y)
                .min(area.end().y - z);
            assert!(
                off <= WALL_FITTING,
                "{ship}: {} stands {off} out in {}",
                placed.part,
                room.name
            );
        }
        assert!(rails > 0, "{ship} has no handrails");
    }
}

/// The fire buckets over a passage's door hang their shelf at a head's height, as a public
/// room's do (PublicFittings.BucketsFoot), and stand under the deckhead (#282).
#[test]
fn a_passages_fire_buckets_hang_under_its_deckhead() {
    for ship in ["small_titanic", "titanic"] {
        let layout = common::ship(ship);
        let (mut walls, placed) = placements(&layout);
        let mut buckets = 0;
        for placed in placed {
            if placed.part != BUCKETS {
                continue;
            }
            buckets += 1;
            let room = &layout.rooms[placed.room];
            let at = placed.place.w_axis.truncate();
            let ceiling = walls.ceiling(room, at.x as f64, at.z as f64) - DECK_THICKNESS as f64;
            // The rack stands BUCKETS_FOOT over its pivot, BUCKETS_HIGH tall.
            let top = at.y as f64 + corridors::BUCKETS_FOOT + corridors::BUCKETS_HIGH;
            assert!(
                top <= ceiling + TOLERANCE,
                "{ship}: the buckets in {} reach {top} over its deckhead at {ceiling}",
                room.name
            );
            assert!(
                (at.y as f64) < room.floor_height + HEADROOM + TOLERANCE,
                "{ship}: the buckets in {} hang over a head's height",
                room.name
            );
        }
        assert!(buckets > 0, "{ship} has no fire buckets in a passage");
    }
}

#[test]
fn a_rail_runs_a_hands_height_over_the_floor_and_up_its_stair() {
    let layout = common::ship("titanic");
    let mut walls = RoomWalls::new(Arc::clone(&layout));
    let kinds = walls.kinds().to_vec();
    let mut climbing = 0;
    for (index, kind) in kinds.iter().enumerate() {
        if *kind != RoomKind::Passage {
            continue;
        }
        for wall in walls.of(index) {
            if wall.length() < 0.5 {
                continue;
            }
            let stops = corridors::stops(&walls, &wall);
            assert!((stops[0] - (wall.from + corridors::RAIL_ENDS)).abs() < 1e-9);
            for along in stops {
                let height = corridors::height(&walls, &wall, along).y - wall.floor;
                assert!(height >= corridors::RAIL_HEIGHT - 1e-9);
                climbing += (height > corridors::RAIL_HEIGHT + 0.3) as usize;
            }
        }
    }
    assert!(climbing > 0, "no rail climbs a stair");
}

#[test]
fn a_sign_names_the_room_beyond_its_doorway_on_its_head() {
    let font = font();
    let layout = common::ship("titanic");
    let mut walls = RoomWalls::new(Arc::clone(&layout));
    let signs = corridors::signs(&mut walls, &font, &|words| words.to_owned());
    assert!(signs.len() > 500, "{} signs", signs.len());
    let names: BTreeSet<&str> = layout.rooms.iter().map(|room| room.name.as_str()).collect();
    for sign in &signs {
        let room = &layout.rooms[sign.room];
        assert!(sign.centre.y - room.floor_height > HEADROOM);
        assert!(sign.em >= corridors::LEAST_EM - 1e-9);

        // Over its doorway's frame and no wider than it, so the frame cuts none of its letters
        // (#233).
        assert!(
            sign.wide <= sign.opening + 2.0 * corridors::FRAME_SIDE + 1e-9,
            "{}",
            sign.words
        );
        assert!(
            sign.centre.y - corridors::PLATE_HIGH * 0.5 >= sign.head + corridors::FRAME_HEAD - 1e-9,
            "{}",
            sign.words
        );
        let named = names.contains(sign.words.as_str())
            || names.iter().any(|name| {
                name.starts_with(&format!("{}, ", sign.words))
                    || name.starts_with(&format!("{} ", sign.words))
            });
        assert!(named, "a sign names no room: {}", sign.words);
    }
}

#[test]
fn a_long_name_is_cut_at_its_comma_and_never_dangles() {
    let font = font();
    // Half an em a letter at the least em: 0.03 m a letter.
    assert_eq!(
        corridors::fitted(&font, "first-class stateroom, c deck", 1.0),
        "first-class stateroom, c deck"
    );
    assert_eq!(
        corridors::fitted(&font, "first-class stateroom, c deck", 0.7),
        "first-class stateroom"
    );
    assert_eq!(
        corridors::fitted(&font, "office of the purser", 0.4),
        "office"
    );
    assert_eq!(corridors::fitted(&font, "stateroom", 0.1), "");
}
