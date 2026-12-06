//! The air in her cells (§5b.1): SinkStepper's air stage. A cell's air is free while an opening
//! gives it a way to the sky — one whose top stands at or over the cell's water, out to the sea
//! or the sky, the air bubbling up through any water there, or into a cell not full, whose air
//! it joins, free in turn. Air only rises: through an opening lying flatter than steep with the
//! cell over it, it passes only into air standing there, never down into water. Once none does
//! it is trapped, and trapped cells that touch through a dry opening — its top over the water
//! on both sides — share one pocket and one pressure. Both are read from world heights — the
//! openings' tops, the cells' water — so a hull upside down traps air against its old floors
//! with no special case. A pocket keeps its air as the m³ it would fill at the atmosphere's
//! pressure: in the room its cells leave over their water it is squeezed to a pressure (Boyle's
//! law, at one temperature) that pushes back on the water coming in (Lift), and it leaks out
//! through each of its cells' leak areas — rivets, seams — by the orifice law, at what the
//! pocket stands over the sea outside the cell's highest corner. The research's simple form for
//! a step of seconds: free or trapped, plus one slow leak. Pressures are metres of sea, as
//! heads are. Only +, −, ×, ÷ and square roots on 64-bit floats run here (D4, R21). Ship-local
//! metres along the world's up from her origin, as SinkStepper's. What the Godot game keeps
//! only to hand the extension (SinkNative) — turned_all, faces, pockets and the one list of
//! every pocket's cells — is not here. The class is open, as the Godot game's is, to the test
//! that puts a pocket of its own pushing in its place (Lift).
//!
//! Ported from the C# `Sinking/SinkAir.cs`.

use crate::shared::Hook;
use crate::sim_math::SimMath;
use crate::sinking::flood_state::FloodState;
use crate::sinking::sea_physics::SeaPhysics;
use crate::sinking::sink_failures::SinkFailures;
use crate::sinking::sink_openings::SinkOpenings;
use crate::sinking::tilted_box::TiltedBox;
use std::sync::Arc;

/// The air in her cells (§5b.1): SinkStepper's air stage. A cell's air is free while an opening gives it a way to the sky — one whose top stands at or over the cell's water, out to the sea or the sky, the air bubbling up through any water there, or into a cell not full, whose air it joins, free in turn. Air only rises: through an opening lying flatter than steep with the cell over it, it passes only into air standing there, never down into water. Once none does it is trapped, and trapped cells that touch through a dry opening — its top over the water on both sides — share one pocket and one pressure. Both are read from world heights — the openings' tops, the cells' water — so a hull upside down traps air against its old floors with no special case. A pocket keeps its air as the m³ it would fill at the atmosphere's pressure: in the room its cells leave over their water it is squeezed to a pressure (Boyle's law, at one temperature) that pushes back on the water coming in (Lift), and it leaks out through each of its cells' leak areas — rivets, seams — by the orifice law, at what the pocket stands over the sea outside the cell's highest corner. The research's simple form for a step of seconds: free or trapped, plus one slow leak. Pressures are metres of sea, as heads are. Only +, −, ×, ÷ and square roots on 64-bit floats run here (D4, R21). Ship-local metres along the world's up from her origin, as SinkStepper's. What the Godot game keeps only to hand the extension (SinkNative) — turned_all, faces, pockets and the one list of every pocket's cells — is not here. The class is open, as the Godot game's is, to the test that puts a pocket of its own pushing in its place (Lift).
#[derive(Clone, Debug)]
pub struct SinkAir {
    on: bool,
    /// The atmosphere's pressure as metres of sea; the free air a square metre of leak passes a second per root metre of sea it is pushed by, at the atmosphere's pressure; and the least air a pocket holds.
    atmosphere: f64,
    speed: f64,
    least: f64,
    /// Per cell: its water at any attitude (the stepper's, turned with it), the water it holds full, the area its air leaks through, and the openings that touch it. Added cell by cell, and read as arrays once Close has been called.
    added_boxes: Vec<TiltedBox>,
    added_capacity: Vec<f64>,
    added_leaks: Vec<f64>,
    boxes: Vec<TiltedBox>,
    capacity: Vec<f64>,
    leaks: Vec<f64>,
    touching: Vec<Vec<i32>>,
    /// Per opening, in the stepper's order: its sides, the seconds it takes to shut from the hit (0 for one that stays as it is, under 0 for one shut until it fails), the ship axis it is flat across and which way along it its first side lies (1 or -1); and at the attitude last turned to its top, and the way air passes it — 1 up from its first side only, -1 up from its second only, 0 either way. Added opening by opening, and read as arrays once Close has been called.
    added_first: Vec<i32>,
    added_second: Vec<i32>,
    added_shut_time: Vec<f64>,
    added_axis: Vec<i32>,
    added_facing: Vec<f64>,
    first: Vec<i32>,
    second: Vec<i32>,
    shut_time: Vec<f64>,
    axis: Vec<i32>,
    facing: Vec<f64>,
    top: Vec<f64>,
    upward: Vec<i32>,
    /// For the step begun (Begin): each cell's pocket — its first cell — or -1 for free air; and by its first cell, each pocket's air once the step's leak is out, and its cells.
    pocket: Vec<i32>,
    air: Vec<f64>,
    members: Vec<Vec<i32>>,
    /// The push each pocket was last worked out at, by its first cell, and the heads of its cells it was worked out from: a solve asks it again at every opening of a cell.
    pushed: Vec<f64>,
    pushed_at: Vec<f64>,
    /// Per cell, for the step begun: 1 where its water is held by a pocket (Holding), and 1 where no head but its own moves its push (Alone).
    holding: Vec<u8>,
    alone: Vec<u8>,
    /// Test hook (docs/sim-architecture.md, "Virtual methods"): a test's override of Lift,
    /// answering in its place (FalseHeadTests' SqueezedPocket). `None` in the sim.
    pub lift_hook: Option<Hook<LiftHook>>,
}

