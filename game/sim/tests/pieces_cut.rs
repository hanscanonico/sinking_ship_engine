//! The C# `PiecesCutTests`: Pieces.Cut, exact (Pieces.Drawn): a piece's parts that lie wholly
//! within its stretch are hers to the bit, so its fittings there are drawn with her meshes; the
//! cut the match stands on, as the Godot game works it, keeps its own numbers (faces_golden).

use crate::common;

use std::sync::Arc;

use common::{deck, sinking};
use sim::ship_blocker::BlockerShape;
use sim::sinking::piece_structure::PieceStructure;
use sim::{Pieces, Rect2, Vec2};

/// Whether every area of some is among others.
fn superset(of: &[Rect2], some: &[Rect2]) -> bool {
    some.iter().all(|area| of.contains(area))
}

/// The areas wholly within a low and a high along her.
fn within(areas: impl Iterator<Item = Rect2>, low: f64, high: f64) -> Vec<Rect2> {
    areas
        .filter(|area| area.position.x >= low && area.end().x <= high)
        .collect()
}

#[test]
fn an_exact_cut_keeps_every_part_within_its_stretch_as_hers() {
    for ship in ["steamer", "freighter"] {
        let layout = Arc::new(deck::layout(ship));
        let tear = sinking::sea().tear;
        let structure = layout.structure.as_ref().expect("her structure");
        let ends = PieceStructure::span_of(structure);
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
            let piece = PieceStructure::cut(structure, span.x, span.y);
            let exact = Pieces::cut(
                &layout,
                Some(&piece),
                span,
                ends,
                tear,
                &mut Vec::new(),
                true,
            );
            let matched = Pieces::cut(
                &layout,
                Some(&piece),
                span,
                ends,
                tear,
                &mut Vec::new(),
                false,
            );

            let blockers: Vec<Rect2> = exact.blockers.iter().map(|b| b.area).collect();
            let hers = within(
                layout
                    .blockers
                    .iter()
                    .filter(|b| b.shape != BlockerShape::Cylinder)
                    .map(|b| b.area),
                low,
                high,
            );
            assert!(superset(&blockers, &hers), "{ship} blockers");
            let rooms: Vec<Rect2> = exact.rooms.iter().map(|r| r.area).collect();
            let hers = within(layout.rooms.iter().map(|r| r.area), low, high);
            assert!(superset(&rooms, &hers), "{ship} rooms");
            let platforms: Vec<Rect2> = exact.platforms.iter().map(|p| p.area).collect();
            let hers = within(layout.platforms.iter().map(|p| p.area), low, high);
            assert!(superset(&platforms, &hers), "{ship} platforms");

            // The same parts as the match's cut, in the same order: only numbers differ.
            assert_eq!(exact.blockers.len(), matched.blockers.len(), "{ship}");
            assert_eq!(exact.rooms.len(), matched.rooms.len(), "{ship}");
            assert_eq!(exact.platforms.len(), matched.platforms.len(), "{ship}");
            assert_eq!(exact.railings.len(), matched.railings.len(), "{ship}");
        }
    }
}
