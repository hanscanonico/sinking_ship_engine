//! What a match's iceberg hit does to her before any water moves (HitMapper): the gash's
//! openings, its line along her shell, the walls it weakens, the doors that jam and the
//! openings left open. Match data like the hit, never in a snapshot. Ship-local metres.

use crate::sinking::ship_opening::ShipOpening;
use crate::vec3::Vec3;

/// What a match's iceberg hit does to her before any water moves (HitMapper): openings, the
/// gash's line, weakened walls, jammed doors and openings left open. Never in a snapshot.
#[derive(Clone, Debug)]
pub struct HitDamage {
    /// The gash's span along her within her hit zone; ToX at or under FromX when it misses the zone.
    pub from_x: f64,
    pub to_x: f64,
    /// One GASH opening per cell the gash crosses within its bite, in her cells' order.
    pub openings: Vec<ShipOpening>,
    /// Where the gash runs on her shell, aft to fore: where it is seen from outside.
    pub trace: Vec<Vec3>,
    /// The watertight walls next to its ends, in her walls' order, and the share of their strength they keep.
    pub weakened: Vec<String>,
    pub weakened_to: f64,
    /// The watertight doors that will jam open as the ship shuts them, and the openings that start shut but were left open — a porthole — each in her openings' order.
    pub jammed: Vec<String>,
    pub left_open: Vec<String>,
    /// The sea she is struck in: its waves' height, in metres, drawn once a match from the scenario's band (SinkScenario.wave_height) — 0 for a still sea. What her open wells ship (ShippedWater).
    pub wave_height: f64,
    /// How deep the sea is under her, in metres (SinkScenario.sea_depth): where the bottom she can come to rest on lies (Seabed).
    pub sea_depth: f64,
}

impl HitDamage {
    /// The area the gash lets the sea in through, all its openings together, in m².
    pub fn area(&self) -> f64 {
        let mut total = 0.0;
        for opening in &self.openings {
            total += opening.area;
        }

        total
    }
}

impl Default for HitDamage {
    /// The C# field initializers: no gash, nothing weakened, a still sea with no bottom.
    fn default() -> Self {
        HitDamage {
            from_x: 0.0,
            to_x: 0.0,
            openings: Vec::new(),
            trace: Vec::new(),
            weakened: Vec::new(),
            weakened_to: 1.0,
            jammed: Vec::new(),
            left_open: Vec::new(),
            wave_height: 0.0,
            sea_depth: f64::INFINITY,
        }
    }
}
