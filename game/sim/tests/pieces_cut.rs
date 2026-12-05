//! PiecesCutTests: Pieces.Cut, exact (Pieces.Drawn): a piece's parts that lie wholly within its
//! stretch are hers to the bit, so its fittings there are drawn with her meshes; the cut the
//! match stands on, as the Godot game works it, keeps its own numbers (FacesGoldenTests).

mod common;

use std::sync::Arc;

use common::sinking as data;
use sim::ship_blocker::BlockerShape;
use sim::sinking::PieceStructure;
use sim::{Pieces, Rect2, ShipLayout, Vec2};

#[test]
#[ignore = "needs Pieces::cut (P3)"]
fn an_exact_cut_keeps_every_part_within_its_stretch_as_hers_steamer() {
    an_exact_cut_keeps_every_part_within_its_stretch_as_hers("steamer");
}

#[test]
#[ignore = "needs Pieces::cut (P3)"]
fn an_exact_cut_keeps_every_part_within_its_stretch_as_hers_freighter() {
    an_exact_cut_keeps_every_part_within_its_stretch_as_hers("freighter");
}

fn an_exact_cut_keeps_every_part_within_its_stretch_as_hers(ship: &str) {
    let layout = Arc::new(data::layout(ship));
    let whole = Arc::clone(layout.structure.as_ref().expect("her structure"));
    let tear = data::sea().tear;
    let ends = PieceStructure::span_of(&whole);
    for span in [Vec2::new(ends.x, 1.25), Vec2::new(1.25, ends.y)] {
        let low = if span.x > ends.x {
            span.x + tear
        } else {
            f64::NEG_INFINITY
        };
        let high = if span.y < ends.y {
            span.y - tear
        } else {
            f64::INFINITY
        };
        let structure = PieceStructure::cut(&whole, span.x, span.y);
        let exact = Pieces::cut(
            &layout,
            Some(&structure),
            span,
            ends,
            tear,
            &mut Vec::new(),
            true,
        );
        let matched = Pieces::cut(
            &layout,
            Some(&structure),
            span,
            ends,
            tear,
            &mut Vec::new(),
            false,
        );

        let blockers: Vec<Rect2> = exact.blockers.iter().map(|blocker| blocker.area).collect();
        let rooms: Vec<Rect2> = exact.rooms.iter().map(|room| room.area).collect();
        let platforms: Vec<Rect2> = exact
            .platforms
            .iter()
            .map(|platform| platform.area)
            .collect();
        for area in within_blockers(&layout, low, high) {
            assert!(blockers.contains(&area), "{ship} blockers: {area:?}");
        }

        for area in within(layout.rooms.iter().map(|room| room.area), low, high) {
            assert!(rooms.contains(&area), "{ship} rooms: {area:?}");
        }

        for area in within(
            layout.platforms.iter().map(|platform| platform.area),
            low,
            high,
        ) {
            assert!(platforms.contains(&area), "{ship} platforms: {area:?}");
        }

        // The same parts as the match's cut, in the same order: only numbers differ.
        assert_eq!(exact.blockers.len(), matched.blockers.len(), "{ship}");
        assert_eq!(exact.rooms.len(), matched.rooms.len(), "{ship}");
        assert_eq!(exact.platforms.len(), matched.platforms.len(), "{ship}");
        assert_eq!(exact.railings.len(), matched.railings.len(), "{ship}");
    }
}

fn within_blockers(layout: &ShipLayout, low: f64, high: f64) -> Vec<Rect2> {
    within(
        layout
            .blockers
            .iter()
            .filter(|blocker| blocker.shape != BlockerShape::Cylinder)
            .map(|blocker| blocker.area),
        low,
        high,
    )
}

fn within(areas: impl Iterator<Item = Rect2>, low: f64, high: f64) -> Vec<Rect2> {
    areas
        .filter(|area| area.position.x >= low && area.end().x <= high)
        .collect()
}
