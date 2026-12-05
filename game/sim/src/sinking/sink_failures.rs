//! Things that give way (§5b.1; steps 3, 9 and 10 of the physics; SH31): SinkStepper's failures
//! stage. Every shut door, hatch, window and porthole that can fail, every watertight door once
//! the ship has shut it, and every panel of a watertight wall — where it parts two cells —
//! starts to leak at one head of water across it and gives way at another, for good: a collapse
//! is one-way. A hinged door opens at its leak head with the flow and holds against it to its
//! collapse head. A wall the hit ended beside, and every door in it, gives way at the share of
//! its strength — its collapse head — the hit left it (HitDamage); its seals leak where they
//! did. The heads are the stepper's, read across each opening as its flow reads them. It holds
//! the rest of the fittings the physics fails too — her funnels (FunnelStays), her generator,
//! emergency power, lights and pumps (ShipPower) — and her bending (HullGirder), and gives the
//! bake how far she stands from every threshold, so a step lands where each is first passed
//! (Gaps): every failure is a threshold on the bake's own state, never a draw (D4). Only +, −,
//! ×, ÷ and square roots on 64-bit floats run here (R21). Heads in metres of sea. The Godot
//! game's branches on the extension (SinkNative) and its Watched, which hands the extension the
//! watched openings, are not here: this is the path they stood in for.
//!
//! Ported from the C# `Sinking/SinkFailures.cs`; bodies are `todo!()` until its work package
//! (docs/port-plan.md) fills them.

use crate::shared::Shared;
use crate::sinking::flood_state::FloodState;
use crate::sinking::funnel_stays::FunnelStays;
use crate::sinking::hit_damage::HitDamage;
use crate::sinking::hull_girder::HullGirder;
use crate::sinking::sea_physics::SeaPhysics;
use crate::sinking::ship_motion::ShipMotion;
use crate::sinking::ship_opening::ShipOpening;
use crate::sinking::ship_power::ShipPower;
use crate::sinking::ship_structure::ShipStructure;
use crate::sinking::ship_wall::ShipWall;
use crate::sinking::sink_air::SinkAir;
use crate::sinking::sink_stepper::SinkStepper;
use crate::vec2i::Vec2i;
use std::sync::Arc;

/// Things that give way (§5b.1; steps 3, 9 and 10 of the physics; SH31): SinkStepper's failures stage. Every shut door, hatch, window and porthole that can fail, every watertight door once the ship has shut it, and every panel of a watertight wall — where it parts two cells — starts to leak at one head of water across it and gives way at another, for good: a collapse is one-way. A hinged door opens at its leak head with the flow and holds against it to its collapse head. A wall the hit ended beside, and every door in it, gives way at the share of its strength — its collapse head — the hit left it (HitDamage); its seals leak where they did. The heads are the stepper's, read across each opening as its flow reads them. It holds the rest of the fittings the physics fails too — her funnels (FunnelStays), her generator, emergency power, lights and pumps (ShipPower) — and her bending (HullGirder), and gives the bake how far she stands from every threshold, so a step lands where each is first passed (Gaps): every failure is a threshold on the bake's own state, never a draw (D4). Only +, −, ×, ÷ and square roots on 64-bit floats run here (R21). Heads in metres of sea. The Godot game's branches on the extension (SinkNative) and its Watched, which hands the extension the watched openings, are not here: this is the path they stood in for.
#[derive(Clone, Debug)]
pub struct SinkFailures {
    /// Per opening that can fail, in the stepper's order: its index there, the seconds the ship takes to shut it (SinkOpenings.OpenShare: under 0 for one shut from the start) — none fails before it is shut — the heads at which it leaks and gives way — 0 for never — its leak's share of its area, and for a hinged door the side it opens toward, 1 its second, -1 its first, 0 for none.
    index: Vec<i32>,
    shut_time: Vec<f64>,
    leak: Vec<f64>,
    collapse: Vec<f64>,
    leak_share: Vec<f64>,
    toward: Vec<i32>,
    /// Per opening that can fail, its first side and its second there: a cell, or the sea.
    first: Vec<i32>,
    second: Vec<i32>,
    structure: Arc<ShipStructure>,
    damage: Arc<HitDamage>,
    /// Her pockets' pressures: a test puts another air here, as the Godot game's do.
    air: Shared<SinkAir>,
    /// The heads across every watched opening at the state last asked of, and that state.
    across: Vec<f64>,
    across_state: Option<FloodState>,
    funnels: Shared<FunnelStays>,
    power: Shared<ShipPower>,
    girder: Option<HullGirder>,
}

impl SinkFailures {
    /// Water this close to a threshold, in metres — or a sine, or a second — has reached it: the bake's millimetre (SinkBake.REACHED), so a step it lands there fails it.
    pub const REACHED: f64 = 1e-3;