/// A test's override of SinkAir.Lift: given the cell, the other side and the heads.
pub type LiftHook = dyn Fn(i32, i32, &[f64]) -> f64 + Send + Sync;

impl SinkAir {
    /// FloodState.Air of a cell whose air is free.
    pub const FREE: f64 = -1.0;

    /// The other side of an opening to the sea or the sky (SinkStepper.Outside).
    pub const OUTSIDE: i32 = -1;

    /// The sine of 45°: an opening whose face turns further than this toward the world's up lies flat, and air passes it only upward.
    pub const SQRT_HALF: f64 = 0.7071067811865476;

    pub fn new(sea: &SeaPhysics) -> Self {
        SinkAir {
            on: sea.air,
            atmosphere: sea.air_pressure / (sea.sea_density * sea.gravity),
            speed: sea.discharge
                * SimMath::sqrt(2.0 * sea.gravity * sea.sea_density / sea.air_density),
            least: sea.pocket_least,
            added_boxes: Vec::new(),
            added_capacity: Vec::new(),
            added_leaks: Vec::new(),
            boxes: Vec::new(),
            capacity: Vec::new(),
            leaks: Vec::new(),
            touching: Vec::new(),
            added_first: Vec::new(),
            added_second: Vec::new(),
            added_shut_time: Vec::new(),
            added_axis: Vec::new(),
            added_facing: Vec::new(),
            first: Vec::new(),
            second: Vec::new(),
            shut_time: Vec::new(),
            axis: Vec::new(),
            facing: Vec::new(),
            top: Vec::new(),
            upward: Vec::new(),
            pocket: Vec::new(),
            air: Vec::new(),
            members: Vec::new(),
            pushed: Vec::new(),
            pushed_at: Vec::new(),
            holding: Vec::new(),
            alone: Vec::new(),
            lift_hook: None,
        }
    }

    /// Adds a cell: its water's box, the water it holds full, and the area its air leaks through.
    pub fn add_cell(&mut self, box_: &TiltedBox, capacity: f64, leak_area: f64) {
        // C# shares the stepper's box; here the air keeps its own, turned with the
        // stepper's (turn_boxes): a box's answers hang on its attitude alone.
        self.added_boxes.push(box_.clone());
        self.added_capacity.push(capacity);
        self.added_leaks.push(leak_area);
    }

    /// Adds an opening between a first and a second side — a cell each, or Outside — that the ship shuts over shutTime seconds from the hit, 0 for never: flat across a ship axis, the first lying along it the way of facing's sign.
    pub fn add_opening(&mut self, first: i32, second: i32, shut_time: f64, axis: i32, facing: f64) {
        self.added_first.push(first);
        self.added_second.push(second);
        self.added_shut_time.push(shut_time);
        self.added_axis.push(axis);
        self.added_facing.push(facing);
    }

