//! The flooding's invariants (§5b.1, #619), checked at every step a WatchedStepper takes: it
//! reads each step, never moves water, so a bake watched is the bake unwatched, step for step.
//! Each breach is counted per invariant, with the worst and where it stood, for a test to
//! assert and a probe to print — a step's once a step begins from where it came to, its own
//! otherwise counted as tried and not kept (Tried): CONSERVED — each cell's change is what
//! passed its openings (FloodState.Moved, signed from an opening's first side to its second),
//! what came over its edges (ShippedWater) and what its pumps lifted out, and her water adds up
//! to the sea's account, to Tolerance of the cell's capacity (of all of them, for her total);
//! DOWNHILL — every opening that moved water moved it from the side whose push stood higher at
//! the step's start: its head, a held pocket's pressure counted (SinkAir.Lift), the sea's for
//! the sea, water over a hole in a floor standing no lower than the hole — or at its end, its
//! head then: a step passes water on down a chain, the sweep's heads following and a held
//! cell's solved for the step's end, so a side the step fills from higher up passes on what
//! rises over the other within it (PassedOn counts those); and the openings are swept in turn,
//! so a side that gave more away through others in the step may stand lower than its neighbour
//! for the ones after (Swept counts those). The breaches of a step a bake took outside
//! SinkStepper.Advance, cut to land on a level or to keep pace with another piece, are counted
//! apart (DOWNHILL_CUT); and every breach of either through an opening of a cell held stiff
//! whose solve together did not close, let go to the sweep (SinkStepper.Release), is counted
//! again (RELEASED, #632); CAPACITY — no cell holds more than its box and the thin surface over
//! its ceiling up to the highest push about at the step's start (full_surface), nor less than
//! nothing; FED — a cell's water rises only where something higher feeds it — an opening from a
//! side standing over it, at the step's start or its end, as DOWNHILL reads them — or a wave
//! over its edges; BOYLE — a pocket's air, as the pressure its cells' heads give it (SinkAir)
//! times the room their water leaves it, at the atmosphere's pressure, falls only by its leak:
//! it neither gains nor, while all its cells stay trapped, loses more — but a pocket its cells
//! leave no more room than pocket_least, which SinkAir works out at that room at least and lets
//! go once under it, the model's floor (Squeezed counts those); one whose air leaks under
//! pocket_least, which SinkAir counts gone (LetGo); and one whose room grows past pocket_least
//! from under it, its air read again past what the floor's push left unread (Floored). Only the
//! steps a stepper takes are checked: a bake's carrying water into the pieces she breaks into
//! is not a step.
//!
//! Ported from the C# `Sinking/FloodWatch.cs`.

#![allow(clippy::needless_range_loop)] // C#'s loops over parallel arrays, kept as written

use crate::sim_math::SimMath;
use crate::sim_text::SimText;
use crate::sinking::flood_state::FloodState;
use crate::sinking::shipped_water::ShippedWater;
use crate::sinking::sink_air::SinkAir;
use crate::sinking::sink_stepper::SinkStepper;
use crate::sinking::tilted_box::TiltedBox;
use crate::vec2i::Vec2i;
use indexmap::IndexMap;

/// C# `FloodWatch.Law`.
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
    /// How many values it has (C#'s `...Count` beside an enum).
    pub const COUNT: i32 = 7;

    /// The value of a number, as C#'s cast from `int` (a loader's `ReadEnum`, a snapshot's field).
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

/// One breach a step found: its law, its size and its words.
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

