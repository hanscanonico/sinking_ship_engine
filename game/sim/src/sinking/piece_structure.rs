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
//! Ported from the C# `Sinking/PieceStructure.cs`.

use crate::sim_math::SimMath;
use crate::sinking::flood_cell::FloodCell;
use crate::sinking::girder_strength::GirderStrength;
use crate::sinking::hit_damage::HitDamage;
use crate::sinking::hull_section::HullSection;
use crate::sinking::mass_item::MassItem;
use crate::sinking::ship_fitting::{FittingKind, ShipFitting};
use crate::sinking::ship_opening::ShipOpening;
use crate::sinking::ship_opening::{OpeningKind, OpeningStart};
use crate::sinking::ship_structure::ShipStructure;
use crate::sinking::ship_wall::{ShipWall, WallAxis};
use crate::sinking::weak_spot::WeakSpot;
use crate::vec2::Vec2;
use crate::vec3::Vec3;
use std::sync::Arc;

/// A piece of a broken hull as the physics sees it (§5b.3, "Pieces"; SH33): her structure cut to the stretch of her length the piece spans, in the same ship-local metres — so a piece's space is her ship space, turned and set down by the piece's own pose (D6). A section across the cut is shortened to its part; a cell across it is cut in two, each half its own cell under the cell's name; a watertight wall standing on the cut is torn away with every opening in it; an opening along her keeps its part and the share of its area that goes with it; a mass item bearing across the cut keeps the share of its mass that bears on the piece, spread evenly as the girder spreads it (HullGirder) — one wholly on the piece keeps its own place; her fittings go with the piece they stand on — the same fittings, but for an emergency power losing the cells it lit off it — and her weak spots with the piece they lie inside. Every cell the cut opens has a TORN opening to the sea over its whole face there: the cut face is a huge opening (§5b.1). Her radius of gyration for a pitch shrinks with her length, est. Pure: (structure, from, to) in, the piece out, so the bake that breaks her and the schedule that draws the pieces cut her alike. The Godot game keeps what it cuts — a cell's corners, an opening's centre and size, a mass item's centre and stretch, a wall's span — in 32-bit vectors; here they stay the doubles they were worked out as.
pub struct PieceStructure;

impl PieceStructure {
    /// A stretch shorter than this, in metres, is none.
    pub const SLIVER: f64 = 1e-6;

    /// A structure cut to the stretch from one x to another along her: every end that is not one of hers is torn.
    pub fn cut(structure: &Arc<ShipStructure>, from: f64, to: f64) -> Arc<ShipStructure> {
        let ends = Self::span_of(structure);
        let mut piece = ShipStructure::default();
        piece.waterline_y = structure.waterline_y;
        piece.keel_y = structure.keel_y;
        for section in &structure.sections {
            let low = SimMath::max(section.x - (section.length * 0.5), from);
            let high = SimMath::min(section.x + (section.length * 0.5), to);
            if high - low <= Self::SLIVER {
                continue;
            }

            piece.sections.push(HullSection {
                x: (low + high) * 0.5,
                length: high - low,
                outline: section.outline.clone(),
            });
        }

        for cell in &structure.cells {
            if let Some(made) = cut_cell(cell, from, to) {
                piece.cells.push(made);
            }
        }

        for wall in &structure.walls {
            if let Some(made) = cut_wall(wall, &piece, from, to) {
                piece.walls.push(made);
            }
        }

        for opening in &structure.openings {
            if let Some(made) = clip(opening, &piece, from, to) {
                piece.openings.push(made);
            }
        }

        for at in [from, to] {
            if at > ends.x + Self::SLIVER && at < ends.y - Self::SLIVER {
                let torn = torn(&piece, at);
                piece.openings.extend(torn);
            }
        }

        for item in &structure.mass {
            if let Some(made) = cut_mass(item, from, to) {
                piece.mass.push(made);
            }
        }

        piece.roll_radius = structure.roll_radius;
        piece.pitch_radius = structure.pitch_radius * (to - from) / (ends.y - ends.x);
        piece.added_mass = structure.added_mass;
        piece.heave_damping = structure.heave_damping;
        piece.roll_damping = structure.roll_damping;
        piece.pitch_damping = structure.pitch_damping;
        for fitting in &structure.fittings {
            let along = place_of(fitting, structure);
            if along < from || along >= to {
                continue;
            }

            let cells = present(&fitting.emergency_cells, &piece);
            if cells.len() == fitting.emergency_cells.len() {
                piece.fittings.push(fitting.clone());
                continue;
            }

            let mut made = fitting.clone();
            made.emergency_cells = cells;
            piece.fittings.push(made);
        }

        if let Some(strength) = &structure.strength {
            let spots: Vec<WeakSpot> = strength
                .weak
                .iter()
                .filter(|spot| spot.x > from + Self::SLIVER && spot.x < to - Self::SLIVER)
                .cloned()
                .collect();
            let mut made = GirderStrength::clone(strength);
            made.weak = spots;
            piece.strength = Some(Arc::new(made));
        }

        piece.hit_zone_x = structure.hit_zone_x;
        piece.hit_zone_y = structure.hit_zone_y;
        piece.sure_hit = structure.sure_hit.clone();
        Arc::new(piece)
    }

