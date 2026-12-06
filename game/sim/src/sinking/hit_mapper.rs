//! Maps an iceberg hit onto a ship (§5b.1): the gash, a straight line along her shell within
//! her hit zone, becomes one thin opening for each cell it crosses within its bite for
//! least_run or more — to the sea from the cell at her shell, and from a cell behind that one
//! into it: a gash biting less deep than a side void is wide opens only the void, a deeper one
//! holes the void's inner wall too — each bigger or smaller than its share of the gash by a
//! factor from the bands, as real damage is uneven; the watertight walls next to its ends are
//! weakened; then, from the same stream and in a fixed order, the watertight doors that will
//! jam open and the openings that were left open. An explicit hit draws nothing: every share is
//! even and it names its own doors and openings. Pure in (hit, ship, bands, stream), and only
//! +, −, ×, ÷ run on 64-bit floats here (D4, R21). The Godot game keeps a gash's centre and
//! size, and its trace, in 32-bit vectors; here they stay the doubles they were worked out as.
//!
//! Ported from the C# `Sinking/HitMapper.cs`.

use crate::sim_math::SimMath;
use crate::sim_rng::SimRng;
use crate::sinking::hit_bands::HitBands;
use crate::sinking::hit_damage::HitDamage;
use crate::sinking::iceberg_hit::IcebergHit;
use crate::sinking::ship_opening::{OpeningKind, OpeningStart, ShipOpening};
use crate::sinking::ship_structure::ShipStructure;
use crate::sinking::ship_wall::{ShipWall, WallAxis};
use crate::vec3::Vec3;
use std::sync::Arc;

/// Maps an iceberg hit onto a ship (§5b.1): the gash, a straight line along her shell within her hit zone, becomes one thin opening for each cell it crosses within its bite for least_run or more — to the sea from the cell at her shell, and from a cell behind that one into it: a gash biting less deep than a side void is wide opens only the void, a deeper one holes the void's inner wall too — each bigger or smaller than its share of the gash by a factor from the bands, as real damage is uneven; the watertight walls next to its ends are weakened; then, from the same stream and in a fixed order, the watertight doors that will jam open and the openings that were left open. An explicit hit draws nothing: every share is even and it names its own doors and openings. Pure in (hit, ship, bands, stream), and only +, −, ×, ÷ run on 64-bit floats here (D4, R21). The Godot game keeps a gash's centre and size, and its trace, in 32-bit vectors; here they stay the doubles they were worked out as.
pub struct HitMapper;

impl HitMapper {
    /// A stretch of the gash shorter than this is nothing, in metres.
    pub const SLIVER: f64 = 1e-6;

    /// What a hit does to a structure, drawing from the sinking stream each crossed cell's unevenness in her cells' order, then the doors that jam, then the openings left open, each in her openings' order.
    ///
    /// The stream is `&mut`: its draws move the caller's stream on, as the C#'s shared one's do.
    pub fn map(
        hit: &Arc<IcebergHit>,
        structure: &Arc<ShipStructure>,
        bands: &Arc<HitBands>,
        sink_stream: &mut SimRng,
    ) -> Arc<HitDamage> {
        let mut damage = fresh(hit, structure, bands);
        if damage.to_x - damage.from_x > Self::SLIVER {
            let ends = gash(hit, structure, bands, Some(&mut *sink_stream), &mut damage);
            weaken(structure, bands.weakens_within, &ends, &mut damage);
        }

        fittings(structure, sink_stream, &mut damage);
        Arc::new(damage)
    }

    /// What an explicit hit does to a structure, weakening walls as the bands say: no draw — every cell's share of the gash even — and its own jammed doors and openings left open.
    pub fn map_explicit(
        hit: &Arc<IcebergHit>,
        structure: &Arc<ShipStructure>,
        bands: &Arc<HitBands>,
    ) -> Arc<HitDamage> {
        let mut damage = fresh(hit, structure, bands);
        if damage.to_x - damage.from_x > Self::SLIVER {
            let ends = gash(hit, structure, bands, None, &mut damage);
            weaken(structure, bands.weakens_within, &ends, &mut damage);
        }

        damage.jammed = hit.jammed.clone();
        damage.left_open = hit.left_open.clone();
        Arc::new(damage)
    }

    /// Weakens every watertight wall across her within some metres of either of a gash's ends (x, y, z aft then fore). Private in the C# and the Godot game, whose tests call it all the same (C# by reflection): here open to them.
    #[doc(hidden)]
    pub fn weaken(structure: &ShipStructure, within: f64, ends: &[f64], damage: &mut HitDamage) {
        weaken(structure, within, ends, damage);
    }
}