/// The flooding's invariants (§5b.1, #619), checked at every step a WatchedStepper takes: it reads each step, never moves water, so a bake watched is the bake unwatched, step for step. Each breach is counted per invariant, with the worst and where it stood, for a test to assert and a probe to print — a step's once a step begins from where it came to, its own otherwise counted as tried and not kept (Tried). See the module's words for each law.
///
/// C# keys what it saw of each stepper by the stepper itself and finds the state a step
/// came to by reference; here a stepper is known by the number the watch gave it (`enlist`,
/// `SinkStepper::watch_id`) and a state by its value: of the steps since a stepper last
/// began one, the last that came to a state equal to the one it begins from is the one kept —
/// equal but for `next_step`, `above` and her bending, which the stepper's Advance and the bake
/// set on the very object C# watched after its step was watched (`same`).
#[derive(Clone, Debug)]
pub struct FloodWatch {
    /// Whether the step under way is one SinkStepper.Advance chose, and the cells it let go (SinkStepper.Release): WatchedStepper sets both.
    pub advancing: bool,
    pub released: Vec<i32>,
    /// Steps watched, and of them the ones taken outside advance; and the flows that ran against the step's start but with its end (DOWNHILL).
    pub steps: i32,
    pub cut_steps: i32,
    pub passed_on: i32,
    /// The flows against both that ran into a side the sweep had drawn down first (DOWNHILL).
    pub swept: i32,
    /// Pockets squeezed into less room than pocket_least, their air let go; pockets leaked under pocket_least, let go; and pockets whose room grew past pocket_least from under it, the air its floor left unread read again (BOYLE).
    pub squeezed: i32,
    pub let_go: i32,
    pub floored: i32,
    /// Per law: breaches, the worst one's size and the words of the first KeptCount and the worst.
    pub counts: Vec<i32>,
    pub worst: Vec<f64>,
    pub worst_said: Vec<String>,
    pub said: Vec<Vec<String>>,
    /// Per law, breaches by what breached it — an opening, a cell, a pocket's first cell — in the order each was first found.
    pub tallies: Vec<Vec<(String, i32)>>,
    /// Per law, breaches in steps tried and not kept: a step SinkStepper.Advance halved, or a landing's guess the bake guessed again (they never become her state).
    pub tried: Vec<i32>,
    /// Per stepper watched, by its number (SinkStepper's watch id, Enlist: C# keys by the stepper itself), the state each of its steps since it last began one came to and the breaches that step found; and the last state it came to. In the order each stepper, and each step, was first seen.
    pending: IndexMap<i32, Vec<(FloodState, Vec<Breach>)>>,
    last_of: IndexMap<i32, FloodState>,
    /// How many steppers it has given a number (Enlist).
    enlisted: i32,
    /// Of the step begun (Begun): per opening, each side's push at its start — its head, or the sea's, and its pocket's lift; per cell, its ceiling then; the highest push about; per pocket by its first cell, its air before the leak and as its pressure times its room reads it; and what Mark() noted of the cells' water since.
    push: Vec<f64>,
    lift: Vec<f64>,
    ceilings: Vec<f64>,
    highest: f64,
    crests: Vec<f64>,
    pockets: Vec<i32>,
    air_after_leak: Vec<f64>,
    boyle: Vec<f64>,
    /// Per pocket begun, by its first cell, the free air its push leaves unread where its cells' heads leave it less room than pocket_least (FloorHides).
    hidden: Vec<f64>,
    marks: Vec<Vec<f64>>,
    least: f64,
    atmosphere: f64,
    /// The stepper's own: per opening, 1 for a hole in a floor; per cell, its box's thin surface over its ceiling (C# keeps the boxes; only that is read of them, and it holds at any attitude).
    in_floor: Vec<u8>,
    full_areas: Vec<f64>,
    /// The last step watched: its stepper's number, the state it came to and its openings' shares. What the C# asks of that stepper later (AtRest) is asked of the stepper the caller hands in.
    last_stepper: Option<i32>,
    last: Option<FloodState>,
    last_shares: Vec<f64>,
    /// The breaches the step under way has found; per cell, 1 where it is held or beside a held cell, and the water the step's solves may slip (Tolerance).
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
    /// A number for a stepper it is to watch, its own among those this watch has seen.
    pub fn enlist(&mut self) -> i32 {
        self.enlisted += 1;
        self.enlisted - 1
    }

    /// A breach this small, as a share of the cell's capacity (of a pocket's air), is the floats' rounding. A held cell's head is solved only until the step's water on it is out by SinkStepper.SurplusTolerance, a slip the sweep passes on: in a step holding cells, water no more than that tolerance times their number, moved through an opening of a held cell or of one beside it, risen in such a cell or held past its box — on a full cell, whose thin surface is a hundredth of its plan, centimetres of head, more with a pocket's push — is that slip, not judged.
    pub const TOLERANCE: f64 = 1e-6;

    /// The water an opening may pass, in m³, under which its way is not judged.
    pub const SLIGHT: f64 = 1e-9;

    /// How many breaches of each law are kept word for word.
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

    /// The step from a state begun by a stepper, turned to it, its air begun and its wells shipped; its openings in a floor and its cells' boxes.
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

    /// Notes the cells' water as the step stands: before its wells take the sea's, after, and before her pumps lift theirs out.
    pub fn mark(&mut self, water: &[f64]) {
        self.marks.push(water.to_vec());
    }