    /// What a hit's damage did to the piece of her from one x to another: its gash's part there, and the rest of what the hit found as it was.
    pub fn damaged(
        damage: &Arc<HitDamage>,
        piece: &Arc<ShipStructure>,
        from: f64,
        to: f64,
    ) -> Arc<HitDamage> {
        let openings = damage
            .openings
            .iter()
            .filter_map(|opening| clip(opening, piece, from, to))
            .collect();
        Arc::new(HitDamage {
            from_x: damage.from_x,
            to_x: damage.to_x,
            openings,
            trace: damage.trace.clone(),
            weakened: damage.weakened.clone(),
            weakened_to: damage.weakened_to,
            jammed: damage.jammed.clone(),
            left_open: damage.left_open.clone(),
            wave_height: damage.wave_height,
            sea_depth: damage.sea_depth,
        })
    }

    /// Where her hull starts and ends along her: the aft end of her first section and the fore end of her last.
    pub fn span_of(structure: &Arc<ShipStructure>) -> Vec2 {
        let first = &structure.sections[0];
        let last = &structure.sections[structure.sections.len() - 1];
        Vec2::new(first.x - (first.length * 0.5), last.x + (last.length * 0.5))
    }

    /// Per cell of a piece, the index in her structure of the cell it is (part of).
    pub fn sources(structure: &Arc<ShipStructure>, piece: &Arc<ShipStructure>) -> Vec<i32> {
        piece
            .cells
            .iter()
            .map(|cell| structure.cell_named(&cell.name))
            .collect()
    }

    /// An opening as the piece from one x to another has it, or null where it has none of it: both its places must be on the piece; flat across her length, it must stand inside the stretch, never on a cut; along her, its part inside the stretch, with that share of its area.
    pub fn clipped(
        opening: &ShipOpening,
        piece: &Arc<ShipStructure>,
        from: f64,
        to: f64,
    ) -> Option<ShipOpening> {
        clip(opening, piece, from, to)
    }
}

/// Clipped, of a piece still being cut.
fn clip(opening: &ShipOpening, piece: &ShipStructure, from: f64, to: f64) -> Option<ShipOpening> {
    for place in &opening.joins {
        if place != ShipOpening::SEA && place != ShipOpening::SKY && piece.cell_named(place) == -1 {
            return None;
        }
    }

    let low = opening.centre.x - (opening.size.x * 0.5);
    let high = opening.centre.x + (opening.size.x * 0.5);
    if opening.size.x == 0.0 {
        return (low > from + PieceStructure::SLIVER && low < to - PieceStructure::SLIVER)
            .then(|| opening.clone());
    }

    let kept_low = SimMath::max(low, from);
    let kept_high = SimMath::min(high, to);
    if kept_high - kept_low <= PieceStructure::SLIVER {
        return None;
    }

    if kept_low == low && kept_high == high {
        return Some(opening.clone());
    }

    let mut made = opening.clone();
    made.centre = made.centre.with_x((kept_low + kept_high) * 0.5);
    made.size = made.size.with_x(kept_high - kept_low);
    made.area = opening.area * (kept_high - kept_low) / (high - low);
    Some(made)
}

/// A cell cut to the stretch, its shipping edges with it; none where it lies outside.
fn cut_cell(cell: &FloodCell, from: f64, to: f64) -> Option<FloodCell> {
    let low = SimMath::max(cell.low.x, from);
    let high = SimMath::min(cell.high.x, to);
    if high - low <= PieceStructure::SLIVER {
        return None;
    }

    if low == cell.low.x && high == cell.high.x {
        return Some(cell.clone());
    }

    let mut made = cell.clone();
    made.low = made.low.with_x(low);
    made.high = made.high.with_x(high);
    let mut edges = Vec::new();
    for at in (0..cell.shipping_edges.len()).step_by(2) {
        let a = cell.shipping_edges[at];
        let b = cell.shipping_edges[at + 1];
        edges.extend(segment(a, b, low, high));
    }

    made.shipping_edges = edges;
    Some(made)
}

