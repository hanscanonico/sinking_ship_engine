//! SinkStepper's air stage. Pressures in metres of sea; only +, −, ×, ÷ and √ on f64 run here.

use crate::shared::Hook;
use crate::sim_math::SimMath;
use crate::sinking::flood_state::FloodState;
use crate::sinking::sea_physics::SeaPhysics;
use crate::sinking::sink_failures::SinkFailures;
use crate::sinking::sink_openings::SinkOpenings;
use crate::sinking::tilted_box::TiltedBox;

/// Free while an opening leads to the sky, else a pocket squeezed by Boyle's law, leaking slowly.
#[derive(Clone, Debug)]
pub struct SinkAir {
    on: bool,
    /// Metres of sea.
    atmosphere: f64,
    /// Free air per m² of leak a second, per root metre of sea pushing it.
    speed: f64,
    least: f64,
    added_boxes: Vec<TiltedBox>,
    added_capacity: Vec<f64>,
    added_leaks: Vec<f64>,
    boxes: Vec<TiltedBox>,
    capacity: Vec<f64>,
    leaks: Vec<f64>,
    touching: Vec<Vec<i32>>,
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
    /// Per cell, its pocket's first cell for the step begun, or -1 for free air.
    pocket: Vec<i32>,
    /// By first cell: the pocket's air once the step's leak is out.
    air: Vec<f64>,
    members: Vec<Vec<i32>>,
    /// Cached by first cell, with the heads it came from: a solve asks again at every opening.
    pushed: Vec<f64>,
    pushed_at: Vec<f64>,
    holding: Vec<u8>,
    alone: Vec<u8>,
    /// Test hook (FalseHeadTests' SqueezedPocket); `None` in the sim.
    pub lift_hook: Option<Hook<LiftHook>>,
}

/// Cell, other side, heads.
pub type LiftHook = dyn Fn(i32, i32, &[f64]) -> f64 + Send + Sync;

impl SinkAir {
    /// FloodState.Air of a cell whose air is free.
    pub const FREE: f64 = -1.0;

    /// SinkStepper.Outside.
    pub const OUTSIDE: i32 = -1;

    /// A face turned further than this toward up lies flat: air passes it only upward.
    pub const SQRT_HALF: f64 = std::f64::consts::FRAC_1_SQRT_2;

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

    pub fn add_cell(&mut self, box_: &TiltedBox, capacity: f64, leak_area: f64) {
        // C# shares the stepper's box; ours is turned with it (turn_boxes), so answers match.
        self.added_boxes.push(box_.clone());
        self.added_capacity.push(capacity);
        self.added_leaks.push(leak_area);
    }

    /// Sides are cells or OUTSIDE; shut_time 0 for never; first side along axis by facing's sign.
    pub fn add_opening(&mut self, first: i32, second: i32, shut_time: f64, axis: i32, facing: f64) {
        self.added_first.push(first);
        self.added_second.push(second);
        self.added_shut_time.push(shut_time);
        self.added_axis.push(axis);
        self.added_facing.push(facing);
    }

    /// touching is the stepper's rows, which it fills anew as openings give way.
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

    /// up is the world's up in her axes; top is the opening's highest corner.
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

    /// Free, or all its room's air at the atmosphere's pressure, trapped.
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

    /// The step's leak goes out first, so the water comes in behind it rather than a step late.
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

    /// Only a held cell's pocket lifts its push.
    pub fn holding(&self) -> &[u8] {
        &self.holding
    }

    /// 1 where no head but its own moves its push: free air, or a pocket of its own.
    pub fn alone(&self) -> &[u8] {
        &self.alone
    }

    /// With pocket_air, the first two of what the Godot game's pockets() hands its extension.
    pub fn pocket_of(&self) -> &[i32] {
        &self.pocket
    }

    pub fn pocket_air(&self) -> &[f64] {
        &self.air
    }

    pub fn atmosphere(&self) -> f64 {
        self.atmosphere
    }

    pub fn least(&self) -> f64 {
        self.least
    }

    pub fn holds(&self, cell: i32) -> bool {
        let pocket = self.pocket[cell as usize];
        pocket != -1 && self.air[pocket as usize] > self.least
    }

    pub fn shared(&self, a: i32, b: i32) -> bool {
        a != Self::OUTSIDE
            && b != Self::OUTSIDE
            && self.pocket[a as usize] != -1
            && self.pocket[a as usize] == self.pocket[b as usize]
    }

    /// Itself among them; none for free air.
    pub fn members(&self, cell: i32) -> Vec<i32> {
        let pocket = self.pocket[cell as usize];
        if pocket != -1 {
            self.members[pocket as usize].clone()
        } else {
            Vec::new()
        }
    }

    /// The pocket's cells and those an opening joins to them: no other flow moves with its push.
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

    /// Metres of sea over a cell's water across an opening to other; a test hook.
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

    /// Absolute, metres of sea (atmosphere plus squeeze), 0 where none; after a step of none begun.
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

    /// Each pocket's air shared over its cells' room; newly trapped cells at the atmosphere's.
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

    /// Once its water passes this, nothing lets its air out.
    pub fn highest_top(&self, cell: i32) -> f64 {
        let mut highest = f64::NEG_INFINITY;
        for &index in &self.touching[cell as usize] {
            highest = SimMath::max(highest, self.top[index as usize]);
        }

        highest
    }

    /// As the stepper turns its own (C# shares one box between them).
    pub fn turn_boxes(&mut self, up_x: f64, up_y: f64, up_z: f64) {
        for held in &mut self.boxes {
            held.turn(up_x, up_y, up_z);
        }

        for held in &mut self.added_boxes {
            held.turn(up_x, up_y, up_z);
        }
    }

    /// C# shares the stepper's array, which SinkStepper.Touch sets anew.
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