    /// Checks the step of some seconds a stepper took from a state to the next, turned to it, holding some cells, each opening open by its share.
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
                // Leaked under pocket_least: SinkAir counts such a pocket gone, its water moving
                // as though its air were free — the model's floor, not air lost.
                self.let_go += 1;
                continue;
            }

            if gain > 0.0 && self.hidden[first] > 0.0 {
                // Its room stood under pocket_least at the step's start, its push worked out at
                // that room (SinkAir): the air the floor's push left unread is read again once
                // its room grows past it — air it held all along, not air made.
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

        // The step's breaches, kept by the state it came to (C# adds the list first and fills
        // it after; it never finds the same state object twice, so every step is an entry).
        let breaches = std::mem::take(&mut self.step_breaches);
        self.pending
            .entry(id)
            .or_default()
            .push((next.clone(), breaches));
    }

    /// Judges every opening that moved water in the step to the next state (DOWNHILL), telling where; gives per cell 1 where something higher fed it (FED). A flow is downhill where its side stood over the other at the step's start or end, or where what fed that side in the step — a wave over its edges, shipped, or a flow judged downhill, from as high as its own source — stood over the other: the sweep passes water on down a chain within a step, and a full cell's head is the push it passes on, not a level.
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

        // Per opening that moved water: from and to, each side's push at the start and the end.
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

        // What feeds each cell in the step, as high as it stood: a wave over its edges, and
        // every flow judged downhill into it, from as high as its side or what fed that.
        let mut feeds = vec![f64::NEG_INFINITY; cells];
        for cell in 0..cells {
            if shipped[cell] > 0.0 {
                feeds[cell] = self.crests[cell];
            }
        }

        // What each cell gave away through its openings in the step.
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
                // The sweep's order: the side it came to gave more away elsewhere in the step,
                // standing lower for the openings swept after that.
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

    /// Per cell, the push of the pocket begun that holds it at the next state, its air and its cells' heads as the step left them (SinkAir's push: its air over the room the heads leave it, at no less room than pocket_least, times the atmosphere's pressure); 0 for a cell in none, freed, or in a pocket whose air is under pocket_least.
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

    /// The lift the end's push gives a side's water across an opening to the other: none to a cell of its own pocket, nor for the sea.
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

    /// The water a flow through an opening between two sides may pass either way as the solve's slip (Tolerance): the step's where a side is held or beside a held cell.
    fn slip(&self, sides: Vec2i) -> f64 {
        if sides.x != SinkStepper::OUTSIDE && self.near[sides.x as usize] == 1 {
            return SimMath::max(self.step_slip, Self::SLIGHT);
        }

        if sides.y != SinkStepper::OUTSIDE && self.near[sides.y as usize] == 1 {
            return SimMath::max(self.step_slip, Self::SLIGHT);
        }

        Self::SLIGHT
    }

    /// Marks for the step the cells held and those an opening open by its share joins to one of them, and the slip their solves may leave (Tolerance).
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

    /// Words for every law: one line each, its breaches, its worst and where.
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

    /// At rest, the last step watched: every cell joined to the sea through openings open and wet — the sea, or a cell standing at it, over the sill — its air free, standing within some metres of the sea. One line: those that do not, the worst first. The stepper is the one that took that step (`last_stepper`), which C# keeps.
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

    /// The number of the stepper whose step was watched last (C#'s `_lastStepper`), for a caller to hand that stepper to `at_rest`.
    pub fn last_stepper(&self) -> Option<i32> {
        self.last_stepper
    }

    /// Every breach of a law in words: the first KeptCount and the worst.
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

    /// Counts the breaches of the step of a stepper that came to a state — kept, as a step now begins from it — and those of its other steps since it last began one as tried. Of the steps that came to a state equal to it, the last is the one kept (C#: the very object).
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

    /// Whether a step came to a state (C#: is the very object), as its every number's bits —
    /// a NaN the same as itself — but for what is set on it once its step is watched
    /// (Advance's next_step, the bake's above and next_step, and her bending, which the bake
    /// measures on it: BakePiece.Follow).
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

    /// Settles every stepper's last step as kept: the state it ended at.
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

    /// Both sides of an opening in words, from one to the other — its first to its second where forward: each's head and pocket's lift at the step's start, its head at the next state's and whether the step held it.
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

    /// Per pocket begun, by its first cell, its air as a state's heads squeeze it, times the room its cells' water leaves it, at the atmosphere's pressure: its free air as Boyle's law reads the push it gives (SinkAir) — over the cells of it that the air given still holds trapped, the air it gives them, or, where not ended, the pocket's air before its leak.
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

    /// Per pocket of a state begun, by its first cell, the free air its push leaves unread: SinkAir works a pocket's push out at no less room than pocket_least, so where its cells' heads leave it less, its air as that push reads it (PocketAir) is less than the air it holds by as much as the room falls short.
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

    /// The air a pocket's cells still trapped at the next state hold.
    fn held_after(&self, next: &FloodState, first: i32) -> f64 {
        let mut held = 0.0;
        for cell in 0..self.pockets.len() {
            if self.pockets[cell] == first && next.air[cell] >= 0.0 {
                held += next.air[cell];
            }
        }

        held
    }

    /// Whether a cell of a pocket has its air free at the next state: its share of the pocket's air let out, not lost.
    fn freed(&self, next: &FloodState, first: i32) -> bool {
        (0..self.pockets.len()).any(|cell| self.pockets[cell] == first && next.air[cell] < 0.0)
    }

    /// Whether a pocket's cells leave it no more room than pocket_least at the next state: SinkAir counts no pocket's room under that (its push is worked out at it at least) and lets go the air of one squeezed into less (SinkAir.Settle).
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

    /// A number with so many digits after its point: GDScript's %.3f (C#'s "F" format, here SimText's exact one).
    fn fixed(value: f64, digits: u32) -> String {
        SimText::fixed(value, digits)
    }

    /// A flag as GDScript's %s writes it.
    fn flag(value: bool) -> &'static str {
        if value {
            "true"
        } else {
            "false"
        }
    }

    /// Godot's get_slice: the piece at an index of a text cut at a divider, or nothing.
    fn slice(text: &str, divider: &str, index: usize) -> String {
        text.split(divider).nth(index).unwrap_or("").to_string()
    }
}