    /// Done adding: each cell's openings, by index, as touching has them — the stepper's own rows, which it fills anew as openings give way.
    pub fn close(&mut self, touching: &[Vec<i32>]) {
        self.boxes = self.added_boxes.clone();
        self.capacity = self.added_capacity.clone();
        self.leaks = self.added_leaks.clone();
        self.first = self.added_first.clone();
        self.second = self.added_second.clone();
        self.shut_time = self.added_shut_time.clone();
        self.axis = self.added_axis.clone();
        self.facing = self.added_facing.clone();
        self.touching = touching.to_vec();
        self.top = vec![0.0; self.first.len()];
        self.upward = vec![0; self.first.len()];
        let cells = self.boxes.len();
        self.pocket = vec![-1; cells];
        self.air = vec![0.0; cells];
        self.members = vec![Vec::new(); cells];
        self.pushed = vec![0.0; cells];
        self.pushed_at = vec![0.0; cells];
        self.holding = vec![0; cells];
        self.alone = vec![0; cells];
    }

    /// An opening turned to the attitude where the world's up is up in the ship's axes: its highest corner at top.
    pub fn turned(&mut self, index: i32, top: f64, up: &[f64]) {
        let index = index as usize;
        self.top[index] = top;
        let rise = if self.axis[index] >= 0 {
            up[self.axis[index] as usize] * self.facing[index]
        } else {
            0.0
        };
        self.upward[index] = if rise > Self::SQRT_HALF {
            -1
        } else if rise < -Self::SQRT_HALF {
            1
        } else {
            0
        };
    }

    /// The air of every cell of a state, whose water is where it starts: free, or all its room's air at the atmosphere's pressure, trapped.
    pub fn start(&self, state: &mut FloodState) {
        let free = self.free_cells(state);
        state.air = vec![0.0; self.boxes.len()];
        for cell in 0..self.boxes.len() {
            state.air[cell] = if free[cell] == 1 {
                Self::FREE
            } else {
                self.room(cell, state.water[cell])
            };
        }
    }

    /// Begins a step of seconds from a state, the boxes turned to its attitude: its trapped cells cut into pockets, each with its air less what it leaks over the step at the pressure it starts it under — out first, so the water the step moves comes in behind it rather than a step late.
    pub fn begin(&mut self, state: &FloodState, seconds: f64) {
        self.pocket.fill(-1);
        self.pushed_at.fill(f64::NAN);
        self.holding.fill(0);
        self.alone.fill(1);
        if !self.on {
            return;
        }

        let mut members: Vec<i32> = Vec::new();
        for first in 0..self.boxes.len() {
            if state.air[first] < 0.0 || self.pocket[first] != -1 {
                continue;
            }

            members.clear();
            members.push(first as i32);
            self.pocket[first] = first as i32;
            let mut at = 0;
            while at < members.len() {
                let cell = members[at] as usize;
                at += 1;
                for &index in &self.touching[cell] {
                    let index = index as usize;
                    let other = if self.first[index] == cell as i32 {
                        self.second[index]
                    } else {
                        self.first[index]
                    };
                    if other == Self::OUTSIDE
                        || state.air[other as usize] < 0.0
                        || self.pocket[other as usize] != -1
                    {
                        continue;
                    }

                    if self.reaches(cell as i32, other, index, state)
                        && self.reaches(other, cell as i32, index, state)
                    {
                        members.push(other);
                        self.pocket[other as usize] = first as i32;
                    }
                }
            }

            let mut air = 0.0;
            for &cell in &members {
                air += state.air[cell as usize];
            }

            self.members[first] = members.clone();
            self.air[first] = air;
            if members.len() > 1 {
                for &cell in &members {
                    self.alone[cell as usize] = 0;
                }
            }

            if seconds > 0.0 {
                self.air[first] = SimMath::max(air - (self.leak(first, state) * seconds), 0.0);

                // Its push was worked out with the air it had before the leak.
                for &cell in &members {
                    self.pushed_at[cell as usize] = f64::NAN;
                }
            }
        }

        for cell in 0..self.boxes.len() {
            self.holding[cell] = u8::from(self.holds(cell as i32));
        }
    }

    /// Per cell, 1 where its water is held by a pocket in the step begun (Holds) — only then does its pocket lift its push (Lift) — else 0: read, never written.
    pub fn holding(&self) -> &[u8] {
        &self.holding
    }

    /// Per cell, 1 where in the step begun no head but its own moves the push lifting its water (Lift) — its air free, or a pocket of its own — 0 where another cell of its pocket's does: read, never written.
    pub fn alone(&self) -> &[u8] {
        &self.alone
    }