/// The part of a segment within a stretch of x: both ends, or none.
fn segment(a: Vec3, b: Vec3, from: f64, to: f64) -> Vec<Vec3> {
    if a.x == b.x {
        return if a.x >= from && a.x <= to {
            vec![a, b]
        } else {
            Vec::new()
        };
    }

    let start = SimMath::clamp(SimMath::min(a.x, b.x), from, to);
    let end = SimMath::clamp(SimMath::max(a.x, b.x), from, to);
    if end - start <= PieceStructure::SLIVER {
        return Vec::new();
    }

    let first = a.lerp(b, (start - a.x) / (b.x - a.x));
    let last = a.lerp(b, (end - a.x) / (b.x - a.x));
    vec![first, last]
}

/// A wall as the piece keeps it: across her, only one standing inside the stretch; along her,
/// cut to it; none that parts fewer than two of the piece's cells.
fn cut_wall(wall: &ShipWall, piece: &ShipStructure, from: f64, to: f64) -> Option<ShipWall> {
    let mut made = wall.clone();
    made.cells = present(&wall.cells, piece);
    if made.cells.len() < 2 {
        return None;
    }

    if wall.axis == WallAxis::Across {
        return (wall.at > from + PieceStructure::SLIVER && wall.at < to - PieceStructure::SLIVER)
            .then_some(made);
    }

    made.span = Vec2::new(
        SimMath::max(wall.span.x, from),
        SimMath::min(wall.span.y, to),
    );
    (made.span.y - made.span.x > PieceStructure::SLIVER).then_some(made)
}

/// The names of a list the piece has a cell of, in order.
fn present(names: &[String], piece: &ShipStructure) -> Vec<String> {
    names
        .iter()
        .filter(|named| piece.cell_named(named) != -1)
        .cloned()
        .collect()
}

/// A TORN opening to the sea over the face of each of a piece's cells a cut at an x opens.
fn torn(piece: &ShipStructure, at: f64) -> Vec<ShipOpening> {
    let mut made = Vec::new();
    for cell in &piece.cells {
        if !SimMath::is_equal_approx(cell.low.x, at) && !SimMath::is_equal_approx(cell.high.x, at) {
            continue;
        }

        made.push(ShipOpening {
            name: format!("torn_{}", cell.name),
            kind: OpeningKind::Torn,
            joins: vec![cell.name.clone(), ShipOpening::SEA.to_string()],
            centre: Vec3::new(
                at,
                (cell.low.y + cell.high.y) * 0.5,
                (cell.low.z + cell.high.z) * 0.5,
            ),
            size: Vec3::new(0.0, cell.high.y - cell.low.y, cell.high.z - cell.low.z),
            starts: OpeningStart::Open,
            ..Default::default()
        });
    }

    made
}

/// A mass item's share bearing on the stretch, spread evenly along it; none outside it.
fn cut_mass(item: &MassItem, from: f64, to: f64) -> Option<MassItem> {
    let low = item.along.x;
    let high = item.along.y;
    if low >= from && high <= to {
        return Some(item.clone());
    }

    let kept_low = SimMath::max(low, from);
    let kept_high = SimMath::min(high, to);
    if kept_high - kept_low <= PieceStructure::SLIVER {
        return None;
    }

    let mut made = item.clone();
    made.mass = item.mass * (kept_high - kept_low) / (high - low);
    made.along = Vec2::new(kept_low, kept_high);
    made.centre = made.centre.with_x((kept_low + kept_high) * 0.5);
    Some(made)
}

/// Where along her a fitting stands: a lifeboat's x, a funnel's or a generator's foot, else
/// the middle of the cell it is in.
fn place_of(fitting: &ShipFitting, structure: &ShipStructure) -> f64 {
    match fitting.kind {
        FittingKind::Lifeboat => return fitting.x,
        FittingKind::Funnel | FittingKind::Generator => return fitting.base.x,
        _ => {}
    }

    let cell = &structure.cells[structure.cell_named(&fitting.cell) as usize];
    (cell.low.x + cell.high.x) * 0.5
}
