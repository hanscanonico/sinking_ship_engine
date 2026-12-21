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

/// Every failure is a threshold on the bake's own state, never a draw.
#[derive(Clone, Debug)]
pub struct SinkFailures {
    /// Per opening that can fail, in the stepper's order.
    index: Vec<i32>,
    shut_time: Vec<f64>,
    /// 0 for never.
    leak: Vec<f64>,
    collapse: Vec<f64>,
    leak_share: Vec<f64>,
    /// A hinged door's side, or a burst's: 1, -1, 0.
    toward: Vec<i32>,
    /// OpeningKind::Burst: gives way toward that side only.
    bursts: Vec<bool>,
    first: Vec<i32>,
    second: Vec<i32>,
    structure: Arc<ShipStructure>,
    damage: Arc<HitDamage>,
    /// A test puts another air here, as the Godot game's do.
    air: Shared<SinkAir>,
    /// At across_state, the state last asked of.
    across: Vec<f64>,
    across_state: Option<FloodState>,
    funnels: Shared<FunnelStays>,
    power: Shared<ShipPower>,
    girder: Option<HullGirder>,
    /// SeaPhysics.pressure.
    pressed: bool,
    strain_share: f64,
}

impl SinkFailures {
    /// The bake's millimetre (SinkBake.REACHED), so a step landed there fails it.
    pub const REACHED: f64 = 1e-3;