    /// The step begun's pockets as FloodWatch reads them: each cell's pocket, by its first cell, -1 for none; and each pocket's air by its first cell. The first two of what the Godot game's pockets() hands its extension.
    pub fn pocket_of(&self) -> &[i32] {
        &self.pocket
    }

    pub fn pocket_air(&self) -> &[f64] {
        &self.air
    }

    /// The atmosphere's pressure as metres of sea, and the least air a pocket holds.
    pub fn atmosphere(&self) -> f64 {
        self.atmosphere
    }

    pub fn least(&self) -> f64 {
        self.least
    }

    /// Whether a cell's water is held by a pocket in the step begun.
    pub fn holds(&self, cell: i32) -> bool {
        let pocket = self.pocket[cell as usize];
        pocket != -1 && self.air[pocket as usize] > self.least
    }

    /// Whether a and b are cells of one pocket in the step begun.
    pub fn shared(&self, a: i32, b: i32) -> bool {
        a != Self::OUTSIDE
            && b != Self::OUTSIDE
            && self.pocket[a as usize] != -1
            && self.pocket[a as usize] == self.pocket[b as usize]
    }

    /// The cells of a cell's pocket, itself among them; none for free air.
    pub fn members(&self, cell: i32) -> Vec<i32> {
        let pocket = self.pocket[cell as usize];
        if pocket != -1 {
            self.members[pocket as usize].clone()
        } else {
            Vec::new()
        }
    }

    /// Per cell, 1 where the water's flow can move with the pressure of a cell's pocket in the step begun: a cell of the pocket, or one an opening joins to one of them. Every other cell's flows stand as they were.
    pub fn reached(&self, cell: i32) -> Vec<u8> {
        let mut found = vec![0u8; self.boxes.len()];
        for member in self.members(cell) {
            found[member as usize] = 1;
            for &index in &self.touching[member as usize] {
                let index = index as usize;
                let other = if self.first[index] == member {
                    self.second[index]
                } else {
                    self.first[index]
                };
                if other != Self::OUTSIDE {
                    found[other as usize] = 1;
                }
            }
        }

        found
    }

    /// How far over a cell's water its pocket's pressure stands, in metres of sea, across an opening to another — none to a cell of the same pocket — with the cells' heads at heads: what lifts its water's push.
    /// C# `virtual`: see docs/sim-architecture.md (virtual methods).
    pub fn lift(&mut self, cell: i32, other: i32, heads: &[f64]) -> f64 {
        if let Some(hook) = &self.lift_hook {
            return (hook.0)(cell, other, heads);
        }

        if cell == Self::OUTSIDE {
            return 0.0;
        }

        let pocket = self.pocket[cell as usize];

        // None, or one it shares with the other side (Shared).
        if pocket == -1 || (other != Self::OUTSIDE && self.pocket[other as usize] == pocket) {
            return 0.0;
        }

        self.push(pocket as usize, heads)
    }

    /// Every cell's pocket's pressure with a state's heads, the boxes turned to its attitude and a step of none begun from it: in metres of sea over nothing — the atmosphere's and the push of its squeezed air — or 0 for a cell holding none.
    pub fn pressures(&mut self, state: &FloodState) -> Vec<f64> {
        let mut found = vec![0.0; self.boxes.len()];
        for (cell, pressure) in found.iter_mut().enumerate() {
            if self.holds(cell as i32) {
                let pocket = self.pocket[cell] as usize;
                *pressure = self.atmosphere + self.push(pocket, &state.heads);
            }
        }

        found
    }

    /// Settles the next state's air once the step begun has moved the water and turned her: each pocket's air shared out over the room its cells have left; then which cells are free, and those newly trapped holding their room's air at the atmosphere's pressure.
    pub fn settle(&self, next: &mut FloodState) {
        if !self.on {
            return;
        }

        let mut rooms = vec![0.0; self.boxes.len()];
        for cell in 0..self.boxes.len() {
            if self.pocket[cell] != -1 {
                rooms[self.pocket[cell] as usize] += self.room(cell, next.water[cell]);
            }
        }

        let free = self.free_cells(next);
        for cell in 0..self.boxes.len() {
            let first = self.pocket[cell];
            if free[cell] == 1 {
                next.air[cell] = Self::FREE;
            } else if first == -1 {
                next.air[cell] = self.room(cell, next.water[cell]);
            } else if rooms[first as usize] > self.least {
                next.air[cell] = self.air[first as usize] * self.room(cell, next.water[cell])
                    / rooms[first as usize];
            } else {
                // Squeezed to no room: what the solve's slip left of it got out.
                next.air[cell] = 0.0;
            }
        }
    }

