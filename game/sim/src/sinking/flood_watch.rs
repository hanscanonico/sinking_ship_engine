//! It only reads, so a bake watched is the bake unwatched, step for step.

#![expect(
    clippy::needless_range_loop,
    reason = "C#'s loops over parallel arrays, kept as written"
)]

use crate::sim_math::SimMath;
use crate::sim_text::SimText;
use crate::sinking::flood_state::FloodState;
use crate::sinking::shipped_water::ShippedWater;
use crate::sinking::sink_air::SinkAir;
use crate::sinking::sink_stepper::SinkStepper;
use crate::sinking::tilted_box::TiltedBox;
use crate::vec2i::Vec2i;
use indexmap::IndexMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Default)]
pub enum Law {
    #[default]
    Conserved = 0,
    Downhill = 1,
    DownhillCut = 2,
    Capacity = 3,
    Fed = 4,
    Boyle = 5,
    Released = 6,
}

impl Law {
    pub const COUNT: i32 = 7;

    pub fn from_i32(value: i32) -> Option<Law> {
        match value {
            0 => Some(Law::Conserved),
            1 => Some(Law::Downhill),
            2 => Some(Law::DownhillCut),
            3 => Some(Law::Capacity),
            4 => Some(Law::Fed),
            5 => Some(Law::Boyle),
            6 => Some(Law::Released),
            _ => None,
        }
    }
}

#[derive(Clone, Debug)]
struct Breach {
    pub law: Law,
    pub size: f64,
    pub words: String,
}

impl Breach {
    pub fn new(law: Law, size: f64, words: &str) -> Self {
        Breach {
            law,
            size,
            words: words.to_string(),
        }
    }
}

/// A stepper is known by its `enlist` number, a state by its value (`same`).
#[derive(Clone, Debug)]
pub struct FloodWatch {
    /// Set by WatchedStepper: a step SinkStepper.Advance chose, and the cells it let go.
    pub advancing: bool,
    pub released: Vec<i32>,
    /// `passed_on`: flows against the step's start but with its end (DOWNHILL).
    pub steps: i32,
    pub cut_steps: i32,
    pub passed_on: i32,
    /// Flows against both into a side the sweep had drawn down first (DOWNHILL).
    pub swept: i32,
    /// BOYLE's let-offs around pocket_least: squeezed under it, leaked under it, grown past it.
    pub squeezed: i32,
    pub let_go: i32,
    pub floored: i32,
    pub counts: Vec<i32>,
    pub worst: Vec<f64>,
    pub worst_said: Vec<String>,
    pub said: Vec<Vec<String>>,
    /// Per law, by opening, cell or pocket's first cell, in the order first found.
    pub tallies: Vec<Vec<(String, i32)>>,
    /// Per law, in steps tried and not kept (Advance halved, a landing guessed again).
    pub tried: Vec<i32>,
    /// By watch id (C# keys by the stepper itself), in the order first seen.
    pending: IndexMap<i32, Vec<(FloodState, Vec<Breach>)>>,
    last_of: IndexMap<i32, FloodState>,
    enlisted: i32,
    /// Of the step begun (Begun).
    push: Vec<f64>,
    lift: Vec<f64>,
    ceilings: Vec<f64>,
    highest: f64,
    crests: Vec<f64>,
    pockets: Vec<i32>,
    air_after_leak: Vec<f64>,
    boyle: Vec<f64>,
    /// Per pocket by first cell (FloorHides).
    hidden: Vec<f64>,
    marks: Vec<Vec<f64>>,
    least: f64,
    atmosphere: f64,
    /// C# keeps the boxes; only their thin surface over the ceiling is read, true at any attitude.
    in_floor: Vec<u8>,
    full_areas: Vec<f64>,
    /// What C# asks of that stepper later (AtRest) is asked of the one the caller hands in.
    last_stepper: Option<i32>,
    last: Option<FloodState>,
    last_shares: Vec<f64>,
    step_breaches: Vec<Breach>,
    near: Vec<u8>,
    step_slip: f64,
}

impl Default for FloodWatch {
    fn default() -> Self {
        Self::new()
    }
}

impl FloodWatch {
    pub fn enlist(&mut self) -> i32 {
        self.enlisted += 1;
        self.enlisted - 1
    }

    /// Share of a cell's capacity (a pocket's air) under which a breach is rounding.
    pub const TOLERANCE: f64 = 1e-6;

    /// m³ an opening may pass under which its way is not judged.
    pub const SLIGHT: f64 = 1e-9;

