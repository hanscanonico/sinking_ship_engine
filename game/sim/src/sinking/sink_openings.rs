//! The openings water can pass in her, as SinkStepper reads them (§5b.1): compiled once from
//! her structure and the hit, in her openings' order then the gash's, each added to her air
//! (SinkAir) and, once it can fail, watched by her failures (SinkFailures). Ship- local metres.
//!
//! Ported from the C# `Sinking/SinkOpenings.cs`; bodies are `todo!()` until its work package
//! (docs/port-plan.md) fills them.

use crate::sinking::hit_damage::HitDamage;
use crate::sinking::ship_opening::ShipOpening;
use crate::sinking::ship_structure::ShipStructure;
use crate::sinking::sink_air::SinkAir;
use crate::sinking::sink_failures::SinkFailures;
use std::sync::Arc;

/// The openings water can pass in her, as SinkStepper reads them (§5b.1): compiled once from her structure and the hit, in her openings' order then the gash's, each added to her air (SinkAir) and, once it can fail, watched by her failures (SinkFailures). Ship- local metres.
#[derive(Clone, Debug)]
pub struct SinkOpenings {
    /// Per opening: its name and kind, its sides — each a cell or SinkStepper.Outside; a hole in a floor's first side is the one under it — whether it is a hole in a floor, its middle and its half extents along x, y and z, the area water passes through, and the seconds it takes to shut from the hit — 0 for one that stays as it is, under 0 for one shut until it fails.
    pub names: Vec<String>,
    pub kinds: Vec<i32>,
    pub first: Vec<i32>,
    pub second: Vec<i32>,
    pub in_floor: Vec<u8>,
    pub middle: Vec<f64>,
    pub half: Vec<f64>,
    pub flow_area: Vec<f64>,
    pub shut_time: Vec<f64>,
}

impl SinkOpenings {
    /// Adds an opening of a structure to the openings water can pass, and to the air — one shut until it fails, with the failures stage on — watched by the failures (null without that stage) for failing once it can fail and is shut, or is a door the ship shuts and did not jam.
    /// C# defaults: shut = false.
    pub fn add(
        &mut self,
        structure: &Arc<ShipStructure>,
        opening: &ShipOpening,
        damage: &Arc<HitDamage>,
        air: &mut SinkAir,
        failures: Option<&mut SinkFailures>,
        shut: bool,
    ) {
        todo!()
    }

    /// How open, 0…1, an opening is seconds after the hit: one the ship shuts in shutTime slides shut evenly, one that jammed or that is not shut — 0 — stays as it is, one shut from the start — under 0 — stays shut; and none is less open than a failure has made it, opened (FloodState.Opened). The schedule's doors and the physics' read this one answer.
    /// C# defaults: opened = 0.0.
    pub fn open_share(shut_time: f64, seconds: f64, opened: f64) -> f64 {
        todo!()
    }
}