/// A hit's damage before its gash: its span within her hit zone, the rest as C#'s
/// `new HitDamage()` starts one.
fn fresh(hit: &IcebergHit, structure: &ShipStructure, bands: &HitBands) -> HitDamage {
    HitDamage {
        from_x: SimMath::max(hit.start_x, structure.hit_zone_x.x),
        to_x: SimMath::min(hit.end_x(), structure.hit_zone_x.y),
        openings: Vec::new(),
        trace: Vec::new(),
        weakened: Vec::new(),
        weakened_to: bands.weakened_to,
        jammed: Vec::new(),
        left_open: Vec::new(),
        wave_height: 0.0,
        sea_depth: f64::INFINITY,
    }
}

/// Walks the gash aft to fore in stretches that each lie in one section and cross no cell's face, opening every cell a stretch's middle lies in within the bite of her shell there. Returns the gash's ends on her shell, x, y and z of each, or nothing where it misses her hull.
fn gash(
    hit: &IcebergHit,
    structure: &ShipStructure,
    bands: &HitBands,
    mut sink_stream: Option<&mut SimRng>,
    damage: &mut HitDamage,
) -> Vec<f64> {
    let mut cuts = vec![damage.from_x, damage.to_x];
    for section in &structure.sections {
        cut(&mut cuts, section.x - (section.length * 0.5), damage);
        cut(&mut cuts, section.x + (section.length * 0.5), damage);
    }

    let mut levels = vec![structure.hit_zone_y.x, structure.hit_zone_y.y];
    for cell in &structure.cells {
        cut(&mut cuts, cell.low.x, damage);
        cut(&mut cuts, cell.high.x, damage);
        levels.push(cell.low.y);
        levels.push(cell.high.y);
    }

    if hit.depth_end != hit.depth_start {
        // Where the gash's line passes each height.
        for level in levels {
            let under = structure.waterline_y - level - hit.depth_start;
            cut(
                &mut cuts,
                hit.start_x + (under * hit.length / (hit.depth_end - hit.depth_start)),
                damage,
            );
        }
    }

    // C#'s List<double>.Sort: no NaN is cut, so the total order sorts them the same.
    cuts.sort_by(f64::total_cmp);
    let count = structure.cells.len();
    let mut runs = vec![0.0; count];

    // Per cell, the cell at her shell its hole opens into, or -1 for the sea; and the least and
    // the most x, y and z of the gash in it.
    let mut into = vec![-1i32; count];
    let mut reach = vec![
        [
            f64::INFINITY,
            f64::INFINITY,
            f64::INFINITY,
            f64::NEG_INFINITY,
            f64::NEG_INFINITY,
            f64::NEG_INFINITY,
        ];
        count
    ];
    let mut trace = damage.trace.clone();
    let mut ends: Vec<f64> = Vec::new();
    for index in 0..cuts.len() - 1 {
        let a = cuts[index];
        let b = cuts[index + 1];
        let middle = (a + b) * 0.5;
        let section = structure.section_at_by_scan(middle);
        let Some(section) = section.filter(|_| b - a > HitMapper::SLIVER) else {
            continue;
        };

        let y = height(hit, structure, middle);
        let shell = section.shell_at(y, hit.side);
        if shell.is_nan() {
            continue;
        }

        let y_a = height(hit, structure, a);
        let y_b = height(hit, structure, b);
        if ends.is_empty() {
            ends = vec![a, y_a, shell, 0.0, 0.0, 0.0];
            trace.push(Vec3::new(a, y_a, shell));
        }

        trace.push(Vec3::new(middle, y, shell));
        ends[3] = b;
        ends[4] = y_b;
        ends[5] = shell;
        let inner = shell - (hit.side as f64 * hit.bite);
        let mut outer = -1;
        for (cell_index, cell) in structure.cells.iter().enumerate() {
            let mut inside = middle > cell.low.x && middle < cell.high.x;
            inside = inside && y > cell.low.y && y < cell.high.y;
            if !inside
                || SimMath::max(shell, inner) < cell.low.z
                || SimMath::min(shell, inner) > cell.high.z
            {
                continue;
            }

            runs[cell_index] += b - a;

            // Where the gash breaks into the cell: her shell, or the cell's side nearest it.
            let z = SimMath::clamp(shell, cell.low.z, cell.high.z);
            if z == shell {
                outer = cell_index as i32;
            } else if into[cell_index] == -1 {
                into[cell_index] = -2;
            }

            extend(&mut reach[cell_index], a, y_a, z);
            extend(&mut reach[cell_index], b, y_b, z);
        }

        for opens in &mut into {
            if *opens == -2 {
                *opens = outer;
            }
        }
    }

    if !ends.is_empty() {
        trace.push(Vec3::new(ends[3], ends[4], ends[5]));
    }

    damage.trace = trace;
    for cell_index in 0..count {
        if runs[cell_index] >= SimMath::max(bands.least_run, HitMapper::SLIVER) {
            let mut unevenness = 1.0;
            if let Some(stream) = sink_stream.as_deref_mut() {
                unevenness = stream.randf_range(bands.unevenness.x, bands.unevenness.y);
            }

            let share = hit.width * runs[cell_index] * unevenness;
            let mut hole = opening(
                &structure.cells[cell_index].name,
                &reach[cell_index],
                share,
                runs[cell_index],
            );
            if into[cell_index] >= 0 {
                hole.joins[1] = structure.cells[into[cell_index] as usize].name.clone();
            }

            damage.openings.push(hole);
        }
    }

    ends
}