    /// Breaches of each law kept word for word.
    pub const KEPT_COUNT: i32 = 8;

    pub const NAMES: &'static [&str] = &[
        "conserved",
        "downhill",
        "downhill_cut",
        "capacity",
        "fed",
        "boyle",
        "released",
    ];

    pub fn new() -> Self {
        let laws = Self::NAMES.len();
        FloodWatch {
            advancing: false,
            released: Vec::new(),
            steps: 0,
            cut_steps: 0,
            passed_on: 0,
            swept: 0,
            squeezed: 0,
            let_go: 0,
            floored: 0,
            counts: vec![0; laws],
            worst: vec![0.0; laws],
            worst_said: vec![String::new(); laws],
            said: vec![Vec::new(); laws],
            tallies: vec![Vec::new(); laws],
            tried: vec![0; laws],
            pending: IndexMap::new(),
            last_of: IndexMap::new(),
            enlisted: 0,
            push: Vec::new(),
            lift: Vec::new(),
            ceilings: Vec::new(),
            highest: f64::NEG_INFINITY,
            crests: Vec::new(),
            pockets: Vec::new(),
            air_after_leak: Vec::new(),
            boyle: Vec::new(),
            hidden: Vec::new(),
            marks: Vec::new(),
            least: 0.0,
            atmosphere: 0.0,
            in_floor: Vec::new(),
            full_areas: Vec::new(),
            last_stepper: None,
            last: None,
            last_shares: Vec::new(),
            step_breaches: Vec::new(),
            near: Vec::new(),
            step_slip: 0.0,
        }
    }

    /// After the stepper has turned to the state, begun its air and shipped its wells.
    pub fn begun(
        &mut self,
        stepper: &SinkStepper,
        air: &mut SinkAir,
        shipped: &ShippedWater,
        in_floor: &[u8],
        boxes: &[TiltedBox],
        state: &FloodState,
    ) {
        self.marks.clear();
        self.least = air.least();
        self.atmosphere = air.atmosphere();
        self.settle(stepper.watch_id(), state);
        self.in_floor.clear();
        self.in_floor.extend_from_slice(in_floor);
        self.full_areas.clear();
        self.full_areas
            .extend(boxes.iter().map(|held_box| held_box.full_area()));
        let count = stepper.opening_names().len();
        let holding = air.holding().to_vec();
        if self.push.len() != count * 2 {
            self.push = vec![0.0; count * 2];
            self.lift = vec![0.0; count * 2];
        }

        self.highest = state.sea;
        for index in 0..count {
            let sides = stepper.opening_sides(index as i32);
            for side in 0..2 {
                let cell = if side == 0 { sides.x } else { sides.y };
                let other = if side == 0 { sides.y } else { sides.x };
                let mut push = state.sea;
                let mut lift = 0.0;
                if cell != SinkStepper::OUTSIDE {
                    push = state.heads[cell as usize];
                    if holding[cell as usize] == 1 {
                        lift = air.lift(cell, other, &state.heads);
                    }
                }

                self.push[(index * 2) + side] = push + lift;
                self.lift[(index * 2) + side] = lift;
                self.highest = SimMath::max(self.highest, push);
            }
        }

        if self.crests.len() != state.heads.len() {
            self.crests = vec![0.0; state.heads.len()];
        }

        for cell in 0..state.heads.len() {
            self.crests[cell] = shipped.highest(cell as i32);
            self.highest = SimMath::max(
                self.highest,
                SimMath::max(state.heads[cell], self.crests[cell]),
            );
        }

        self.ceilings = stepper.ceilings().to_vec();
        self.pockets = air.pocket_of().to_vec();
        self.air_after_leak = air.pocket_air().to_vec();
        self.boyle = self.pocket_air(stepper, state, &state.air, false);
        self.hidden = self.floor_hides(stepper, state);
    }

    /// Called before the wells take the sea's water, after, and before her pumps lift theirs.
    pub fn mark(&mut self, water: &[f64]) {
        self.marks.push(water.to_vec());
    }

    pub fn stepped(
        &mut self,
        stepper: &SinkStepper,
        state: &FloodState,
        next: &FloodState,
        seconds: f64,
        held: &[i32],
        shares: &[f64],
    ) {
        self.steps += 1;
        if !self.advancing {
            self.cut_steps += 1;
        }

        let id = stepper.watch_id();
        self.last_stepper = Some(id);
        self.last = Some(next.clone());
        self.last_shares = shares.to_vec();
        self.last_of.insert(id, next.clone());
        self.step_breaches = Vec::new();
        let where_ = format!(
            "{} s (+{}{})",
            Self::fixed(state.seconds, 3),
            Self::fixed(seconds, 3),
            if self.advancing { "" } else { ", cut" }
        );
        let cells = next.water.len();
        let capacity = stepper.capacities();
        self.near_held(stepper, held, shares, cells);
        let mut shipped = vec![0.0; cells];
        let mut pumped = vec![0.0; cells];
        for cell in 0..cells {
            shipped[cell] = self.marks[1][cell] - self.marks[0][cell];
            pumped[cell] = self.marks[2][cell] - next.water[cell];
        }

        let mut into = vec![0.0; cells];
        for index in 0..next.moved.len() {
            let sides = stepper.opening_sides(index as i32);
            if sides.x != SinkStepper::OUTSIDE {
                into[sides.x as usize] -= next.moved[index];
            }

            if sides.y != SinkStepper::OUTSIDE {
                into[sides.y as usize] += next.moved[index];
            }
        }

        let fed = self.downhill(stepper, next, held, &shipped, shares, &where_);
        let mut total = 0.0;
        let mut total_capacity = 0.0;
        for cell in 0..cells {
            let named = stepper.cell_name(cell as i32);
            let is_held = held.contains(&(cell as i32));
            let expected = state.water[cell] + into[cell] + shipped[cell] - pumped[cell];
            let off = SimMath::abs(next.water[cell] - expected);
            let room = Self::TOLERANCE * capacity[cell];
            if off > room {
                self.add_breach(
                    Law::Conserved,
                    off / capacity[cell],
                    &format!(
                        "{where_}: {named} off by {} m3 ({} of its {} m3; held {})",
                        SimText::num(off),
                        SimText::num(off / capacity[cell]),
                        SimText::num(capacity[cell]),
                        Self::flag(is_held)
                    ),
                );
            }

            total += next.water[cell] - state.water[cell];
            total_capacity += capacity[cell];
            let ceiling = SimMath::min(self.ceilings[cell], stepper.ceiling_of(cell as i32));
            let full_area = self.full_areas[cell];
            let most = capacity[cell] + (full_area * SimMath::max(self.highest - ceiling, 0.0));
            let slip = if self.near[cell] == 1 {
                self.step_slip
            } else {
                room
            };
            if next.water[cell] > most + slip || next.water[cell] < -slip {
                let past = if next.water[cell] > most {
                    next.water[cell] - most
                } else {
                    next.water[cell]
                };
                self.add_breach(
                    Law::Capacity,
                    SimMath::abs(past) / capacity[cell],
                    &format!(
                        "{where_}: {named} holds {} m3 of {} ({} past; held {})",
                        SimText::num(next.water[cell]),
                        SimText::num(capacity[cell]),
                        SimText::num(past),
                        Self::flag(is_held)
                    ),
                );
            }

            let rise = next.water[cell] - state.water[cell];
            if rise > slip && fed[cell] == 0 && shipped[cell] <= 0.0 {
                self.add_breach(
                    Law::Fed,
                    rise / capacity[cell],
                    &format!(
                        "{where_}: {named} rose {} m3 with nothing higher feeding it (held {})",
                        SimText::num(rise),
                        Self::flag(is_held)
                    ),
                );
            }
        }

        let account = next.sea_given - state.sea_given;
        if SimMath::abs(total - account) > Self::TOLERANCE * total_capacity {
            self.add_breach(
                Law::Conserved,
                SimMath::abs(total - account) / total_capacity,
                &format!(
                    "{where_}: her water moved {} m3, the sea's account {}",
                    SimText::num(total),
                    SimText::num(account)
                ),
            );
        }

        let after = self.pocket_air(stepper, next, &next.air, true);
        for first in 0..after.len() {
            if self.pockets.len() <= first
                || self.pockets[first] != first as i32
                || self.boyle[first] <= 0.0
            {
                continue;
            }

            let leaked = self.boyle_before(state, first as i32) - self.air_after_leak[first];
            let allowed = self.boyle[first] - leaked;
            let mut gain = after[first] - allowed;
            if gain < 0.0 && self.freed(next, first as i32) {
                continue;
            }

            if gain < 0.0 && self.is_squeezed(stepper, next, first as i32) {
                self.squeezed += 1;
                continue;
            }

            if gain < 0.0 && self.held_after(next, first as i32) <= self.least {
                // SinkAir counts a pocket under pocket_least gone: the model's floor, not air lost.
                self.let_go += 1;
                continue;
            }

            if gain > 0.0 && self.hidden[first] > 0.0 {
                // Air the floor's push left unread, read again as its room grows: held, not made.
                let read_again = SimMath::min(gain, self.hidden[first]);
                gain -= read_again;
                if read_again > Self::TOLERANCE * SimMath::max(self.boyle[first], 1.0) {
                    self.floored += 1;
                }
            }

            if SimMath::abs(gain) > Self::TOLERANCE * SimMath::max(self.boyle[first], 1.0) {
                self.add_breach(
                    Law::Boyle,
                    SimMath::abs(gain) / SimMath::max(self.boyle[first], 1.0),
                    &format!(
                        "{where_}: {}'s pocket gained {} m3 of free air beyond its leak ({}, leak {}, to {})",
                        stepper.cell_name(first as i32),
                        SimText::num(gain),
                        SimText::num(self.boyle[first]),
                        SimText::num(leaked),
                        SimText::num(after[first])
                    ),
                );
            }
        }

        // C# never finds the same state object twice, so every step is an entry.
        let breaches = std::mem::take(&mut self.step_breaches);
        self.pending
            .entry(id)
            .or_default()
            .push((next.clone(), breaches));
    }

    /// Downhill: its side, or what fed it in the step, stood over the other at start or end.
    fn downhill(
        &mut self,
        stepper: &SinkStepper,
        next: &FloodState,
        held: &[i32],
        shipped: &[f64],
        shares: &[f64],
        where_: &str,
    ) -> Vec<u8> {
        let cells = next.water.len();
        let count = next.moved.len();
        let outside = SinkStepper::OUTSIDE;
        let side_head = |side: i32| -> f64 {
            if side == outside {
                next.sea
            } else {
                next.heads[side as usize]
            }
        };

        // Per opening: from and to, each side's push at the start and the end.
        let mut ends = vec![0.0; count * 4];
        let end_push = self.end_pushes(stepper, next);
        for index in 0..count {
            let amount = next.moved[index];
            if SimMath::abs(amount) <= Self::SLIGHT {
                continue;
            }

            let forward = amount > 0.0;
            let sides = stepper.opening_sides(index as i32);
            let from_side = if forward { sides.x } else { sides.y };
            let to_side = if forward { sides.y } else { sides.x };
            let at = index * 4;
            ends[at] = if forward {
                self.push[index * 2]
            } else {
                self.push[(index * 2) + 1]
            };
            ends[at + 1] = if forward {
                self.push[(index * 2) + 1]
            } else {
                self.push[index * 2]
            };
            ends[at + 2] = side_head(from_side);
            ends[at + 3] = side_head(to_side);

            // At the step's end too a pocket lifts its water's push, as at its start.
            ends[at + 2] += self.end_lift(&end_push, from_side, to_side);
            ends[at + 3] += self.end_lift(&end_push, to_side, from_side);
            if self.in_floor[index] == 1 {
                // Over the hole — its second side — water stands no lower than the hole.
                let sill = stepper.sill_of(index as i32);
                let over = at + usize::from(forward);
                ends[over] = SimMath::max(ends[over], sill);
                ends[over + 2] = SimMath::max(ends[over + 2], sill);
            }
        }

        // How high what feeds each cell stood: a wave over its edges, every downhill flow in.
        let mut feeds = vec![f64::NEG_INFINITY; cells];
        for cell in 0..cells {
            if shipped[cell] > 0.0 {
                feeds[cell] = self.crests[cell];
            }
        }

        let mut gave = vec![0.0; cells];
        for index in 0..count {
            let amount = next.moved[index];
            let sides = stepper.opening_sides(index as i32);
            let giver = if amount > 0.0 { sides.x } else { sides.y };
            if giver != outside {
                gave[giver as usize] += SimMath::abs(amount);
            }
        }

        let mut downhill = vec![0u8; count];
        let mut changed = true;
        while changed {
            changed = false;
            for index in 0..count {
                let amount = next.moved[index];
                if SimMath::abs(amount) <= Self::SLIGHT || downhill[index] == 1 {
                    continue;
                }

                let sides = stepper.opening_sides(index as i32);
                if SimMath::abs(amount) <= self.slip(sides) {
                    continue;
                }

                let from_side = if amount > 0.0 { sides.x } else { sides.y };
                let to_side = if amount > 0.0 { sides.y } else { sides.x };
                let at = index * 4;
                let mut source = SimMath::max(ends[at], ends[at + 2]);
                if from_side != outside {
                    source = SimMath::max(source, feeds[from_side as usize]);
                }

                if ends[at] <= ends[at + 1]
                    && ends[at + 2] <= ends[at + 3]
                    && source <= SimMath::min(ends[at + 1], ends[at + 3])
                {
                    continue;
                }

                downhill[index] = 1;
                changed = true;
                if to_side != outside {
                    feeds[to_side as usize] = SimMath::max(feeds[to_side as usize], source);
                }
            }
        }

        let mut fed = vec![0u8; cells];
        for cell in 0..cells {
            fed[cell] = u8::from(shipped[cell] > 0.0);
        }

        for index in 0..count {
            let amount = next.moved[index];
            if SimMath::abs(amount) <= Self::SLIGHT {
                continue;
            }

            let forward = amount > 0.0;
            let sides = stepper.opening_sides(index as i32);
            let from_side = if forward { sides.x } else { sides.y };
            let to_side = if forward { sides.y } else { sides.x };
            let at = index * 4;
            let from_push = ends[at];
            let to_push = ends[at + 1];
            if SimMath::abs(amount) <= self.slip(sides) {
                // Not judged, and not a breach of FED where it feeds a cell.
                if to_side != outside {
                    fed[to_side as usize] = 1;
                }

                continue;
            }

            if downhill[index] == 1 {
                if to_side != outside {
                    fed[to_side as usize] = 1;
                }

                if from_push <= to_push {
                    self.passed_on += 1;
                }

                continue;
            }

            if to_side != outside
                && gave[to_side as usize] - SimMath::abs(amount) >= SimMath::abs(amount)
            {
                // The sweep's order: that side gave more away elsewhere, standing lower after.
                fed[to_side as usize] = 1;
                self.swept += 1;
                continue;
            }

            let words = format!(
                "{where_}: {} passed {} m3 from {} to {}, up {} m (share {}; {})",
                stepper.opening_names()[index],
                SimText::num(SimMath::abs(amount)),
                Self::side_name(stepper, from_side),
                Self::side_name(stepper, to_side),
                SimText::num(to_push - from_push),
                SimText::num(if index < shares.len() {
                    shares[index]
                } else {
                    -1.0
                }),
                self.sides_said(index, from_side, to_side, forward, next, held)
            );
            let law = if self.advancing {
                Law::Downhill
            } else {
                Law::DownhillCut
            };
            self.add_breach(law, to_push - from_push, &words);
            if self.released.contains(&from_side) || self.released.contains(&to_side) {
                self.add_breach(Law::Released, to_push - from_push, &words);
            }
        }

        fed
    }

    /// SinkAir's push; 0 for a cell in no pocket, freed, or in one whose air is under pocket_least.
    fn end_pushes(&self, stepper: &SinkStepper, next: &FloodState) -> Vec<f64> {
        let cells = next.water.len();
        let mut found = vec![0.0; cells];
        let capacity = stepper.capacities();
        let mut held = vec![0.0; cells];
        let mut room = vec![0.0; cells];
        let reach = cells.min(self.pockets.len());
        for cell in 0..reach {
            let first = self.pockets[cell];
            if first == -1 || next.air[cell] < 0.0 {
                continue;
            }

            held[first as usize] += next.air[cell];
            room[first as usize] += SimMath::max(
                capacity[cell] - stepper.volume_at(cell as i32, next.heads[cell]),
                0.0,
            );
        }

        for cell in 0..reach {
            let first = self.pockets[cell];
            if first == -1 || next.air[cell] < 0.0 || held[first as usize] <= self.least {
                continue;
            }

            let first = first as usize;
            found[cell] =
                self.atmosphere * ((held[first] / SimMath::max(room[first], self.least)) - 1.0);
        }

        found
    }

    /// None toward a cell of its own pocket, nor for the sea.
    fn end_lift(&self, end_push: &[f64], side: i32, other: i32) -> f64 {
        if side == SinkStepper::OUTSIDE
            || side as usize >= self.pockets.len()
            || self.pockets[side as usize] == -1
        {
            return 0.0;
        }

        if other != SinkStepper::OUTSIDE
            && self.pockets[other as usize] == self.pockets[side as usize]
        {
            return 0.0;
        }

        end_push[side as usize]
    }

    /// The step's slip where a side is held or beside a held cell, else Slight.
    fn slip(&self, sides: Vec2i) -> f64 {
        if sides.x != SinkStepper::OUTSIDE && self.near[sides.x as usize] == 1 {
            return SimMath::max(self.step_slip, Self::SLIGHT);
        }

        if sides.y != SinkStepper::OUTSIDE && self.near[sides.y as usize] == 1 {
            return SimMath::max(self.step_slip, Self::SLIGHT);
        }

        Self::SLIGHT
    }

    /// Held cells move water within SinkStepper.SurplusTolerance each: the solve's slip, not judged.
    fn near_held(&mut self, stepper: &SinkStepper, held: &[i32], shares: &[f64], cells: usize) {
        if self.near.len() != cells {
            self.near = vec![0; cells];
        }

        self.near.fill(0);
        self.step_slip = SinkStepper::SURPLUS_TOLERANCE * held.len() as f64;
        for &cell in held {
            self.near[cell as usize] = 1;
        }

        for (index, &share) in shares.iter().enumerate() {
            let sides = stepper.opening_sides(index as i32);
            if share <= 0.0 || sides.x == SinkStepper::OUTSIDE || sides.y == SinkStepper::OUTSIDE {
                continue;
            }

            if held.contains(&sides.x) || held.contains(&sides.y) {
                self.near[sides.x as usize] = 1;
                self.near[sides.y as usize] = 1;
            }
        }
    }

    pub fn report(&mut self, prefix: &str) -> Vec<String> {
        self.close();
        let mut lines = vec![format!(
            "{prefix} steps: {} ({} cut), {} flows passed on down a chain, {} into a side swept lower, {} pockets squeezed, {} let go, {} read past their floor",
            self.steps,
            self.cut_steps,
            self.passed_on,
            self.swept,
            self.squeezed,
            self.let_go,
            self.floored
        )];
        for law in 0..Self::NAMES.len() {
            let also = if self.tried[law] > 0 {
                format!("; {} in steps tried and not kept", self.tried[law])
            } else {
                String::new()
            };
            if self.counts[law] == 0 {
                lines.push(format!("{prefix} {}: ok{also}", Self::NAMES[law]));
                continue;
            }

            lines.push(format!(
                "{prefix} {}: {} breaches{also}, worst {} at {}",
                Self::NAMES[law],
                self.counts[law],
                SimText::num(self.worst[law]),
                self.worst_said[law]
            ));
        }

        lines
    }

    /// Each cell not joined to the sea, air free, within `keep` m of it after the last step.
    pub fn at_rest(&self, stepper: &SinkStepper, keep: f64) -> Vec<String> {
        let mut lines = Vec::new();
        let (Some(state), Some(_)) = (&self.last, self.last_stepper) else {
            return lines;
        };

        let cells = state.water.len();
        let mut reached = vec![0u8; cells];
        let mut found: Vec<i32> = Vec::new();
        let mut changed = true;
        while changed {
            changed = false;
            for index in 0..state.moved.len() {
                if self.last_shares[index] <= 0.0 {
                    continue;
                }

                let sides = stepper.opening_sides(index as i32);
                let sill = stepper.sill_of(index as i32);
                for side in 0..2 {
                    let from = if side == 0 { sides.x } else { sides.y };
                    let to = if side == 0 { sides.y } else { sides.x };
                    if to == SinkStepper::OUTSIDE
                        || reached[to as usize] == 1
                        || state.air[to as usize] >= 0.0
                    {
                        continue;
                    }

                    if from != SinkStepper::OUTSIDE && reached[from as usize] == 0 {
                        continue;
                    }

                    if state.sea <= sill || stepper.floor_of(to) >= state.sea {
                        continue;
                    }

                    reached[to as usize] = 1;
                    found.push(to);
                    changed = true;
                }
            }
        }

        let mut off: Vec<String> = Vec::new();
        let mut worst_off: f64 = 0.0;
        for &cell in &found {
            let apart = state.heads[cell as usize] - state.sea;
            if SimMath::abs(apart) > keep {
                worst_off = SimMath::max(worst_off, SimMath::abs(apart));
                off.push(format!(
                    "{} {}{} m",
                    stepper.cell_name(cell),
                    if apart >= 0.0 { "+" } else { "" },
                    Self::fixed(apart, 3)
                ));
            }
        }

        if off.is_empty() {
            lines.push(format!(
                "at_rest: ok ({} cells open to the sea)",
                found.len()
            ));
        } else {
            lines.push(format!(
                "at_rest: {} of {} cells open to the sea stand off it, worst {} m: {}",
                off.len(),
                found.len(),
                Self::fixed(worst_off, 3),
                off[..off.len().min(12)].join(", ")
            ));
        }

        lines
    }

    /// For a caller to hand that stepper to `at_rest`.
    pub fn last_stepper(&self) -> Option<i32> {
        self.last_stepper
    }

    /// The first KeptCount and the worst.
    pub fn breaches(&mut self, law: Law) -> Vec<String> {
        self.close();
        let at = law as usize;
        let mut found = self.said[at].clone();
        if self.counts[at] > Self::KEPT_COUNT {
            found.push(format!("worst: {}", self.worst_said[at]));
        }

        if self.counts[at] > 0 {
            let by: Vec<String> = self.tallies[at]
                .iter()
                .map(|(subject, count)| format!("{subject} {count}"))
                .collect();
            found.push(format!("by: {}", by.join(", ")));
        }

        found
    }

    fn add_breach(&mut self, law: Law, size: f64, words: &str) {
        self.step_breaches.push(Breach::new(law, size, words));
    }

    /// The step that came to `state` is kept (the last equal; C#: the very object), others tried.
    fn settle(&mut self, stepper: i32, state: &FloodState) {
        let Some(steps_found) = self.pending.shift_remove(&stepper) else {
            return;
        };

        let kept = steps_found
            .iter()
            .rposition(|(came_to, _)| Self::same(came_to, state));
        for (at, (_, breaches)) in steps_found.into_iter().enumerate() {
            for found in breaches {
                if Some(at) == kept {
                    self.count(found.law, found.size, &found.words);
                } else {
                    self.tried[found.law as usize] += 1;
                }
            }
        }
    }

    /// By bits (NaN equals itself), but for next_step, above and bending, set after watching.
    fn same(came_to: &FloodState, state: &FloodState) -> bool {
        fn bits(a: f64, b: f64) -> bool {
            a.to_bits() == b.to_bits()
        }

        fn all(a: &[f64], b: &[f64]) -> bool {
            a.len() == b.len() && a.iter().zip(b).all(|(x, y)| bits(*x, *y))
        }

        bits(came_to.seconds, state.seconds)
            && came_to.steps == state.steps
            && all(&came_to.water, &state.water)
            && all(&came_to.heads, &state.heads)
            && all(&came_to.air, &state.air)
            && bits(came_to.sea, state.sea)
            && all(&came_to.rotation, &state.rotation)
            && bits(came_to.heave_rate, state.heave_rate)
            && bits(came_to.pitch_rate, state.pitch_rate)
            && bits(came_to.roll_rate, state.roll_rate)
            && bits(came_to.roll_stiffness, state.roll_stiffness)
            && bits(came_to.sea_given, state.sea_given)
            && all(&came_to.moved, &state.moved)
            && all(&came_to.opened, &state.opened)
            && came_to.fallen == state.fallen
            && came_to.power == state.power
            && came_to.drowned == state.drowned
            && bits(came_to.battery, state.battery)
            && came_to.shorted == state.shorted
            && came_to.lit == state.lit
    }

    pub fn close(&mut self) {
        let steppers: Vec<i32> = self.pending.keys().copied().collect();
        for stepper in steppers {
            let last = self.last_of[&stepper].clone();
            self.settle(stepper, &last);
        }
    }

    fn count(&mut self, law: Law, size: f64, words: &str) {
        let at = law as usize;
        self.counts[at] += 1;
        let subject = Self::slice(&Self::slice(words, ": ", 1), " ", 0);
        let tallies = &mut self.tallies[at];
        match tallies.iter().position(|(key, _)| *key == subject) {
            None => tallies.push((subject, 1)),
            Some(tallied) => tallies[tallied].1 += 1,
        }

        if (self.said[at].len() as i32) < Self::KEPT_COUNT {
            self.said[at].push(words.to_string());
        }

        if size > self.worst[at] {
            self.worst[at] = size;
            self.worst_said[at] = words.to_string();
        }
    }

    fn sides_said(
        &self,
        index: usize,
        from: i32,
        to: i32,
        forward: bool,
        next: &FloodState,
        held: &[i32],
    ) -> String {
        let mut words = Vec::new();
        for at in 0..2 {
            let side = if at == 0 { from } else { to };
            let slot = (index * 2) + if forward == (at == 0) { 0 } else { 1 };
            let lift = self.lift[slot];
            let end = if side == SinkStepper::OUTSIDE {
                next.sea
            } else {
                next.heads[side as usize]
            };
            words.push(format!(
                "{}+{} then {}{}",
                Self::fixed(self.push[slot] - lift, 4),
                Self::fixed(lift, 4),
                Self::fixed(end, 4),
                if held.contains(&side) { " held" } else { "" }
            ));
        }

        words.join(" -> ")
    }

    fn side_name(stepper: &SinkStepper, side: i32) -> String {
        if side == SinkStepper::OUTSIDE {
            "the sea".to_string()
        } else {
            stepper.cell_name(side)
        }
    }

    /// By first cell: free air as Boyle's law reads the heads' push (SinkAir).
    fn pocket_air(
        &self,
        stepper: &SinkStepper,
        state: &FloodState,
        air: &[f64],
        ended: bool,
    ) -> Vec<f64> {
        let mut found = vec![0.0; self.pockets.len()];
        let capacity = stepper.capacities();
        for first in 0..self.pockets.len() {
            if self.pockets[first] != first as i32 {
                continue;
            }

            let mut held = 0.0;
            let mut by_heads = 0.0;
            let mut by_water = 0.0;
            for cell in 0..self.pockets.len() {
                if self.pockets[cell] != first as i32 || (ended && air[cell] < 0.0) {
                    continue;
                }

                held += air[cell];
                by_heads += SimMath::max(
                    capacity[cell] - stepper.volume_at(cell as i32, state.heads[cell]),
                    0.0,
                );
                by_water += SimMath::max(capacity[cell] - state.water[cell], 0.0);
            }

            if held <= self.least {
                continue;
            }

            found[first] = held * by_water / SimMath::max(by_heads, self.least);
        }

        found
    }

    /// SinkAir works a push out at no less room than pocket_least, so less room hides air.
    fn floor_hides(&self, stepper: &SinkStepper, state: &FloodState) -> Vec<f64> {
        let mut found = vec![0.0; self.pockets.len()];
        let capacity = stepper.capacities();
        for first in 0..self.pockets.len() {
            if self.pockets[first] != first as i32 || self.boyle[first] <= 0.0 {
                continue;
            }

            let mut held = 0.0;
            let mut by_heads = 0.0;
            for cell in 0..self.pockets.len() {
                if self.pockets[cell] == first as i32 {
                    held += state.air[cell];
                    by_heads += SimMath::max(
                        capacity[cell] - stepper.volume_at(cell as i32, state.heads[cell]),
                        0.0,
                    );
                }
            }

            if by_heads < self.least {
                found[first] = SimMath::max(held - self.boyle[first], 0.0);
            }
        }

        found
    }

    fn held_after(&self, next: &FloodState, first: i32) -> f64 {
        let mut held = 0.0;
        for cell in 0..self.pockets.len() {
            if self.pockets[cell] == first && next.air[cell] >= 0.0 {
                held += next.air[cell];
            }
        }

        held
    }

    /// A freed cell's share of the air is let out, not lost.
    fn freed(&self, next: &FloodState, first: i32) -> bool {
        (0..self.pockets.len()).any(|cell| self.pockets[cell] == first && next.air[cell] < 0.0)
    }

    /// SinkAir.Settle lets go the air of a pocket squeezed into pocket_least or less.
    fn is_squeezed(&self, stepper: &SinkStepper, next: &FloodState, first: i32) -> bool {
        let capacity = stepper.capacities();
        let mut room = 0.0;
        for cell in 0..self.pockets.len() {
            if self.pockets[cell] == first {
                room += SimMath::max(capacity[cell] - next.water[cell], 0.0);
            }
        }

        room <= self.least
    }

    fn boyle_before(&self, state: &FloodState, first: i32) -> f64 {
        let mut held = 0.0;
        for cell in 0..self.pockets.len() {
            if self.pockets[cell] == first {
                held += state.air[cell];
            }
        }

        held
    }

    /// GDScript's %.3f.
    fn fixed(value: f64, digits: u32) -> String {
        SimText::fixed(value, digits)
    }

    /// GDScript's %s.
    fn flag(value: bool) -> &'static str {
        if value {
            "true"
        } else {
            "false"
        }
    }

    /// Godot's get_slice.
    fn slice(text: &str, divider: &str, index: usize) -> String {
        text.split(divider).nth(index).unwrap_or("").to_string()
    }
}
