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
//! Ported from the C# `Sinking/HitMapper.cs`; bodies are `todo!()` until its work package
//! (docs/port-plan.md) fills them.

use crate::sim_rng::SimRng;
use crate::sinking::hit_bands::HitBands;
use crate::sinking::hit_damage::HitDamage;
use crate::sinking::iceberg_hit::IcebergHit;
use crate::sinking::ship_structure::ShipStructure;
use std::sync::Arc;

/// Maps an iceberg hit onto a ship (§5b.1): the gash, a straight line along her shell within her hit zone, becomes one thin opening for each cell it crosses within its bite for least_run or more — to the sea from the cell at her shell, and from a cell behind that one into it: a gash biting less deep than a side void is wide opens only the void, a deeper one holes the void's inner wall too — each bigger or smaller than its share of the gash by a factor from the bands, as real damage is uneven; the watertight walls next to its ends are weakened; then, from the same stream and in a fixed order, the watertight doors that will jam open and the openings that were left open. An explicit hit draws nothing: every share is even and it names its own doors and openings. Pure in (hit, ship, bands, stream), and only +, −, ×, ÷ run on 64-bit floats here (D4, R21). The Godot game keeps a gash's centre and size, and its trace, in 32-bit vectors; here they stay the doubles they were worked out as.
pub struct HitMapper;

impl HitMapper {
    /// A stretch of the gash shorter than this is nothing, in metres.
    pub const SLIVER: f64 = 1e-6;

    /// What a hit does to a structure, drawing from the sinking stream each crossed cell's unevenness in her cells' order, then the doors that jam, then the openings left open, each in her openings' order.
    pub fn map(
        hit: &Arc<IcebergHit>,
        structure: &Arc<ShipStructure>,
        bands: &Arc<HitBands>,
        sink_stream: &SimRng,
    ) -> Arc<HitDamage> {
        todo!()
    }

    /// What an explicit hit does to a structure, weakening walls as the bands say: no draw — every cell's share of the gash even — and its own jammed doors and openings left open.
    pub fn map_explicit(
        hit: &Arc<IcebergHit>,
        structure: &Arc<ShipStructure>,
        bands: &Arc<HitBands>,
    ) -> Arc<HitDamage> {
        todo!()
    }
}