    /// The highest top of a cell's openings at the attitude last turned to: once its water passes it, nothing lets its air out; minus infinity for a cell with none.
    pub fn highest_top(&self, cell: i32) -> f64 {
        let mut highest = f64::NEG_INFINITY;
        for &index in &self.touching[cell as usize] {
            highest = SimMath::max(highest, self.top[index as usize]);
        }

        highest
    }

    /// Turns its boxes as the stepper turns its own (C# shares one box between them).
    pub fn turn_boxes(&mut self, up_x: f64, up_y: f64, up_z: f64) {
        for held in &mut self.boxes {
            held.turn(up_x, up_y, up_z);
        }

        for held in &mut self.added_boxes {
            held.turn(up_x, up_y, up_z);
        }
    }

    /// Sets the openings each cell touches again: C# shares the stepper's array, whose cells
    /// SinkStepper.Touch sets anew.
    pub fn touch(&mut self, touching: &[Vec<i32>]) {
        self.touching = touching.to_vec();
    }

    fn leak(&mut self, first: usize, state: &FloodState) -> f64 {
        let push = self.push(first, &state.heads);
        let squeezed = (self.atmosphere + push) / self.atmosphere;
        let mut leaked = 0.0;
        for &cell in &self.members[first] {
            let cell = cell as usize;
            let over = push - SimMath::max(state.sea - self.boxes[cell].top(), 0.0);
            if over > 0.0 && self.leaks[cell] > 0.0 {
                leaked += self.speed * self.leaks[cell] * SimMath::sqrt(over * squeezed);
            }
        }

        leaked
    }

    fn push(&mut self, first: usize, heads: &[f64]) -> f64 {
        let air = self.air[first];
        if air <= self.least {
            return 0.0;
        }

        let mut same = true;
        for &cell in &self.members[first] {
            same = same && heads[cell as usize] == self.pushed_at[cell as usize];
        }

        if same {
            return self.pushed[first];
        }

        let mut room = 0.0;
        for index in 0..self.members[first].len() {
            let cell = self.members[first][index] as usize;
            room += SimMath::max(
                self.capacity[cell] - self.boxes[cell].volume(heads[cell]),
                0.0,
            );
            self.pushed_at[cell] = heads[cell];
        }

        self.pushed[first] = self.atmosphere * ((air / SimMath::max(room, self.least)) - 1.0);
        self.pushed[first]
    }

    fn room(&self, cell: usize, water: f64) -> f64 {
        SimMath::max(self.capacity[cell] - water, 0.0)
    }

    fn free_cells(&self, state: &FloodState) -> Vec<u8> {
        let mut free = vec![0u8; self.boxes.len()];
        if !self.on {
            free.fill(1);
            return free;
        }

        let mut changed = true;
        while changed {
            changed = false;
            for cell in 0..self.boxes.len() {
                if free[cell] == 1 {
                    continue;
                }

                for &index in &self.touching[cell] {
                    let index = index as usize;
                    let other = if self.first[index] == cell as i32 {
                        self.second[index]
                    } else {
                        self.first[index]
                    };
                    if (other == Self::OUTSIDE || free[other as usize] == 1)
                        && self.reaches(cell as i32, other, index, state)
                    {
                        free[cell] = 1;
                        changed = true;
                        break;
                    }
                }
            }
        }

        free
    }

    fn reaches(&self, cell: i32, other: i32, index: usize, state: &FloodState) -> bool {
        // Through what only weeps — a seal leaking (SinkFailures) — no air goes free.
        let given = if state.opened[index] >= SinkFailures::GAVE_WAY {
            state.opened[index]
        } else {
            0.0
        };
        if SinkOpenings::open_share(self.shut_time[index], state.seconds, given) <= 0.0 {
            return false;
        }

        let top = self.top[index];
        if state.heads[cell as usize] > top {
            return false;
        }

        let upward = self.upward[index];
        if upward != 0
            && (upward == 1) != (cell == self.first[index])
            && (if other == Self::OUTSIDE {
                state.sea
            } else {
                state.heads[other as usize]
            }) > top
        {
            return false;
        }

        other == Self::OUTSIDE || state.water[other as usize] < self.capacity[other as usize]
    }
}