    /// FloodState.Opened's value for given way.
    pub const GAVE_WAY: f64 = 1.0;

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
            bursts: Vec::new(),
            pressed: sea.pressure,
            strain_share: sea.strain_share,
            first: Vec::new(),
            second: Vec::new(),
            funnels: Shared::new(FunnelStays::new(structure.clone(), sea.clone())),
            power: Shared::new(ShipPower::new(structure.clone(), sea)),
            structure,
            damage,
            air,
            across: Vec::new(),
            across_state: None,
            girder,
        }
    }

    /// As the Godot tests set `_air` (FalseHeadTests' Squeeze reaches the private field by name).
    pub fn put_air(&mut self, air: Shared<SinkAir>) {
        self.air = air;
    }

    /// A door she shuts at the hit is not here: it is among her openings already (Watch).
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

    /// One per pair of cells a watertight wall parts, where their faces meet on it.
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

    /// `index` is the stepper's; heads are lowered in a wall the hit weakened.
    pub fn watch(&mut self, index: i32, opening: &ShipOpening, sides: Vec2i, shut_time: f64) {
        let kept = Self::kept_share(&self.structure, &self.damage, opening);
        self.index.push(index);
        self.first.push(sides.x);
        self.second.push(sides.y);
        self.shut_time.push(shut_time);
        let burst = opening.kind == OpeningKind::Burst;
        let (leak, collapse) = if burst && !self.pressed {
            (0.0, 0.0)
        } else {
            (opening.leak_head, opening.collapse_head * kept)
        };
        self.bursts.push(burst);
        self.leak.push(if collapse > 0.0 {
            SimMath::min(leak, collapse)
        } else {
            leak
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

    pub fn watches(&self, index: i32) -> bool {
        self.index.contains(&index)
    }

    pub fn start(&mut self, state: &mut FloodState) {
        self.funnels.borrow().start(state);
        self.power.borrow().start(state);
        self.measure(state);
    }

    /// Only for kept states: it moves nothing, so a step tried and not kept never pays for it.
    pub fn measure(&mut self, state: &mut FloodState) {
        if let Some(girder) = &mut self.girder {
            girder.measure(state);
        }
    }

    /// Pumps first, then fails what the next state's heads and attitude brought to a threshold.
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

    /// Under 0 past a threshold, so the bake lands a step where each is first passed; no lamps.
    pub fn gaps(&mut self, state: &FloodState, stepper: &SinkStepper) -> Vec<f64> {
        let mut found = vec![0.0; self.gap_count() as usize];
        self.gaps_into(state, stepper, &mut found, 0);
        found
    }

    pub fn gap_count(&self) -> i32 {
        (self.index.len() * 2) as i32
            + self.funnels.borrow().fittings().len() as i32
            + ShipPower::GAP_COUNT
    }

    /// What the bake asks at every step, after a piece's own (BakePiece.GapsOf).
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

    pub fn funnels(&self) -> Shared<FunnelStays> {
        self.funnels.clone()
    }

    pub fn power(&self) -> Shared<ShipPower> {
        self.power.clone()
    }

    pub fn girder(&self) -> Option<&HullGirder> {
        self.girder.as_ref()
    }

    /// The share of its heads an opening keeps: less only in a wall the hit weakened.
    pub fn kept_share(structure: &ShipStructure, damage: &HitDamage, opening: &ShipOpening) -> f64 {
        for wall in &structure.walls {
            if damage.weakened.contains(&wall.name) && Self::in_wall(wall, opening) {
                return damage.weakened_to;
            }
        }

        1.0
    }

    /// Flat across its axis, on its plane, between two of the cells it parts.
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

            // Given way stays so, shut or not: asked first, as the cheaper.
            if next.opened[index] >= Self::GAVE_WAY || self.relieved(next, watched) {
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
                && self.leak[watched] - self.pressing(watched, across) <= Self::REACHED
            {
                next.opened[index] = self.leak_share[watched];
            }
        }
    }

    /// A relieved burst's too: a gap gone infinite within a step would never be landed on.
    fn opening_gaps(&self, heads: &[f64], found: &mut [f64], from: usize) -> usize {
        let mut put = from;
        for watched in 0..self.index.len() {
            let across = self.pressing(watched, heads[watched]);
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

    /// C# caches by ReferenceEquals; here by equality in every field, which that object always is.
    fn heads_across(&mut self, state: &FloodState, stepper: &SinkStepper) -> Vec<f64> {
        if self.across_state.as_ref() == Some(state) {
            return self.across.clone();
        }

        self.across_state = Some(state.clone());
        if self.across.len() != self.index.len() {
            self.across = vec![0.0; self.index.len()];
        }

        // A full cell's head capped at the surface's drive; arrays read once, as this runs often.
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
            if self.pressed {
                // Trapped air presses on it over the water too, as far as the surface drives it.
                let on = |head: f64, lift: f64| {
                    let head = SimMath::min(head, surface);
                    SimMath::max(head, sill) + SimMath::min(lift, surface - head)
                };
                self.across[watched] = on(pushing, air.lift(first, second, heads))
                    - on(pushed, air.lift(second, first, heads));
            } else if pushing > sill || pushed > sill {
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
        if with_flow && self.leak[watched] > 0.0 && !self.bursts[watched] {
            head = self.leak[watched];
        }

        if head <= 0.0 {
            return f64::INFINITY;
        }

        head - self.pressing(watched, across)
    }

    /// What pushes it the way it gives way: either way, but a burst one way only.
    fn pressing(&self, watched: usize, across: f64) -> f64 {
        if self.bursts[watched] {
            across * f64::from(self.toward[watched])
        } else {
            SimMath::abs(across)
        }
    }

    /// Another of its room's bursts has given way: the room is open, and this one holds.
    fn relieved(&self, state: &FloodState, watched: usize) -> bool {
        self.bursts[watched]
            && (0..self.index.len()).any(|other| {
                other != watched
                    && self.bursts[other]
                    && self.first[other] == self.first[watched]
                    && state.opened[self.index[other] as usize] >= Self::GAVE_WAY
            })
    }

    /// Per burst still whole: the stepper's opening, metres of sea on it, and whether it strains.
    pub fn strains(&mut self, state: &FloodState, stepper: &SinkStepper) -> Vec<(i32, f64, bool)> {
        if !self.bursts.contains(&true) {
            return Vec::new();
        }

        let heads = self.heads_across(state, stepper);
        (0..self.index.len())
            .filter(|&watched| self.bursts[watched] && self.collapse[watched] > 0.0)
            .filter(|&watched| !self.relieved(state, watched))
            .map(|watched| {
                let on = self.pressing(watched, heads[watched]);
                let strained = on >= self.collapse[watched] * self.strain_share;
                (self.index[watched], on, strained)
            })
            .collect()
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