    /// What an opening's failure leaves it (FloodState.Opened): given way.
    pub const GAVE_WAY: f64 = 1.0;

    /// The failures of a structure after a hit that did damage, under the sea's constants, her pockets' pressures the air's; her bending measured as motion moves her, with the bending stage on and a strength to measure it against.
    pub fn new(
        structure: Arc<ShipStructure>,
        damage: Arc<HitDamage>,
        sea: Arc<SeaPhysics>,
        motion: Option<Shared<ShipMotion>>,
        air: Shared<SinkAir>,
    ) -> Self {
        todo!()
    }

    /// What of a structure is shut and can fail after the damage, in her data's order: every opening that starts shut, can fail and the hit did not leave open; then every panel of her watertight walls (Panels). A door the ship shuts at the hit is among her openings already (Watch).
    pub fn shut(structure: &Arc<ShipStructure>, damage: &Arc<HitDamage>) -> Vec<ShipOpening> {
        todo!()
    }

    /// A panel for every pair of cells a watertight wall of a structure parts, where their faces meet on it: shut, leaking and giving way at the wall's heads.
    pub fn panels(structure: &Arc<ShipStructure>) -> Vec<ShipOpening> {
        todo!()
    }

    /// Watches an opening, the stepper's index, whose sides there are sides and which the ship takes shutTime to shut — one shut until it fails, or a door the ship shuts at the hit and did not jam: the heads it leaks and gives way at — in a wall the hit weakened, the share of its collapse head the hit left it, never leaking later than that — and the side a hinged door opens toward.
    pub fn watch(&mut self, index: i32, opening: &ShipOpening, sides: Vec2i, shut_time: f64) {
        todo!()
    }

    /// Whether the stepper's opening index is one that can fail.
    pub fn watches(&self, index: i32) -> bool {
        todo!()
    }

    /// Fills a state, at the hit, with nothing given way: her funnels standing, her generator running and her lights on, her bending measured.
    pub fn start(&self, state: &FloodState) {
        todo!()
    }

    /// Measures a state's bending into it (HullGirder), with the bending stage on: the bake asks it of every state it keeps — it moves nothing, so a step tried and not kept never pays for it.
    pub fn measure(&self, state: &FloodState) {
        todo!()
    }

    /// Fails into the next state — a state stepped seconds by the stepper, which stands turned to it — whatever its heads and attitude have brought to a threshold: each opening at its heads, her funnels, her power and lights; and lifts out to the sea what her pumps lifted over the step while her generator ran, her motion meeting the lighter water in the next step.
    pub fn follow(
        &mut self,
        state: &FloodState,
        next: &mut FloodState,
        seconds: f64,
        stepper: &SinkStepper,
    ) {
        todo!()
    }

    /// How far under each threshold a state stands — per opening that can fail its leak's, then its giving way's; then her funnels' and her power's (FunnelStays, ShipPower) — under 0 past it, whether it has failed there or not, so the bake lands a step where it is first passed; infinity for none to come. Her lamps are none of these: they never move the physics, so no step lands on them (ShipPower.LampGaps).
    pub fn gaps(&mut self, state: &FloodState, stepper: &SinkStepper) -> Vec<f64> {
        todo!()
    }

    /// How many gaps Gaps gives: two per watched opening, then her funnels' and her power's.
    pub fn gap_count(&self) -> i32 {
        todo!()
    }

    /// Gaps() written into found from its place from on, GapCount() of them: what the bake asks at every step, after a piece's own (BakePiece.GapsOf).
    pub fn gaps_into(
        &mut self,
        state: &FloodState,
        stepper: &SinkStepper,
        found: &[f64],
        from: i32,
    ) {
        todo!()
    }

    /// Her funnels and her power, for the bake's events.
    pub fn funnels(&self) -> Shared<FunnelStays> {
        todo!()
    }

    pub fn power(&self) -> Shared<ShipPower> {
        todo!()
    }

    /// Her hull as a girder, or null where nothing measures her bending.
    pub fn girder(&self) -> Option<&HullGirder> {
        todo!()
    }

    /// The share of its heads an opening of a structure keeps after the damage: what the hit left a watertight wall it ended beside, for a panel of it or an opening in it — flat across its axis, on its plane, between two of the cells it parts — and all of them for any other.
    pub fn kept_share(
        structure: &Arc<ShipStructure>,
        damage: &Arc<HitDamage>,
        opening: &ShipOpening,
    ) -> f64 {
        todo!()
    }

    /// Whether an opening is a panel of a wall or an opening in it: flat across its axis, on its plane, between two of the cells it parts.
    pub fn in_wall(wall: &ShipWall, opening: &ShipOpening) -> bool {
        todo!()
    }
}
