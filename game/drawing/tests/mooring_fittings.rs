//! What she is anchored and moored by (MooringFittings), held to her data (Unity's
//! MooringTests): bitts either side at each end on bare deck, and the Titanic's cable led from
//! each cable holder to its hawse pipe. Unity's EachPartLiesInsideItsBox read the kit's models;
//! here each part's pivot is held to its footprint.

mod common;

use drawing::axes;
use drawing::end_deck;
use drawing::mooring_fittings::{self as mooring, Placed};
use drawing::ship_drawing;
use sim::ship_blocker::BlockerShape;
use sim::ship_layout::ShipLayout;
use sim::vec2::Vec2;

const TOLERANCE: f64 = 0.02;

fn placements(layout: &std::sync::Arc<ShipLayout>) -> Vec<Placed> {
    let indoors = ship_drawing::indoors(layout);
    let sorting = indoors
        .as_ref()
        .map(|i| i.as_ref() as &dyn Fn(glam::Vec3) -> bool);
    mooring::placements(layout, sorting)
}

fn count(placed: &[Placed], part: &str) -> usize {
    placed.iter().filter(|p| p.part == part).count()
}

#[test]
fn bitts_stand_either_side_at_each_end_on_bare_deck() {
    for ship in [
        "steamer",
        "trawler",
        "freighter",
        "tug",
        "ferry",
        "barque",
        "titanic",
    ] {
        let layout = common::ship(ship);
        let placed = placements(&layout);
        let bitts = count(&placed, mooring::BITTS);
        println!(
            "{ship}: {bitts} bitts, {} coils, {} deck pipes, {} fathoms of cable",
            count(&placed, mooring::COIL),
            count(&placed, mooring::PIPE),
            count(&placed, mooring::CHAIN)
        );
        assert!(bitts >= 2, "{ship}: no bitts");
        let pieces = |p: &Placed| p.part == mooring::BITTS || p.part == mooring::COIL;
        for (index, piece) in placed.iter().enumerate() {
            if !pieces(piece) {
                continue;
            }
            for other in placed[..index].iter().filter(|p| pieces(p)) {
                assert!(
                    !other.footprint.intersects(piece.footprint, false),
                    "{ship}: two pieces at {:?}",
                    piece.footprint.get_center()
                );
            }

            // On the deck it was placed on, nothing of hers standing there.
            let foot = piece.place.w_axis.truncate();
            assert!((foot.y as f64 - piece.height).abs() < 1e-4);
            for blocker in &layout.blockers {
                let over = blocker.top > piece.height + end_deck::SLIVER
                    && blocker.bottom < piece.height + piece.tall;
                if over && blocker.shape == BlockerShape::Box {
                    assert!(
                        !blocker
                            .area
                            .grow(-end_deck::SLIVER)
                            .intersects(piece.footprint, false),
                        "{ship}: {} in a blocker at {:?}",
                        piece.part,
                        piece.footprint.get_center()
                    );
                }
            }
        }
    }
}

#[test]
fn the_titanics_cable_is_led_from_each_cable_holder_to_its_hawse() {
    let layout = common::ship("titanic");
    let placed = placements(&layout);
    let holders: Vec<_> = layout
        .blockers
        .iter()
        .filter(|b| b.name == mooring::CABLE_HOLDER)
        .collect();
    assert_eq!(holders.len(), 2);
    assert_eq!(
        count(&placed, mooring::PIPE),
        2,
        "a hawse pipe to each holder, no spurling pipe"
    );
    for holder in holders {
        let line = holder.area.get_center().y;
        let face = holder.area.end().x;
        let pipe = placed
            .iter()
            .find(|p| p.part == mooring::PIPE && (p.footprint.get_center().y - line).abs() < 1e-6)
            .unwrap_or_else(|| panic!("no hawse pipe on the line of the holder at {line}"));
        let hawse = pipe.footprint.get_center().x;
        assert!(hawse > face, "the hawse pipe aft of its holder");

        // Its fathoms lie end to end from the pipe aft to the holder's face, along her.
        let mut length = 0.0;
        for fathom in placed
            .iter()
            .filter(|p| p.part == mooring::CHAIN && (p.footprint.get_center().y - line).abs() < 0.1)
        {
            let start = axes::to_sim(fathom.place.transform_point3(glam::Vec3::ZERO));
            let end = axes::to_sim(
                fathom
                    .place
                    .transform_point3(glam::Vec3::X * mooring::FATHOM as f32),
            );
            assert!(
                end.x < start.x,
                "a fathom laid forward, not aft from its hawse"
            );
            assert!((start.z - line).abs() < TOLERANCE);
            assert!(start.x >= face - TOLERANCE && start.x <= hawse + TOLERANCE);
            length += start.x - end.x;
        }
        assert!(
            (length - (hawse - face)).abs() < TOLERANCE,
            "the cable short of its run: {length} of {}",
            hawse - face
        );
    }
}

#[test]
fn each_part_stands_in_its_box() {
    for ship in ["steamer", "titanic"] {
        let layout = common::ship(ship);
        for placed in placements(&layout) {
            let at = axes::to_sim(placed.place.w_axis.truncate());
            let named = format!(
                "{ship}: {} at {:?}",
                placed.part,
                placed.footprint.get_center()
            );
            assert!(
                placed
                    .footprint
                    .grow(TOLERANCE)
                    .has_point(Vec2::new(at.x, at.z)),
                "{named}"
            );
            assert!((at.y - placed.height).abs() < TOLERANCE, "{named}");
        }
    }
}
