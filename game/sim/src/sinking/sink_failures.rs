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
//! Ported from the C# `Sinking/SinkFailures.cs`.

use crate::shared::Shared;
use crate::sim_math::SimMath;
use crate::sinking::flood_cell::FloodCell;
use crate::sinking::flood_state::FloodState;
use crate::sinking::funnel_stays::FunnelStays;
use crate::sinking::hit_damage::HitDamage;
use crate::sinking::hull_girder::HullGirder;
use crate::sinking::sea_physics::SeaPhysics;
use crate::sinking::ship_motion::ShipMotion;
use crate::sinking::ship_opening::ShipOpening;
use crate::sinking::ship_opening::{OpeningKind, OpeningStart};
use crate::sinking::ship_power::ShipPower;
use crate::sinking::ship_structure::ShipStructure;
use crate::sinking::ship_wall::ShipWall;
use crate::sinking::ship_wall::WallAxis;
use crate::sinking::sink_air::SinkAir;
use crate::sinking::sink_openings::SinkOpenings;
use crate::sinking::sink_stepper::SinkStepper;
use crate::vec2i::Vec2i;
use crate::vec3::Vec3;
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
        let girder = match &motion {
            Some(motion) if sea.bending && structure.strength.is_some() => {
                Some(HullGirder::new(&structure, &sea, motion.clone()))
            }
            _ => None,
        };
        SinkFailures {
            index: Vec::new(),
            shut_time: Vec::new(),
            leak: Vec::new(),
            collapse: Vec::new(),
            leak_share: Vec::new(),
            toward: Vec::new(),
            first: Vec::new(),
            second: Vec::new(),
            funnels: Shared::new(FunnelStays::new(structure.clone(), sea.clone())),
            power: Shared::new(ShipPower::new(structure.clone(), sea.clone())),
            structure,
            damage,
            air,
            across: Vec::new(),
            across_state: None,
            girder,
        }
    }

    /// Puts another air in the place of her pockets' pressures, as the Godot tests set the
    /// failures' own `_air` (FalseHeadTests' Squeeze: C# reaches the private field by name).
    pub fn put_air(&mut self, air: Shared<SinkAir>) {
        self.air = air;
    }

    /// What of a structure is shut and can fail after the damage, in her data's order: every opening that starts shut, can fail and the hit did not leave open; then every panel of her watertight walls (Panels). A door the ship shuts at the hit is among her openings already (Watch).
    pub fn shut(structure: &ShipStructure, damage: &HitDamage) -> Vec<ShipOpening> {
        let mut found = Vec::new();
        for opening in &structure.openings {
            let left_open = damage.left_open.contains(&opening.name);
            if opening.starts == OpeningStart::Shut && !left_open && opening.can_fail() {
                found.push(opening.clone());
            }
        }

        found.extend(Self::panels(structure));
        found
    }

    /// A panel for every pair of cells a watertight wall of a structure parts, where their faces meet on it: shut, leaking and giving way at the wall's heads.
    pub fn panels(structure: &ShipStructure) -> Vec<ShipOpening> {
        let mut made = Vec::new();
        for wall in &structure.walls {
            let axis = if wall.axis == WallAxis::Across { 0 } else { 2 };
            let other = 2 - axis;
            for before in &wall.cells {
                let low: &FloodCell = &structure.cells[structure.cell_named(before) as usize];
                if !SimMath::is_equal_approx(low.high[axis], wall.at) {
                    continue;
                }

                for after in &wall.cells {
                    let high: &FloodCell = &structure.cells[structure.cell_named(after) as usize];
                    if !SimMath::is_equal_approx(high.low[axis], wall.at) {
                        continue;
                    }

                    let from =
                        SimMath::max(SimMath::max(low.low[other], high.low[other]), wall.span.x);
                    let to =
                        SimMath::min(SimMath::min(low.high[other], high.high[other]), wall.span.y);
                    let bottom = SimMath::max(SimMath::max(low.low.y, high.low.y), wall.bottom);
                    let top = SimMath::min(SimMath::min(low.high.y, high.high.y), wall.top);
                    if to <= from || top <= bottom {
                        continue;
                    }

                    let joins = vec![before.clone(), after.clone()];
                    let along = (from + to) * 0.5;
                    let centre = if axis == 0 {
                        Vec3::new(wall.at, (bottom + top) * 0.5, along)
                    } else {
                        Vec3::new(along, (bottom + top) * 0.5, wall.at)
                    };
                    let size = if axis == 0 {
                        Vec3::new(0.0, top - bottom, to - from)
                    } else {
                        Vec3::new(to - from, top - bottom, 0.0)
                    };
                    let panel = ShipOpening {
                        name: format!("panel_{}_{}_{}", wall.name, before, after),
                        kind: OpeningKind::Panel,
                        joins,
                        centre,
                        size,
                        starts: OpeningStart::Shut,
                        leak_head: wall.leak_head,
                        collapse_head: wall.collapse_head,
                        leak_area: wall.leak_area,
                        ..ShipOpening::default()
                    };
                    made.push(panel);
                }
            }
        }

        made
    }

    /// Watches an opening, the stepper's index, whose sides there are sides and which the ship takes shutTime to shut — one shut until it fails, or a door the ship shuts at the hit and did not jam: the heads it leaks and gives way at — in a wall the hit weakened, the share of its collapse head the hit left it, never leaking later than that — and the side a hinged door opens toward.
    pub fn watch(&mut self, index: i32, opening: &ShipOpening, sides: Vec2i, shut_time: f64) {
        let kept = Self::kept_share(&self.structure, &self.damage, opening);
        self.index.push(index);
        self.first.push(sides.x);
        self.second.push(sides.y);
        self.shut_time.push(shut_time);
        let collapse = opening.collapse_head * kept;
        self.leak.push(if collapse > 0.0 {
            SimMath::min(opening.leak_head, collapse)
        } else {
            opening.leak_head
        });
        self.collapse.push(collapse);
        self.leak_share
            .push(SimMath::min(opening.leak_area / opening.flow_area(), 1.0));
        let mut toward = 0;
        if !opening.opens_toward.is_empty() {
            let cell = self.structure.cell_named(&opening.opens_toward);
            toward = if (if cell != -1 {
                cell
            } else {
                SinkStepper::OUTSIDE
            }) == sides.y
            {
                1
            } else {
                -1
            };
        }

        self.toward.push(toward);
    }

    /// Whether the stepper's opening index is one that can fail.
    pub fn watches(&self, index: i32) -> bool {
        self.index.contains(&index)
    }

    /// Fills a state, at the hit, with nothing given way: her funnels standing, her generator running and her lights on, her bending measured.
    pub fn start(&mut self, state: &mut FloodState) {
        self.funnels.borrow().start(state);
        self.power.borrow().start(state);
        self.measure(state);
    }

    /// Measures a state's bending into it (HullGirder), with the bending stage on: the bake asks it of every state it keeps — it moves nothing, so a step tried and not kept never pays for it.
    pub fn measure(&mut self, state: &mut FloodState) {
        if let Some(girder) = &mut self.girder {
            girder.measure(state);
        }
    }

    /// Fails into the next state — a state stepped seconds by the stepper, which stands turned to it — whatever its heads and attitude have brought to a threshold: each opening at its heads, her funnels, her power and lights; and lifts out to the sea what her pumps lifted over the step while her generator ran, her motion meeting the lighter water in the next step.
    pub fn follow(
        &mut self,
        state: &FloodState,
        next: &mut FloodState,
        seconds: f64,
        stepper: &SinkStepper,
    ) {
        let pumped = self.power.borrow().pumping(state);
        let mut at = 0;
        while at < pumped.len() {
            let cell = pumped[at] as usize;
            let amount = SimMath::min(
                pumped[at + 1] * seconds,
                SimMath::max(next.water[cell], 0.0),
            );
            next.water[cell] -= amount;
            next.sea_given -= amount;
            next.heads[cell] = stepper.head(cell as i32, next.water[cell]);
            at += 2;
        }

        let heads = self.heads_across(next, stepper);
        self.fail(next, &heads);
        self.funnels.borrow().follow(next);
        self.power.borrow().follow(state, next, seconds);
    }

    /// How far under each threshold a state stands — per opening that can fail its leak's, then its giving way's; then her funnels' and her power's (FunnelStays, ShipPower) — under 0 past it, whether it has failed there or not, so the bake lands a step where it is first passed; infinity for none to come. Her lamps are none of these: they never move the physics, so no step lands on them (ShipPower.LampGaps).
    pub fn gaps(&mut self, state: &FloodState, stepper: &SinkStepper) -> Vec<f64> {
        let mut found = vec![0.0; self.gap_count() as usize];
        self.gaps_into(state, stepper, &mut found, 0);
        found
    }

    /// How many gaps Gaps gives: two per watched opening, then her funnels' and her power's.
    pub fn gap_count(&self) -> i32 {
        (self.index.len() * 2) as i32
            + self.funnels.borrow().fittings().len() as i32
            + ShipPower::GAP_COUNT
    }

    /// Gaps() written into found from its place from on, GapCount() of them: what the bake asks at every step, after a piece's own (BakePiece.GapsOf).
    pub fn gaps_into(
        &mut self,
        state: &FloodState,
        stepper: &SinkStepper,
        found: &mut [f64],
        from: i32,
    ) {
        let heads = self.heads_across(state, stepper);
        let mut put = self.opening_gaps(&heads, found, from as usize);
        let funnels = self.funnels.borrow().gaps(state);
        found[put..put + funnels.len()].copy_from_slice(&funnels);
        put += funnels.len();
        let power = self.power.borrow().gaps(state);
        found[put..put + power.len()].copy_from_slice(&power);
    }

    /// Her funnels and her power, for the bake's events.
    pub fn funnels(&self) -> Shared<FunnelStays> {
        self.funnels.clone()
    }

    pub fn power(&self) -> Shared<ShipPower> {
        self.power.clone()
    }

    /// Her hull as a girder, or null where nothing measures her bending.
    pub fn girder(&self) -> Option<&HullGirder> {
        self.girder.as_ref()
    }

    /// The share of its heads an opening of a structure keeps after the damage: what the hit left a watertight wall it ended beside, for a panel of it or an opening in it — flat across its axis, on its plane, between two of the cells it parts — and all of them for any other.
    pub fn kept_share(structure: &ShipStructure, damage: &HitDamage, opening: &ShipOpening) -> f64 {
        for wall in &structure.walls {
            if damage.weakened.contains(&wall.name) && Self::in_wall(wall, opening) {
                return damage.weakened_to;
            }
        }

        1.0
    }

    /// Whether an opening is a panel of a wall or an opening in it: flat across its axis, on its plane, between two of the cells it parts.
    pub fn in_wall(wall: &ShipWall, opening: &ShipOpening) -> bool {
        let axis = if wall.axis == WallAxis::Across { 0 } else { 2 };
        if opening.facing() != axis
            || !SimMath::is_equal_approx(opening.centre[axis as usize], wall.at)
        {
            return false;
        }

        wall.cells.contains(&opening.joins[0]) && wall.cells.contains(&opening.joins[1])
    }

    fn fail(&self, next: &mut FloodState, heads: &[f64]) {
        for watched in 0..self.index.len() {
            let index = self.index[watched] as usize;

            // What has given way stays so, shut or not: asked first, as the cheaper.
            if next.opened[index] >= Self::GAVE_WAY {
                continue;
            }

            let shut = SinkOpenings::open_share(self.shut_time[watched], next.seconds, 0.0) <= 0.0;
            if !shut {
                continue;
            }

            let across = heads[watched];
            if self.gives_way_gap(watched, across) <= Self::REACHED {
                next.opened[index] = Self::GAVE_WAY;
            } else if next.opened[index] == 0.0
                && self.leak[watched] > 0.0
                && self.leak[watched] - SimMath::abs(across) <= Self::REACHED
            {
                next.opened[index] = self.leak_share[watched];
            }
        }
    }

    fn opening_gaps(&self, heads: &[f64], found: &mut [f64], from: usize) -> usize {
        let mut put = from;
        for watched in 0..self.index.len() {
            let across = SimMath::abs(heads[watched]);
            let leaks = self.leak[watched] > 0.0 && self.leak_share[watched] > 0.0;
            found[put] = if leaks {
                self.leak[watched] - across
            } else {
                f64::INFINITY
            };
            found[put + 1] = self.gives_way_gap(watched, heads[watched]);
            put += 2;
        }

        put
    }

    /// C# keeps the answer for the state object it last read (ReferenceEquals); here for the
    /// state equal to it in every field, which that object always is.
    fn heads_across(&mut self, state: &FloodState, stepper: &SinkStepper) -> Vec<f64> {
        if self.across_state.as_ref() == Some(state) {
            return self.across.clone();
        }

        self.across_state = Some(state.clone());
        if self.across.len() != self.index.len() {
            self.across = vec![0.0; self.index.len()];
        }

        // The head each side truly pushes with: the sea's, or a cell's own but over its
        // ceiling no higher than the surface drives it — past that it is only water over its
        // box on the thin surface, a step's slip reading as metres of head. Worked here, the
        // stepper's arrays read once: this runs over every watched opening for every state.
        let heads = &state.heads;
        let ceilings = stepper.ceilings();
        let sills = stepper.sills();
        let surface = highest_surface(state, ceilings);
        let mut air = self.air.borrow_mut();
        for watched in 0..self.index.len() {
            let first = self.first[watched];
            let second = self.second[watched];
            let sill = sills[self.index[watched] as usize];
            let mut pushing = if first == SinkStepper::OUTSIDE {
                state.sea
            } else {
                SimMath::min(
                    heads[first as usize],
                    SimMath::max(ceilings[first as usize], surface),
                )
            };
            let mut pushed = if second == SinkStepper::OUTSIDE {
                state.sea
            } else {
                SimMath::min(
                    heads[second as usize],
                    SimMath::max(ceilings[second as usize], surface),
                )
            };
            self.across[watched] = 0.0;
            if pushing > sill || pushed > sill {
                pushing = SimMath::min(pushing + air.lift(first, second, heads), surface);
                pushed = SimMath::min(pushed + air.lift(second, first, heads), surface);
                self.across[watched] = SimMath::max(pushing, sill) - SimMath::max(pushed, sill);
            }
        }

        self.across.clone()
    }

    fn gives_way_gap(&self, watched: usize, across: f64) -> f64 {
        let with_flow = self.toward[watched] != 0 && across * f64::from(self.toward[watched]) > 0.0;
        let mut head = self.collapse[watched];
        if with_flow && self.leak[watched] > 0.0 {
            head = self.leak[watched];
        }

        if head <= 0.0 {
            return f64::INFINITY;
        }

        head - SimMath::abs(across)
    }
}

fn highest_surface(state: &FloodState, ceilings: &[f64]) -> f64 {
    let mut highest = state.sea;
    let heads = &state.heads;
    let water = &state.water;
    for cell in 0..heads.len() {
        if water[cell] > 0.0 && heads[cell] < ceilings[cell] {
            highest = SimMath::max(highest, heads[cell]);
        }
    }

    highest
}
