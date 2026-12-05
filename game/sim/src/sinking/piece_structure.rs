//! A piece of a broken hull as the physics sees it (§5b.3, "Pieces"; SH33): her structure cut
//! to the stretch of her length the piece spans, in the same ship-local metres — so a piece's
//! space is her ship space, turned and set down by the piece's own pose (D6). A section across
//! the cut is shortened to its part; a cell across it is cut in two, each half its own cell
//! under the cell's name; a watertight wall standing on the cut is torn away with every opening
//! in it; an opening along her keeps its part and the share of its area that goes with it; a
//! mass item bearing across the cut keeps the share of its mass that bears on the piece, spread
//! evenly as the girder spreads it (HullGirder) — one wholly on the piece keeps its own place;
//! her fittings go with the piece they stand on — the same fittings, but for an emergency power
//! losing the cells it lit off it — and her weak spots with the piece they lie inside. Every
//! cell the cut opens has a TORN opening to the sea over its whole face there: the cut face is
//! a huge opening (§5b.1). Her radius of gyration for a pitch shrinks with her length, est.
//! Pure: (structure, from, to) in, the piece out, so the bake that breaks her and the schedule
//! that draws the pieces cut her alike. The Godot game keeps what it cuts — a cell's corners,
//! an opening's centre and size, a mass item's centre and stretch, a wall's span — in 32-bit
//! vectors; here they stay the doubles they were worked out as.
//!
//! Ported from the C# `Sinking/PieceStructure.cs`; bodies are `todo!()` until its work package
//! (docs/port-plan.md) fills them.

use crate::sinking::hit_damage::HitDamage;
use crate::sinking::ship_opening::ShipOpening;
use crate::sinking::ship_structure::ShipStructure;
use crate::vec2::Vec2;
use std::sync::Arc;

/// A piece of a broken hull as the physics sees it (§5b.3, "Pieces"; SH33): her structure cut to the stretch of her length the piece spans, in the same ship-local metres — so a piece's space is her ship space, turned and set down by the piece's own pose (D6). A section across the cut is shortened to its part; a cell across it is cut in two, each half its own cell under the cell's name; a watertight wall standing on the cut is torn away with every opening in it; an opening along her keeps its part and the share of its area that goes with it; a mass item bearing across the cut keeps the share of its mass that bears on the piece, spread evenly as the girder spreads it (HullGirder) — one wholly on the piece keeps its own place; her fittings go with the piece they stand on — the same fittings, but for an emergency power losing the cells it lit off it — and her weak spots with the piece they lie inside. Every cell the cut opens has a TORN opening to the sea over its whole face there: the cut face is a huge opening (§5b.1). Her radius of gyration for a pitch shrinks with her length, est. Pure: (structure, from, to) in, the piece out, so the bake that breaks her and the schedule that draws the pieces cut her alike. The Godot game keeps what it cuts — a cell's corners, an opening's centre and size, a mass item's centre and stretch, a wall's span — in 32-bit vectors; here they stay the doubles they were worked out as.
pub struct PieceStructure;

impl PieceStructure {
    /// A stretch shorter than this, in metres, is none.
    pub const SLIVER: f64 = 1e-6;

    /// A structure cut to the stretch from one x to another along her: every end that is not one of hers is torn.
    pub fn cut(structure: &Arc<ShipStructure>, from: f64, to: f64) -> Arc<ShipStructure> {
        todo!()
    }

    /// What a hit's damage did to the piece of her from one x to another: its gash's part there, and the rest of what the hit found as it was.
    pub fn damaged(
        damage: &Arc<HitDamage>,
        piece: &Arc<ShipStructure>,
        from: f64,
        to: f64,
    ) -> Arc<HitDamage> {
        todo!()
    }

    /// Where her hull starts and ends along her: the aft end of her first section and the fore end of her last.
    pub fn span_of(structure: &Arc<ShipStructure>) -> Vec2 {
        todo!()
    }

    /// Per cell of a piece, the index in her structure of the cell it is (part of).
    pub fn sources(structure: &Arc<ShipStructure>, piece: &Arc<ShipStructure>) -> Vec<i32> {
        todo!()
    }

    /// An opening as the piece from one x to another has it, or null where it has none of it: both its places must be on the piece; flat across her length, it must stand inside the stretch, never on a cut; along her, its part inside the stretch, with that share of its area.
    pub fn clipped(
        opening: &ShipOpening,
        piece: &Arc<ShipStructure>,
        from: f64,
        to: f64,
    ) -> Option<ShipOpening> {
        todo!()
    }
}