/// One GASH opening of an area from a cell to the sea, over the stretch of shell its reach spans: as long as the gash runs in the cell, as tall as its line climbs there and the slit it is as wide as.
fn opening(cell_name: &str, reach: &[f64; 6], area: f64, run: f64) -> ShipOpening {
    ShipOpening {
        name: format!("gash_{cell_name}"),
        kind: OpeningKind::Gash,
        joins: vec![cell_name.to_string(), ShipOpening::SEA.to_string()],
        centre: Vec3::new(
            (reach[0] + reach[3]) * 0.5,
            (reach[1] + reach[4]) * 0.5,
            (reach[2] + reach[5]) * 0.5,
        ),
        size: Vec3::new(reach[3] - reach[0], reach[4] - reach[1] + (area / run), 0.0),
        area,
        ..Default::default()
    }
}

/// Every watertight wall across her within some metres of either of the gash's ends: its ends lie along her, so a wall along her — a hold's side — runs beside the gash, never past an end of it.
fn weaken(structure: &ShipStructure, within: f64, ends: &[f64], damage: &mut HitDamage) {
    if ends.is_empty() {
        return;
    }

    for wall in &structure.walls {
        if wall.axis != WallAxis::Across {
            continue;
        }

        for end in 0..2 {
            let x = ends[end * 3];
            let y = ends[(end * 3) + 1];
            let z = ends[(end * 3) + 2];
            if distance_squared(wall, x, y, z) <= within * within {
                damage.weakened.push(wall.name.clone());
                break;
            }
        }
    }
}

/// The doors the ship shuts at the hit that will jam open, then the openings that start shut and were left open: one draw for each with a chance of it, in her openings' order.
fn fittings(structure: &ShipStructure, sink_stream: &mut SimRng, damage: &mut HitDamage) {
    for opening in &structure.openings {
        if opening.shuts_at_hit
            && opening.flip_chance > 0.0
            && sink_stream.randf() < opening.flip_chance
        {
            damage.jammed.push(opening.name.clone());
        }
    }

    for opening in &structure.openings {
        let shut = opening.starts == OpeningStart::Shut;
        if !opening.shuts_at_hit
            && shut
            && opening.flip_chance > 0.0
            && sink_stream.randf() < opening.flip_chance
        {
            damage.left_open.push(opening.name.clone());
        }
    }
}

/// The gash's height at an x: its line, kept within her hit zone.
fn height(hit: &IcebergHit, structure: &ShipStructure, x: f64) -> f64 {
    let y = structure.waterline_y - hit.depth_at(x);
    SimMath::clamp(y, structure.hit_zone_y.x, structure.hit_zone_y.y)
}

/// Cuts the gash at an x where that falls inside it.
fn cut(cuts: &mut Vec<f64>, x: f64, damage: &HitDamage) {
    if x > damage.from_x && x < damage.to_x {
        cuts.push(x);
    }
}

fn extend(reach: &mut [f64; 6], x: f64, y: f64, z: f64) {
    reach[0] = SimMath::min(reach[0], x);
    reach[1] = SimMath::min(reach[1], y);
    reach[2] = SimMath::min(reach[2], z);
    reach[3] = SimMath::max(reach[3], x);
    reach[4] = SimMath::max(reach[4], y);
    reach[5] = SimMath::max(reach[5], z);
}

/// How far a ship point stands from a wall across her, squared.
fn distance_squared(wall: &ShipWall, x: f64, y: f64, z: f64) -> f64 {
    let off_across = SimMath::max(SimMath::max(wall.span.x - z, z - wall.span.y), 0.0);
    let off_up = SimMath::max(SimMath::max(wall.bottom - y, y - wall.top), 0.0);
    ((x - wall.at) * (x - wall.at)) + (off_across * off_across) + (off_up * off_up)
}
