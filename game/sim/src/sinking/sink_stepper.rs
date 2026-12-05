//! The one physics of the sinking (§5b.1, D7, D13): state in, state out — a FloodState and a
//! step of simulated seconds give the next FloodState, from her structure, what the hit did to
//! it and the sea's constants. Only the bake calls it; nothing else moves water. SH26 builds
//! its flooding and heave: water moves between cells, and between a cell and the sea, through
//! every opening that is open, under water on both sides (an orifice), over a bottom edge (a
//! weir) or falling through a hole in a floor; each transfer is capped at what levels its two
//! sides, the openings swept in a fixed order that turns round every step, so nothing sloshes
//! (R22); a cell too stiff for the step — a full one, whose only surface is the thin one over
//! its ceiling, or one whose openings would empty or fill it many times over within it — has
//! its head solved for the step instead, one backward step of its level, so the push of the
//! water behind a chain of full cells passes straight through it whatever the step's length,
//! and where that solve does not close the cells go back to the capped sweep; the sea is an
//! account, so water is never made or lost, and no cell gives more than it holds. With the
//! attitude stage on (SH27) she heaves, pitches and rolls under her water's weight
//! (ShipMotion), each cell's water level with the world (TiltedBox) and every opening's corners
//! turned into world heights each step; without it she settles level to where her lift is her
//! weight, or goes down once no height of the sea holds her. She chooses her own step
//! (Advance). With the air stage on (SH29) a cell whose air is trapped (SinkAir) pushes back on
//! the water coming in by its pocket's pressure, and its head is always solved for the step, as
//! a stiff cell's is. With the failures stage on (SH31) what can give way is shut until it
//! does, and each step ends failing what it brought to a threshold (SinkFailures). Only +, −,
//! ×, ÷ and square roots on 64-bit floats run here (D4, R21). Ship-local metres, seconds;
//! heights along the world's up from her origin, as the sea's (Hydrostatics.Sea). The Godot
//! game's extension (SinkNative), every branch on it, _turn_natively and the boxes' following
//! of the turn (TiltedBox.Turning) are not here: this is the path they stood in for. The class
//! is open, as the Godot game's is, to the test that puts a solve of its own in SolveTogether's
//! place.
//!
//! Ported from the C# `Sinking/SinkStepper.cs`.

use crate::shared::{Hook, Shared};
use crate::sim_math::SimMath;
use crate::sinking::attitude::Attitude;
use crate::sinking::flood_state::FloodState;
use crate::sinking::flood_watch::FloodWatch;
use crate::sinking::hit_damage::HitDamage;
use crate::sinking::level_hull::LevelHull;
use crate::sinking::linear_system::LinearSystem;
use crate::sinking::opening_flow::OpeningFlow;
use crate::sinking::sea_physics::SeaPhysics;
use crate::sinking::ship_fitting::FittingKind;
use crate::sinking::ship_fitting::ShipFitting;
use crate::sinking::ship_motion::ShipMotion;
use crate::sinking::ship_opening;
use crate::sinking::ship_opening::{OpeningStart, ShipOpening};
use crate::sinking::ship_structure::ShipStructure;
use crate::sinking::shipped_water::ShippedWater;
use crate::sinking::sink_air::SinkAir;
use crate::sinking::sink_failures::SinkFailures;
use crate::sinking::sink_openings::SinkOpenings;
use crate::sinking::tilted_box::TiltedBox;
use crate::vec2i::Vec2i;
use std::sync::Arc;

/// What a test's override of SinkStepper.GiveTo does after the base's: given the side, the
/// amount, the state and the heads.
pub type GiveToHook = dyn Fn(i32, f64, &mut FloodState, &mut [f64]) + Send + Sync;

/// What a test's override of SinkStepper.Transfer answers, given the opening and the base's
/// answer.
pub type TransferHook = dyn Fn(i32, f64) -> f64 + Send + Sync;

/// What a test's override of SinkStepper.SolveTogether answers in the base's place, given the
/// held cells, the state, the heads, the sea and the step's seconds (FloodOverCapacityTests'
/// NeverCloses).
pub type SolveTogetherHook =
    dyn Fn(&[i32], &FloodState, &mut [f64], f64, f64) -> bool + Send + Sync;

/// The one physics of the sinking (§5b.1, D7, D13): state in, state out — a FloodState and a step of simulated seconds give the next FloodState, from her structure, what the hit did to it and the sea's constants. Only the bake calls it; nothing else moves water. SH26 builds its flooding and heave: water moves between cells, and between a cell and the sea, through every opening that is open, under water on both sides (an orifice), over a bottom edge (a weir) or falling through a hole in a floor; each transfer is capped at what levels its two sides, the openings swept in a fixed order that turns round every step, so nothing sloshes (R22); a cell too stiff for the step — a full one, whose only surface is the thin one over its ceiling, or one whose openings would empty or fill it many times over within it — has its head solved for the step instead, one backward step of its level, so the push of the water behind a chain of full cells passes straight through it whatever the step's length, and where that solve does not close the cells go back to the capped sweep; the sea is an account, so water is never made or lost, and no cell gives more than it holds. With the attitude stage on (SH27) she heaves, pitches and rolls under her water's weight (ShipMotion), each cell's water level with the world (TiltedBox) and every opening's corners turned into world heights each step; without it she settles level to where her lift is her weight, or goes down once no height of the sea holds her. She chooses her own step (Advance). With the air stage on (SH29) a cell whose air is trapped (SinkAir) pushes back on the water coming in by its pocket's pressure, and its head is always solved for the step, as a stiff cell's is. With the failures stage on (SH31) what can give way is shut until it does, and each step ends failing what it brought to a threshold (SinkFailures). Only +, −, ×, ÷ and square roots on 64-bit floats run here (D4, R21). Ship-local metres, seconds; heights along the world's up from her origin, as the sea's (Hydrostatics.Sea). The Godot game's extension (SinkNative), every branch on it, _turn_natively and the boxes' following of the turn (TiltedBox.Turning) are not here: this is the path they stood in for. The class is open, as the Godot game's is, to the test that puts a solve of its own in SolveTogether's place.
#[derive(Clone, Debug)]
pub struct SinkStepper {
    sea: Arc<SeaPhysics>,
    hull: Arc<LevelHull>,
    /// Her own weight as a volume of sea, the sea's height up her at rest with no water in her, and her waterplane there: what a hull going down drags through the water.
    own_volume: f64,
    rest: f64,
    plan: f64,
    /// Her motion, with the attitude stage on; null without it.
    motion: Option<Shared<ShipMotion>>,
    /// Per cell: its water at any attitude, and at the attitude last turned to its floor and ceiling — its lowest and highest corner — and how much water raises its level a metre, on average up it, while it has a surface.
    cell_names: Vec<String>,
    boxes: Vec<TiltedBox>,
    floor: Vec<f64>,
    ceiling: Vec<f64>,
    area: Vec<f64>,
    capacity: Vec<f64>,
    /// The rotation her cells and openings were last turned to.
    turned: Vec<f64>,
    /// Per opening water can pass, as SinkOpenings compiled them: its name and kind, its sides (a hole in a floor's first side is the one under it), whether it is a hole in a floor, its middle and its half extents along x, y and z, the area water passes through, and the seconds it takes to shut from the hit — 0 for one that stays as it is; and at the attitude last turned to, its bottom and top, and its width (a wall's: its area over its height) or area (a floor's).
    names: Vec<String>,
    kinds: Vec<i32>,
    first: Vec<i32>,
    second: Vec<i32>,
    in_floor: Vec<u8>,
    middle: Vec<f64>,
    half: Vec<f64>,
    flow_area: Vec<f64>,
    bottom: Vec<f64>,
    top: Vec<f64>,
    size: Vec<f64>,
    shut_time: Vec<f64>,
    /// Per cell, the openings that touch it, by index; and, within a step, 1 where it is a stiff cell whose head is held, as the sea's is, at the height solved for the step. And per cell every opening with it for a side, open or shut, by index: what Touch sorts each time an opening gives way.
    touching: Vec<Vec<i32>>,
    held: Vec<u8>,
    sided: Vec<Vec<i32>>,
    /// Her lifeboats, in her fittings' order (§5b.1, step 10 of the physics: fittings).
    lifeboats: Vec<ShipFitting>,
    /// Her cells' air (§5b.1, step 5 of the physics).
    air: Shared<SinkAir>,
    /// What the sea brings over her open wells' edges (ShippedWater).
    shipped: ShippedWater,
    /// Its watch (WatchedStepper, FloodWatch), handed every step it takes; `None` for a
    /// stepper not watched. C#'s WatchedStepper overrides Advance, Step, Release and Sweep to
    /// tell its watch; here the base methods tell it where there is one
    /// (docs/sim-architecture.md, "Virtual methods"). Pieces she breaks into share it.
    watch: Option<Shared<FloodWatch>>,
    /// The stepper's number to its watch, which keeps what it saw of each stepper by it
    /// (C# keys by the stepper object itself).
    watch_id: i32,
    /// The held cells of the step under way, as its sweep found them (WatchedStepper's own).
    held_cells: Vec<i32>,
    /// Test hooks (docs/sim-architecture.md, "Virtual methods"): what a test's override of
    /// GiveTo does after the base's (FloodInvariantsTests' Making), and what its override of
    /// Transfer makes of the base's answer (FloodInvariantsTests' Uphill). `None` in the sim.
    pub give_to_hook: Option<Hook<GiveToHook>>,
    pub transfer_hook: Option<Hook<TransferHook>>,
    /// What a test's override of SolveTogether answers instead of the base
    /// (FloodOverCapacityTests' NeverCloses). `None` in the sim.
    pub solve_together_hook: Option<Hook<SolveTogetherHook>>,
    /// What gives way, with the failures stage on; and how far each opening's failure has opened it in the step begun (FloodState.Opened).
    failures: Option<Shared<SinkFailures>>,
    opened: Vec<f64>,
    /// Within a solve together (SolveTogether), per opening, twice — the flow at the heads the solve stands at, and at one nudged — what it passed, the two sides' heads it passed that at and the solve it was worked out in, and which of the two was asked last: a flow asked again in that solve at the same two heads, neither side sharing a pocket with another cell, is that flow to the last bit (Transfer); and the solve under way, or 0.
    flows: Vec<f64>,
    flow_from: Vec<f64>,
    flow_to: Vec<f64>,
    flow_solve: Vec<i32>,
    flow_last: Vec<u8>,
    solves: i32,
    solving: i32,
    /// What a solve together works in (Newton), kept from one to the next, each as long as the most cells held together has asked: the slopes, a row of them per held cell; the surpluses it stands at and those it tries; the values and the change the slopes are solved for in place (LinearSystem.Solve) and a place per column that solve works in; each held cell's head where the change is tried from; and per cell of hers its row, -1 for one not held. Nothing a solve finds is kept in them past it.
    slopes: Vec<f64>,
    surplus: Vec<f64>,
    tried: Vec<f64>,
    values: Vec<f64>,
    change: Vec<f64>,
    filled: Vec<i32>,
    started: Vec<f64>,
    rows: Vec<i32>,
    /// Within a solve together (Newton), per opening, what it passes at the heads the solve stands at, at the heads it tries, and with the one held cell whose slopes are measured nudged — each as the surpluses found it (Surplus) — and the pass of surpluses that last worked it out, and the pass under way: a flow both its sides ask in one pass is worked out once, and the slopes read the flows the surpluses found rather than asking again.
    at_standing: Vec<f64>,
    at_tried: Vec<f64>,
    at_nudged: Vec<f64>,
    flow_pass: Vec<i32>,
    pass: i32,
    /// In the step under way: each opening's share open (ShareOut) and the second it was worked out for; 1 for each cell whose water a pocket holds (SinkAir.Holding); and 1 for each cell whose push hangs on its own head alone (SinkAir.Alone).
    shares: Vec<f64>,
    shares_at: f64,
    holding: Vec<u8>,
    alone: Vec<u8>,
    g: f64,
    discharge: f64,
    /// What a step works in, kept from one to the next: the heads a held cell's openings pass at and the order the sweep takes the openings in (Sweep), and two cells' floors and ceilings as their common level is sought (Levelling).
    solved: Vec<f64>,
    order: Vec<i32>,
    breaks: Vec<f64>,
    /// The laws an opening passes water by.
    law: OpeningFlow,
}

impl SinkStepper {
    /// The other side of an opening to the sea or the sky: the water outside her.
    pub const OUTSIDE: i32 = -1;

    /// A cell is stiff (HoldStiff) when its wet openings, at the head across each but no more than StiffHead, would pass more in the step than StiffHead of its surface holds or than it has room for, and some opening has more than StillHead across it; or when it stands within the step's rise, at least OpeningFlow.LevelHead, of a sill it spills over, dry beyond, which the turning sweep would feed only every other step (#632). Metres.
    pub const STIFF_HEAD: f64 = 1.0;

    pub const STILL_HEAD: f64 = 5e-3;

    /// A held head is solved until the step's water on it is out by no more than SurplusTolerance m³ — a slip that stays in that cell's own water, never lost: cells held together by Newton's method in at most NewtonTries tries, each step halved at most Halvings times, slopes measured over Nudge metres; one alone by false position, to HeadTolerance metres in at most Tries tries, first Reach metres out where its slope cannot say how far.
    pub const SURPLUS_TOLERANCE: f64 = 1e-2;

    pub const NEWTON_TRIES: i32 = 25;

    pub const HALVINGS: i32 = 12;

    pub const NUDGE: f64 = 1e-7;

    pub const HEAD_TOLERANCE: f64 = 1e-9;

    pub const TRIES: i32 = 60;

    pub const REACH: f64 = 1e-3;

    /// How many times cells held together whose solve stalls are solved alone in turn.
    pub const IN_TURN: i32 = 20;

    /// The physics of a structure after a hit that did damage — its gash, the doors it jammed and the openings it found left open — under the sea's constants.
    pub fn new(
        structure: Arc<ShipStructure>,
        damage: Arc<HitDamage>,
        sea: Arc<SeaPhysics>,
    ) -> Self {
        let law = OpeningFlow::new(&sea);
        let hull = LevelHull::new(&structure.sections);
        let own_volume = structure.total_mass() / sea.sea_density;
        let rest = hull.height_of(own_volume);
        let plan = hull.waterplane(rest);
        let mut air = SinkAir::new(&sea);
        let shipped = ShippedWater::new(&structure, damage.wave_height, &sea);
        let motion = if sea.attitude {
            Some(Shared::new(ShipMotion::new(
                &structure,
                &sea,
                rest,
                damage.sea_depth,
            )))
        } else {
            None
        };

        let cells = structure.cells.len();
        let mut cell_names = vec![String::new(); cells];
        let mut capacity = vec![0.0; cells];
        let mut boxes = Vec::with_capacity(cells);
        for cell in 0..cells {
            let held_box = TiltedBox::of(&structure.cells[cell], &sea);
            cell_names[cell] = structure.cells[cell].name.clone();
            capacity[cell] = held_box.capacity();
            air.add_cell(
                &held_box,
                held_box.capacity(),
                structure.cells[cell].leak_area,
            );
            boxes.push(held_box);
        }

        let mut openings: Vec<ShipOpening> = structure.openings.clone();
        openings.extend(damage.openings.iter().cloned());
        let air = Shared::new(air);
        let failures = if sea.failures {
            Some(Shared::new(SinkFailures::new(
                structure.clone(),
                damage.clone(),
                sea.clone(),
                motion.clone(),
                air.clone(),
            )))
        } else {
            None
        };

        let mut compiled = SinkOpenings::default();
        {
            let mut held_air = air.borrow_mut();
            let mut watching = failures.as_ref().map(|failures| failures.borrow_mut());
            for opening in &openings {
                if opening.starts == OpeningStart::Shut && !damage.left_open.contains(&opening.name)
                {
                    continue;
                }

                compiled.add(
                    &structure,
                    opening,
                    &damage,
                    &mut held_air,
                    watching.as_deref_mut(),
                    false,
                );
            }

            if watching.is_some() {
                // Shut until they fail: after every other opening, so those keep their order.
                for opening in SinkFailures::shut(&structure, &damage) {
                    compiled.add(
                        &structure,
                        &opening,
                        &damage,
                        &mut held_air,
                        watching.as_deref_mut(),
                        true,
                    );
                }
            }
        }

        let count = compiled.names.len();
        let mut sided = vec![Vec::new(); cells];
        for (cell, found) in sided.iter_mut().enumerate() {
            for index in 0..count {
                if compiled.first[index] == cell as i32 || compiled.second[index] == cell as i32 {
                    found.push(index as i32);
                }
            }
        }

        let lifeboats = structure
            .fittings
            .iter()
            .filter(|fitting| fitting.kind == FittingKind::Lifeboat)
            .cloned()
            .collect();
        let mut made = SinkStepper {
            g: sea.gravity,
            discharge: sea.discharge,
            law,
            hull: Arc::new(hull),
            own_volume,
            rest,
            plan,
            motion,
            cell_names,
            boxes,
            floor: vec![0.0; cells],
            ceiling: vec![0.0; cells],
            area: vec![0.0; cells],
            capacity,
            turned: Vec::new(),
            names: compiled.names,
            kinds: compiled.kinds,
            first: compiled.first,
            second: compiled.second,
            in_floor: compiled.in_floor,
            middle: compiled.middle,
            half: compiled.half,
            flow_area: compiled.flow_area,
            shut_time: compiled.shut_time,
            bottom: vec![0.0; count],
            top: vec![0.0; count],
            size: vec![0.0; count],
            touching: vec![Vec::new(); cells],
            opened: vec![0.0; count],
            flows: vec![0.0; count * 2],
            flow_from: vec![0.0; count * 2],
            flow_to: vec![0.0; count * 2],
            flow_solve: vec![0; count * 2],
            flow_last: vec![0; count],
            at_standing: vec![0.0; count],
            at_tried: vec![0.0; count],
            at_nudged: vec![0.0; count],
            flow_pass: vec![0; count],
            shares: vec![0.0; count],
            shares_at: f64::NAN,
            solved: vec![0.0; cells],
            sided,
            held: vec![0; cells],
            rows: vec![0; cells],
            lifeboats,
            air,
            shipped,
            watch: None,
            watch_id: 0,
            held_cells: Vec::new(),
            give_to_hook: None,
            transfer_hook: None,
            solve_together_hook: None,
            failures,
            solves: 0,
            solving: 0,
            slopes: Vec::new(),
            surplus: Vec::new(),
            tried: Vec::new(),
            values: Vec::new(),
            change: Vec::new(),
            filled: Vec::new(),
            started: Vec::new(),
            pass: 0,
            holding: Vec::new(),
            alone: Vec::new(),
            order: Vec::new(),
            breaks: vec![0.0; 4],
            sea,
        };
        let opened = made.opened.clone();
        made.touch(&opened);
        made.air.borrow_mut().close(&made.touching);
        made.turn(&Attitude::level());
        made
    }

    /// Her state at the hit: no water in her, level, the sea where she rests.
    pub fn start(&mut self) -> FloodState {
        self.turn(&Attitude::level());
        let mut state = FloodState {
            water: vec![0.0; self.area.len()],
            heads: self.floor.clone(),
            moved: vec![0.0; self.names.len()],
            opened: vec![0.0; self.names.len()],
            sea: self.rest,
            next_step: self.sea.step_min,
            ..FloodState::default()
        };
        state.above = self.above(&state);
        self.air.borrow().start(&mut state);
        if let Some(failures) = &self.failures {
            failures.borrow_mut().start(&mut state);
        }

        state
    }

    /// The state after a state once the physics has taken the step it chooses (§5b.1): the one the state says to try, no longer than she can take with her stability lost (ShipMotion.SteadyStep), halved and taken again while it turns or sinks her more than a step may (SeaPhysics: StepListDeg, StepTrimDeg, StepSink) — never under StepMin — and the next one to try longer by as much as the turn left room for, at most twice, never over StepMax.
    /// C# `virtual`: see docs/sim-architecture.md (virtual methods).
    pub fn advance(&mut self, state: &FloodState) -> FloodState {
        if let Some(watch) = &self.watch {
            watch.borrow_mut().advancing = true;
        }

        let mut seconds = SimMath::clamp(state.next_step, self.sea.step_min, self.sea.step_max);
        if let Some(motion) = &self.motion {
            seconds = SimMath::clamp(
                motion.borrow_mut().steady_step(state),
                self.sea.step_min,
                seconds,
            );
        }

        let mut next = self.tried(state, seconds);
        let mut over = self.overshoot(state, &next, seconds);
        while over > 1.0 && seconds > self.sea.step_min {
            seconds = SimMath::max(seconds * 0.5, self.sea.step_min);
            next = self.tried(state, seconds);
            over = self.overshoot(state, &next, seconds);
        }

        let room = if over <= 0.45 { 2.0 } else { 0.9 / over };
        next.next_step = SimMath::clamp(seconds * room, self.sea.step_min, self.sea.step_max);
        if let Some(watch) = &self.watch {
            watch.borrow_mut().advancing = false;
        }

        next
    }

    /// How far the highest point of a state's hull stands over the sea, along the world's up: under it when negative.
    pub fn above(&self, state: &FloodState) -> f64 {
        match &self.motion {
            None => self.hull.top() - state.sea,
            Some(motion) => motion.borrow_mut().highest(&state.rotation, state.sea),
        }
    }

    /// The state seconds of physics after a state.
    /// C# `virtual`: see docs/sim-architecture.md (virtual methods).
    pub fn step(&mut self, state: &FloodState, seconds: f64) -> FloodState {
        if let Some(watch) = &self.watch {
            watch.borrow_mut().released = Vec::new();
        }

        self.turn(&state.rotation);
        if !same(&state.opened, &self.opened) {
            self.touch(&state.opened);
        }

        {
            let mut air = self.air.borrow_mut();
            air.begin(state, seconds);
            self.holding = air.holding().to_vec();
            self.alone = air.alone().to_vec();
        }

        self.shares_at = f64::NAN;
        self.shipped.begin(&state.rotation, state.sea);
        let mut next = state.clone();
        let mut heads = state.heads.clone();
        let sea = next.sea;
        let held = self.hold_stiff(state, &mut heads, sea, seconds);
        self.shipped
            .ship(&mut next, &mut heads, &self.held, &mut self.boxes, seconds);
        self.sweep(state, &mut next, &mut heads, sea, seconds);
        let mut full_held = vec![0u8; self.boxes.len()];
        for &cell in &held {
            let cell = cell as usize;

            // A full cell keeps the head it was held at — the push it passes on, where the
            // next step's solve starts — any other stands where its water does.
            if next.water[cell] < self.capacity[cell] || heads[cell] < self.ceiling[cell] {
                heads[cell] = self.boxes[cell].height(next.water[cell]);
            } else {
                full_held[cell] = 1;
            }

            self.held[cell] = 0;
        }

        next.heads = heads;
        next.seconds = state.seconds + seconds;
        next.steps = state.steps + 1;
        match self.motion.clone() {
            None => {
                next.sea = self.hull.settled(
                    state.sea,
                    self.own_volume + next.total(),
                    seconds,
                    self.plan,
                    &self.sea,
                );
            }
            Some(motion) => {
                let ceilings = self.ceiling.clone();
                motion
                    .borrow_mut()
                    .move_(state, &mut next, &mut self.boxes, seconds);
                let rotation = next.rotation.clone();
                self.turn(&rotation);
                for cell in 0..self.boxes.len() {
                    if full_held[cell] == 1 {
                        // Its push rides with its ceiling as she turns.
                        next.heads[cell] += self.ceiling[cell] - ceilings[cell];
                    } else {
                        next.heads[cell] = self.boxes[cell].height(next.water[cell]);
                    }
                }
            }
        }

        self.air.borrow().settle(&mut next);
        if let Some(failures) = self.failures.clone() {
            failures
                .borrow_mut()
                .follow(state, &mut next, seconds, self);
        }

        if let Some(watch) = self.watch.clone() {
            watch
                .borrow_mut()
                .stepped(self, state, &next, seconds, &self.held_cells, &self.shares);
        }

        next
    }

    /// Sweeps the openings of the next state, stepped seconds from a state, the sea at sea, in a fixed order turning round every step: each passes what it would at the heads standing, capped, its sides' heads following. Gives the heads it leaves.
    /// C# `virtual`: see docs/sim-architecture.md (virtual methods).
    pub fn sweep(
        &mut self,
        state: &FloodState,
        next: &mut FloodState,
        heads: &mut [f64],
        sea: f64,
        seconds: f64,
    ) {
        if let Some(watch) = self.watch.clone() {
            self.held_cells.clear();
            for cell in 0..self.held.len() {
                if self.held[cell] == 1 {
                    self.held_cells.push(cell as i32);
                }
            }

            let mut air = self.air.borrow_mut();
            let mut watch = watch.borrow_mut();
            watch.begun(
                self,
                &mut air,
                &self.shipped,
                &self.in_floor,
                &self.boxes,
                state,
            );
            watch.mark(&state.water);
            watch.mark(&next.water);
        }

        let count = self.names.len();

        // A held cell's openings pass what its solve said: the sweep's heads overfill a small one.
        let mut solved = std::mem::take(&mut self.solved);
        if solved.len() != heads.len() {
            solved = vec![0.0; heads.len()];
        }

        solved.copy_from_slice(heads);
        let mut order = std::mem::take(&mut self.order);
        order.clear();
        if state.steps % 2 == 0 {
            for index in 0..count {
                order.push(index as i32);
            }
        } else {
            for index in (0..count).rev() {
                order.push(index as i32);
            }
        }

        let mut at = 0;
        let mut waiting = 0;
        while at < order.len() {
            let index = order[at] as usize;
            at += 1;

            // Dry on both sides below it: nothing to pass, and nothing worth a call.
            let first = self.first[index];
            let second = self.second[index];
            let by_held = (first >= 0 && self.held[first as usize] == 1)
                || (second >= 0 && self.held[second as usize] == 1);
            let standing: &[f64] = if by_held { &solved } else { heads };
            if (if first == Self::OUTSIDE {
                sea
            } else {
                standing[first as usize]
            }) <= self.bottom[index]
                && (if second == Self::OUTSIDE {
                    sea
                } else {
                    standing[second as usize]
                }) <= self.bottom[index]
            {
                next.moved[index] = 0.0;
                continue;
            }

            let mut amount = self.transfer(
                index as i32,
                standing,
                sea,
                state.seconds,
                seconds,
                Some(heads),
            );

            // A held cell gives no more than it holds once all else that can has passed in (caps may
            // keep some back): short, its flow waits until every flow waiting has, since one passed.
            let giver = if amount > 0.0 { first } else { second };
            if giver != Self::OUTSIDE && by_held {
                let holds = SimMath::max(next.water[giver as usize], 0.0);
                if SimMath::abs(amount) > holds && (at <= count || waiting < order.len() - at) {
                    order.push(index as i32);
                    waiting += 1;
                    continue;
                }

                amount = SimMath::clamp(amount, -holds, holds);
            }

            next.moved[index] = amount;
            if amount == 0.0 {
                continue;
            }

            waiting = 0;
            self.give_to(first, -amount, next, heads);
            self.give_to(second, amount, next, heads);
        }

        self.solved = solved;
        self.order = order;
        if let Some(watch) = &self.watch {
            watch.borrow_mut().mark(&next.water);
        }
    }

    /// Gives a side — a cell, or the sea's account — an amount in m³ of a state's water, keeping its head in heads unless the step holds it.
    /// C# `virtual`: see docs/sim-architecture.md (virtual methods).
    pub fn give_to(&mut self, side: i32, amount: f64, state: &mut FloodState, heads: &mut [f64]) {
        self.give_to_base(side, amount, state, heads);
        if let Some(hook) = &self.give_to_hook {
            (hook.0)(side, amount, state, heads);
        }
    }

    fn give_to_base(&mut self, side: i32, amount: f64, state: &mut FloodState, heads: &mut [f64]) {
        if side == Self::OUTSIDE {
            state.sea_given -= amount;
            return;
        }

        let side = side as usize;
        state.water[side] += amount;
        if self.held[side] == 0 {
            heads[side] = self.boxes[side].height(state.water[side]);
        }
    }

    /// Lets go of a group, whose solve together did not close: each cell's head where its water stands, for the capped sweep to move — but a cell holding squeezed air, which the sweep would set chattering (R22), is solved alone in turn instead, the heads let go and solved before it standing. Only those: cells solved alone in turn level with one another each step, what one should have passed on left in its own water, past what its box holds.
    /// C# `virtual`: see docs/sim-architecture.md (virtual methods).
    pub fn release(
        &mut self,
        group: &[i32],
        state: &FloodState,
        heads: &mut [f64],
        sea: f64,
        seconds: f64,
    ) {
        if let Some(watch) = &self.watch {
            watch.borrow_mut().released.extend_from_slice(group);
        }

        for &cell in group {
            if !self.air.borrow().holds(cell) {
                let cell = cell as usize;
                self.held[cell] = 0;
                heads[cell] = self.boxes[cell].height(state.water[cell]);
            }
        }

        for &cell in group {
            if self.air.borrow().holds(cell) {
                let cell = cell as usize;
                let balanced =
                    self.balanced(cell, state.water[cell], heads, sea, state.seconds, seconds);
                heads[cell] = balanced;
            }
        }
    }

    /// Solves the heads of the held cells together in heads — each, as in Balanced, where what the step of seconds passes into it is what lifts its water to that head — by Newton's method on all of them at once, the slopes measured by nudging each head, every step halved until it brings the largest surplus down: one held cell's head pins its neighbour's, so a pair joined wide under water moves as one, which solving them in turn would only creep towards. Where it stalls — a stiff group of full cells beside a squeezed pocket, its slopes lying — they creep: solved alone in turn up to InTurn times, then by Newton's method again from there (#632). Whether every surplus came within SurplusTolerance. A flow asked again at the same heads is not worked out again (Transfer).
    /// C# `virtual`: see docs/sim-architecture.md (virtual methods).
    pub fn solve_together(
        &mut self,
        held: &[i32],
        state: &FloodState,
        heads: &mut [f64],
        sea: f64,
        seconds: f64,
    ) -> bool {
        if let Some(hook) = &self.solve_together_hook {
            return (hook.0)(held, state, heads, sea, seconds);
        }

        self.solves += 1;
        self.solving = self.solves;
        let mut solved = self.newton(held, state, heads, sea, seconds);
        let sweeps = if solved { 0 } else { Self::IN_TURN };
        for _ in 0..sweeps {
            for &cell in held {
                let cell = cell as usize;
                let balanced =
                    self.balanced(cell, state.water[cell], heads, sea, state.seconds, seconds);
                heads[cell] = balanced;
            }

            let found = self.surpluses(held, state, heads, sea, seconds);
            solved = LinearSystem::largest(&found) <= Self::SURPLUS_TOLERANCE;
            if solved {
                break;
            }
        }

        solved = solved || self.newton(held, state, heads, sea, seconds);
        self.solving = 0;
        solved
    }

    /// How high the water of a cell holding water m³ stands: from its floor up while it has a surface; once it is full, over its ceiling as though it had a thin surface there of full_surface of its own (§5b.1), so the push of the water behind it passes on.
    pub fn head(&self, cell: i32, water: f64) -> f64 {
        // The box's caches are its own to fill; its answers hang on its attitude alone.
        self.boxes[cell as usize].clone().height(water)
    }

    /// The water a cell holds with its head at a height, in m³.
    pub fn volume_at(&self, cell: i32, height: f64) -> f64 {
        self.boxes[cell as usize].clone().volume(height)
    }

    /// The sea's height up her at rest with no water in her, and the top of everything enclosed: wholly under once the sea stands over it.
    pub fn rest(&self) -> f64 {
        self.rest
    }

    pub fn top(&self) -> f64 {
        self.hull.top()
    }

    /// Its number to its watch (FloodWatch.Enlist).
    pub fn watch_id(&self) -> i32 {
        self.watch_id
    }

    pub fn cell_name(&self, cell: i32) -> String {
        self.cell_names[cell as usize].clone()
    }

    pub fn floor_of(&self, cell: i32) -> f64 {
        self.floor[cell as usize]
    }

    pub fn ceiling_of(&self, cell: i32) -> f64 {
        self.ceiling[cell as usize]
    }

    /// Every cell's floor, ceiling (FloorOf, CeilingOf) and capacity, and every opening's sill (SillOf), by index, at the attitude it stands turned to: what a loop over them all reads (SinkFailures, BakePiece.gaps_of).
    pub fn floors(&self) -> &[f64] {
        &self.floor
    }

    pub fn ceilings(&self) -> &[f64] {
        &self.ceiling
    }

    pub fn capacities(&self) -> &[f64] {
        &self.capacity
    }

    pub fn sills(&self) -> &[f64] {
        &self.bottom
    }

    /// The water a cell holds full, at any attitude, in m³.
    pub fn capacity_of(&self, cell: i32) -> f64 {
        self.capacity[cell as usize]
    }

    /// Every cell's pocket's pressure at a state, in metres of sea over nothing, or 0 for a cell holding none (SinkAir.Pressures).
    pub fn pressures(&mut self, state: &FloodState) -> Vec<f64> {
        self.turn(&state.rotation);
        let mut air = self.air.borrow_mut();
        air.begin(state, 0.0);
        self.holding = air.holding().to_vec();
        self.alone = air.alone().to_vec();
        air.pressures(state)
    }

    /// The highest top of a cell's openings at the attitude last turned to: once its water passes it, its air is trapped (SinkAir.HighestTop).
    pub fn highest_top(&self, cell: i32) -> f64 {
        self.air.borrow().highest_top(cell)
    }

    /// What gives way in her, or null without the failures stage.
    pub fn failures(&self) -> Option<Shared<SinkFailures>> {
        self.failures.clone()
    }

    /// Its watch (C#'s WatchedStepper.Watch), or none for a stepper not watched.
    pub fn watch(&self) -> Option<Shared<FloodWatch>> {
        self.watch.clone()
    }

    /// Hands every step it takes from now on to a watch, which gives it a number of its own
    /// (FloodWatch.Enlist): what WatchedStepper's constructor and a break's pieces (HullBreak,
    /// which share their parent's watch) do.
    pub fn set_watch(&mut self, watch: Shared<FloodWatch>) {
        self.watch_id = watch.borrow_mut().enlist();
        self.watch = Some(watch);
    }

    /// Whether a state's hull rests on the bottom (Seabed); never without the attitude stage.
    pub fn grounded(&self, state: &FloodState) -> bool {
        match &self.motion {
            Some(motion) => motion.borrow_mut().grounded(&state.rotation, state.sea),
            None => false,
        }
    }

    /// The physics second the last door the ship shuts is shut.
    pub fn last_door(&self) -> f64 {
        let mut last = 0.0;
        for &shut_time in &self.shut_time {
            last = SimMath::max(last, shut_time);
        }

        last
    }

    /// Her lifeboats, in her fittings' order.
    pub fn lifeboats(&self) -> &[ShipFitting] {
        &self.lifeboats
    }

    /// The openings water can pass, in the order the stepper sweeps them, by name.
    pub fn opening_names(&self) -> &[String] {
        &self.names
    }

    pub fn opening_kind(&self, index: i32) -> ship_opening::OpeningKind {
        ship_opening::OpeningKind::from_i32(self.kinds[index as usize]).expect("an opening's kind")
    }

    /// An opening's two sides, each a cell or Outside, and its sill: its bottom's height at the attitude last turned to.
    pub fn opening_sides(&self, index: i32) -> Vec2i {
        Vec2i::new(self.first[index as usize], self.second[index as usize])
    }

    pub fn sill_of(&self, index: i32) -> f64 {
        self.bottom[index as usize]
    }

    /// The water that passes an opening in seconds from since seconds after the hit, with the cells' heads heads and the sea at sea: positive from its first side to its second. A side whose air is trapped pushes as though its water stood higher by its pocket's pressure (SinkAir.Lift) — its water covers the opening, or its air would not be trapped. Solved over the step where the flow has a closed form with the two sides' surfaces held — under water on both sides, over a sill, falling through a floor — else the flow now times the step; and never more than levels the two sides, nor — from a held side into a cell not held — fills that cell past its box higher than they level as following, the sweep's heads, stands them. Within a solve together, a flow asked again at the same two heads is the one worked out the first time (_flows).
    /// C# defaults: following = null.
    /// C# `virtual`: see docs/sim-architecture.md (virtual methods).
    pub fn transfer(
        &mut self,
        index: i32,
        heads: &[f64],
        sea: f64,
        since: f64,
        seconds: f64,
        following: Option<&[f64]>,
    ) -> f64 {
        let amount = self.transfer_base(index, heads, sea, since, seconds, following);
        match &self.transfer_hook {
            None => amount,
            Some(hook) => (hook.0)(index, amount),
        }
    }

    fn transfer_base(
        &mut self,
        index: i32,
        heads: &[f64],
        sea: f64,
        since: f64,
        seconds: f64,
        following: Option<&[f64]>,
    ) -> f64 {
        let index = index as usize;
        let first = self.first[index];
        let second = self.second[index];
        let mut first_head = if first == Self::OUTSIDE {
            sea
        } else {
            heads[first as usize]
        };
        let mut second_head = if second == Self::OUTSIDE {
            sea
        } else {
            heads[second as usize]
        };
        let bottom = self.bottom[index];
        if first_head <= bottom && second_head <= bottom {
            return 0.0;
        }

        // A pocket's push hangs on every head of its cells: worked out again each time.
        let mut kept =
            self.solving != 0 && (first == Self::OUTSIDE || self.alone[first as usize] == 1);
        kept = kept && (second == Self::OUTSIDE || self.alone[second as usize] == 1);
        if kept {
            for at in (index * 2)..((index * 2) + 2) {
                if self.flow_from[at] == first_head
                    && self.flow_to[at] == second_head
                    && self.flow_solve[at] == self.solving
                {
                    self.flow_last[index] = (at - (index * 2)) as u8;
                    return self.flows[at];
                }
            }
        }

        let from = first_head;
        let to = second_head;
        if since != self.shares_at {
            self.share_out(since);
        }

        let share = self.shares[index];
        if share <= 0.0 {
            return 0.0;
        }

        let size = self.size[index] * share;

        // Only a pocket holding its water lifts a push (SinkAir.Lift).
        let mut first_lift = 0.0;
        if first != Self::OUTSIDE && self.holding[first as usize] == 1 {
            first_lift = self.air.borrow_mut().lift(first, second, heads);
        }

        let mut second_lift = 0.0;
        if second != Self::OUTSIDE && self.holding[second as usize] == 1 {
            second_lift = self.air.borrow_mut().lift(second, first, heads);
        }

        first_head += first_lift;
        second_head += second_lift;
        if first_head <= bottom && second_head <= bottom {
            // A pocket's suction holds both pushes under the sill.
            return 0.0;
        }

        if self.in_floor[index] == 1 {
            // Over the hole, water stands no lower than the hole.
            second_head = SimMath::max(second_head, bottom);
        }

        let forward = first_head > second_head;
        let up = if forward { first } else { second };
        let down = if forward { second } else { first };
        let high = SimMath::max(first_head, second_head);
        let low = SimMath::min(first_head, second_head);

        // How much each side's head moves per m³ it gives or takes while it has a surface:
        // the sea's never moves, nor a held full cell's within its step.
        let up_held = up == Self::OUTSIDE || self.held[up as usize] == 1;
        let down_held = down == Self::OUTSIDE || self.held[down as usize] == 1;
        let give = if up_held {
            0.0
        } else {
            1.0 / self.area[up as usize]
        };
        let mut amount;
        if self.in_floor[index] == 1 {
            if first_head >= bottom {
                // The cell under the hole reaches it: an orifice between the two sides.
                let gives = give
                    + (if down_held {
                        0.0
                    } else {
                        1.0 / self.area[down as usize]
                    });
                amount = self.law.orifice(size, high - low, gives, seconds);
            } else {
                // Water falls through it at the rate the depth over it drives.
                amount = self.law.orifice(size, high - bottom, give, seconds);
            }
        } else {
            let top = self.top[index];
            if low >= top {
                let gives = give
                    + (if down_held {
                        0.0
                    } else {
                        1.0 / self.area[down as usize]
                    });
                amount = self
                    .law
                    .orifice(size * (top - bottom), high - low, gives, seconds);
            } else if low <= bottom && high <= top {
                amount = self.law.weir(size, high - bottom, give, seconds);
            } else {
                amount = self.law.wall_flow(size, bottom, top, high, low) * seconds;
            }
        }

        if up_held && down_held {
            // Between two held sides the step's flow is the whole answer (Levelling).
            amount = SimMath::min(amount, f64::INFINITY);
        } else {
            let mut lifted = first_lift - second_lift;
            lifted = if forward { lifted } else { -lifted };
            let mut most = self.levelling(up, down, heads, sea, bottom, lifted);
            if let Some(following) = following {
                if up_held {
                    // Past its box, no higher than the held side's push where the sweep brought it.
                    let down = down as usize;
                    let room = self.capacity[down] - self.boxes[down].volume(following[down]);
                    most = SimMath::min(
                        most,
                        SimMath::max(
                            self.levelling(up, down as i32, following, sea, bottom, lifted),
                            room,
                        ),
                    );
                }
            }

            amount = SimMath::min(amount, most);
        }

        let passed = if forward { amount } else { -amount };
        if kept {
            // Over the one not asked last: a nudge keeps the flow at the solve's heads.
            self.flow_last[index] = 1 - self.flow_last[index];
            let at = (index * 2) + self.flow_last[index] as usize;
            self.flows[at] = passed;
            self.flow_from[at] = from;
            self.flow_to[at] = to;
            self.flow_solve[at] = self.solving;
        }

        passed
    }

    fn tried(&mut self, state: &FloodState, seconds: f64) -> FloodState {
        let mut next = self.step(state, seconds);
        next.above = self.above(&next);
        next
    }

    fn overshoot(&self, state: &FloodState, next: &FloodState, seconds: f64) -> f64 {
        if self.motion.is_none() {
            return SimMath::abs(next.sea - state.sea) / self.sea.step_sink;
        }

        let degree = SimMath::PI / 180.0;
        let mut over = SimMath::max(
            SimMath::abs(next.roll_rate) * seconds / (self.sea.step_list_deg * degree),
            SimMath::abs(next.pitch_rate) * seconds / (self.sea.step_trim_deg * degree),
        );
        if next.above > 0.0 {
            over = SimMath::max(
                over,
                SimMath::abs(next.heave_rate) * seconds / self.sea.step_sink,
            );
        }

        over
    }

    fn turn(&mut self, rotation: &[f64]) {
        if same(rotation, &self.turned) {
            return;
        }

        self.turned = rotation.to_vec();
        let up = Attitude::up(rotation);
        for cell in 0..self.boxes.len() {
            let held_box = &mut self.boxes[cell];
            held_box.turn(up[0], up[1], up[2]);
            self.floor[cell] = held_box.bottom();
            self.ceiling[cell] = held_box.top();
            self.area[cell] = held_box.capacity() / (held_box.top() - held_box.bottom());
        }

        let mut air = self.air.borrow_mut();
        air.turn_boxes(up[0], up[1], up[2]);
        for index in 0..self.names.len() {
            let at = index * 3;
            let middle = (up[0] * self.middle[at])
                + (up[1] * self.middle[at + 1])
                + (up[2] * self.middle[at + 2]);
            let reach = (SimMath::abs(up[0]) * self.half[at])
                + (SimMath::abs(up[1]) * self.half[at + 1])
                + (SimMath::abs(up[2]) * self.half[at + 2]);
            air.turned(index as i32, middle + reach, &up);
            if self.in_floor[index] == 1 {
                self.bottom[index] = middle;
                self.top[index] = middle;
                self.size[index] = self.flow_area[index];
            } else {
                self.bottom[index] = middle - reach;
                self.top[index] = middle + reach;
                self.size[index] = self.flow_area[index] / (reach * 2.0);
            }
        }
    }

    /// C# keeps the state's own array (and SinkAir the stepper's touching): here copies,
    /// the air's touching set again with the stepper's.
    fn touch(&mut self, opened: &[f64]) {
        self.opened = opened.to_vec();
        let mut touching = Vec::new();
        for cell in 0..self.boxes.len() {
            touching.clear();
            for &index in &self.sided[cell] {
                if self.shut_time[index as usize] >= 0.0 || opened[index as usize] > 0.0 {
                    touching.push(index);
                }
            }

            self.touching[cell] = touching.clone();
        }

        self.air.borrow_mut().touch(&self.touching);
    }

    fn hold_stiff(
        &mut self,
        state: &FloodState,
        heads: &mut [f64],
        sea: f64,
        seconds: f64,
    ) -> Vec<i32> {
        let per_metre = self.discharge * SimMath::sqrt(2.0 * self.g * Self::STIFF_HEAD) * seconds;
        if state.seconds != self.shares_at {
            self.share_out(state.seconds);
        }

        let held = self.stiff(state, heads, sea, per_metre);
        for group in self.groups(&held, heads) {
            if group.len() == 1 {
                let cell = group[0] as usize;
                let balanced =
                    self.balanced(cell, state.water[cell], heads, sea, state.seconds, seconds);
                heads[cell] = balanced;
            } else if !self.solve_together(&group, state, heads, sea, seconds) {
                self.release(&group, state, heads, sea, seconds);
            }
        }

        let mut kept = Vec::new();
        for &cell in &held {
            if self.held[cell as usize] == 1 {
                kept.push(cell);
            }
        }

        kept
    }

    fn stiff(&mut self, state: &FloodState, heads: &[f64], sea: f64, per_metre: f64) -> Vec<i32> {
        let mut held = Vec::new();
        let air = self.air.borrow();
        for cell in 0..self.area.len() {
            let room = SimMath::min(
                self.area[cell] * Self::STIFF_HEAD,
                self.capacity[cell] - state.water[cell],
            );
            let trapped = air.holds(cell as i32);
            if self.shipped.ships(cell as i32, heads[cell]) {
                held.push(cell as i32);
                self.held[cell] = 1;
                continue;
            }

            if !trapped && state.water[cell] <= 0.0 {
                continue;
            }

            let mut passes = 0.0;
            let mut moving = false;
            let own = heads[cell];
            let mut near = f64::INFINITY;
            for &index in &self.touching[cell] {
                let index = index as usize;
                let other = if self.first[index] == cell as i32 {
                    self.second[index]
                } else {
                    self.first[index]
                };
                let beyond = if other == Self::OUTSIDE {
                    sea
                } else {
                    heads[other as usize]
                };
                let bottom = self.bottom[index];
                let share = self.shares[index];
                let spills = share > 0.0 && beyond <= bottom;
                if spills && (self.in_floor[index] == 0 || other == self.first[index]) {
                    near = SimMath::min(near, SimMath::abs(own - bottom));
                }

                if own <= bottom && beyond <= bottom {
                    continue;
                }

                let across = SimMath::abs(SimMath::max(beyond, bottom) - SimMath::max(own, bottom));
                passes += self.flow_area[index]
                    * share
                    * SimMath::sqrt(SimMath::min(across, Self::STIFF_HEAD) / Self::STIFF_HEAD);

                // Squeezed air moves water however level the two stand.
                moving = moving || (share > 0.0 && (trapped || across > Self::STILL_HEAD));
            }

            let moves = passes * per_metre;
            near -= SimMath::max(moves / self.area[cell], OpeningFlow::LEVEL_HEAD);
            if moving && (trapped || moves > room || near <= 0.0) {
                held.push(cell as i32);
                self.held[cell] = 1;
            }
        }

        let mut at = 0;
        while at < held.len() {
            let cell = held[at] as usize;
            at += 1;
            for &index in &self.touching[cell] {
                let index = index as usize;
                let other = if self.first[index] == cell as i32 {
                    self.second[index]
                } else {
                    self.first[index]
                };
                if other == Self::OUTSIDE
                    || self.held[other as usize] == 1
                    || state.water[other as usize] < self.capacity[other as usize]
                {
                    continue;
                }

                if heads[cell] <= self.bottom[index] && heads[other as usize] <= self.bottom[index]
                {
                    continue;
                }

                held.push(other);
                self.held[other as usize] = 1;
            }
        }

        held
    }

    fn groups(&self, held: &[i32], heads: &[f64]) -> Vec<Vec<i32>> {
        let mut found = Vec::new();
        let mut placed = vec![0u8; self.area.len()];
        let mut group: Vec<i32> = Vec::new();
        let air = self.air.borrow();
        for &first in held {
            if placed[first as usize] == 1 {
                continue;
            }

            group.clear();
            group.push(first);
            placed[first as usize] = 1;
            let mut at = 0;
            while at < group.len() {
                let cell = group[at] as usize;
                at += 1;
                for &index in &self.touching[cell] {
                    let index = index as usize;
                    let other = if self.first[index] == cell as i32 {
                        self.second[index]
                    } else {
                        self.first[index]
                    };
                    if other == Self::OUTSIDE
                        || self.held[other as usize] == 0
                        || placed[other as usize] == 1
                    {
                        continue;
                    }

                    let bottom = self.bottom[index];
                    if heads[cell] <= bottom && heads[other as usize] <= bottom {
                        continue;
                    }

                    group.push(other);
                    placed[other as usize] = 1;
                }

                for other in air.members(cell as i32) {
                    if self.held[other as usize] == 1 && placed[other as usize] == 0 {
                        group.push(other);
                        placed[other as usize] = 1;
                    }
                }
            }

            found.push(group.clone());
        }

        found
    }

    fn newton(
        &mut self,
        held: &[i32],
        state: &FloodState,
        heads: &mut [f64],
        sea: f64,
        seconds: f64,
    ) -> bool {
        let count = held.len();
        if self.surplus.len() < count {
            self.slopes = vec![0.0; count * count];
            self.surplus = vec![0.0; count];
            self.tried = vec![0.0; count];
            self.values = vec![0.0; count];
            self.change = vec![0.0; count];
            self.filled = vec![0; count];
            self.started = vec![0.0; count];
        }

        let mut buffers = NewtonBuffers {
            standing: std::mem::take(&mut self.at_standing),
            tried_flows: std::mem::take(&mut self.at_tried),
            nudged: std::mem::take(&mut self.at_nudged),
            surplus: std::mem::take(&mut self.surplus),
            tried: std::mem::take(&mut self.tried),
            slopes: std::mem::take(&mut self.slopes),
            values: std::mem::take(&mut self.values),
            change: std::mem::take(&mut self.change),
            filled: std::mem::take(&mut self.filled),
            started: std::mem::take(&mut self.started),
        };
        let solved = self.newton_with(held, state, heads, sea, seconds, &mut buffers);
        self.at_standing = buffers.standing;
        self.at_tried = buffers.tried_flows;
        self.at_nudged = buffers.nudged;
        self.surplus = buffers.surplus;
        self.tried = buffers.tried;
        self.slopes = buffers.slopes;
        self.values = buffers.values;
        self.change = buffers.change;
        self.filled = buffers.filled;
        self.started = buffers.started;
        solved
    }

    #[allow(clippy::too_many_arguments)]
    fn newton_with(
        &mut self,
        held: &[i32],
        state: &FloodState,
        heads: &mut [f64],
        sea: f64,
        seconds: f64,
        buffers: &mut NewtonBuffers,
    ) -> bool {
        let count = held.len();
        let since = state.seconds;
        self.rows.fill(-1);
        let mut highest = sea;
        for (row, &cell) in held.iter().enumerate() {
            self.rows[cell as usize] = row as i32;
            highest = SimMath::max(highest, self.shipped.highest(cell));
        }

        for &at in heads.iter() {
            highest = SimMath::max(highest, at);
        }

        let NewtonBuffers {
            standing,
            tried_flows,
            nudged: nudged_flows,
            surplus,
            tried,
            slopes,
            values,
            change,
            filled,
            started,
        } = buffers;
        self.surpluses_into(
            surplus,
            held,
            state,
            heads,
            sea,
            seconds,
            Some(&mut *standing),
        );
        let mut worst = LinearSystem::largest_count(surplus, count as i32);
        for _ in 0..Self::NEWTON_TRIES {
            if worst <= Self::SURPLUS_TOLERANCE {
                return true;
            }

            slopes[..count * count].fill(0.0);
            for column in 0..count {
                let cell = held[column] as usize;
                let was = heads[cell];
                heads[cell] = was + Self::NUDGE;
                self.next_pass();
                let nudged_head = heads[cell];
                slopes[(column * count) + column] = (self.surplus_of(
                    cell,
                    nudged_head,
                    state.water[cell],
                    heads,
                    sea,
                    since,
                    seconds,
                    Some(&mut *nudged_flows),
                ) - surplus[column])
                    / Self::NUDGE;
                if self.alone[cell] == 0 {
                    // Its pocket's pressure, which another cell shares (SinkAir.Alone), moves the
                    // water at every opening the pocket's cells touch: every surplus it reaches
                    // (SinkAir.Reached) by nudging — any other stands as it was, to the last bit.
                    let reached = self.air.borrow().reached(cell as i32);
                    for row in 0..count {
                        if row == column || reached[held[row] as usize] == 0 {
                            continue;
                        }

                        let other = held[row] as usize;
                        let nudged = self.surplus_of(
                            other,
                            heads[other],
                            state.water[other],
                            heads,
                            sea,
                            since,
                            seconds,
                            None,
                        );
                        slopes[(row * count) + column] = (nudged - surplus[row]) / Self::NUDGE;
                    }

                    heads[cell] = was;
                    continue;
                }

                for &index in &self.touching[cell] {
                    let index = index as usize;
                    let other = if self.first[index] == cell as i32 {
                        self.second[index]
                    } else {
                        self.first[index]
                    };
                    if other == Self::OUTSIDE || self.rows[other as usize] < 0 {
                        continue;
                    }

                    // Only what passes between the two moves the other's surplus: as the
                    // surpluses found it, nudged and standing.
                    let nudged = nudged_flows[index];
                    let before = standing[index];
                    let into_other = if self.second[index] == other {
                        1.0
                    } else {
                        -1.0
                    };
                    slopes[(self.rows[other as usize] as usize * count) + column] +=
                        into_other * (nudged - before) / Self::NUDGE;
                }

                heads[cell] = was;
            }

            values[..count].copy_from_slice(&surplus[..count]);
            LinearSystem::solve(slopes, values, count as i32, filled, change);
            for row in 0..count {
                started[row] = heads[held[row] as usize];
            }

            let mut share = 1.0;
            let mut improved = false;
            for _ in 0..Self::HALVINGS {
                for row in 0..count {
                    let cell = held[row] as usize;
                    heads[cell] = SimMath::clamp(
                        started[row] - (share * change[row]),
                        self.floor[cell],
                        highest,
                    );
                }

                self.surpluses_into(
                    tried,
                    held,
                    state,
                    heads,
                    sea,
                    seconds,
                    Some(&mut *tried_flows),
                );
                let tried_worst = LinearSystem::largest_count(tried, count as i32);
                if tried_worst < worst {
                    // The surpluses tried, and their flows, are those it stands at now, and the
                    // last ones' places the next try's.
                    std::mem::swap(surplus, tried);
                    std::mem::swap(standing, tried_flows);
                    worst = tried_worst;
                    improved = true;
                    break;
                }

                share *= 0.5;
            }

            if !improved {
                for row in 0..count {
                    heads[held[row] as usize] = started[row];
                }

                return false;
            }
        }

        worst <= Self::SURPLUS_TOLERANCE
    }

    fn surpluses(
        &mut self,
        held: &[i32],
        state: &FloodState,
        heads: &mut [f64],
        sea: f64,
        seconds: f64,
    ) -> Vec<f64> {
        let mut found = vec![0.0; held.len()];
        self.surpluses_into(&mut found, held, state, heads, sea, seconds, None);
        found
    }

    #[allow(clippy::too_many_arguments)]
    fn surpluses_into(
        &mut self,
        found: &mut [f64],
        held: &[i32],
        state: &FloodState,
        heads: &mut [f64],
        sea: f64,
        seconds: f64,
        mut flows: Option<&mut Vec<f64>>,
    ) {
        if flows.is_some() {
            self.next_pass();
        }

        for at in 0..held.len() {
            let cell = held[at] as usize;
            found[at] = self.surplus_of(
                cell,
                heads[cell],
                state.water[cell],
                heads,
                sea,
                state.seconds,
                seconds,
                flows.as_deref_mut(),
            );
        }
    }

    fn next_pass(&mut self) {
        self.pass += 1;
        if self.pass == i32::MAX {
            self.flow_pass.fill(0);
            self.pass = 1;
        }
    }

    fn balanced(
        &mut self,
        cell: usize,
        water: f64,
        heads: &mut [f64],
        sea: f64,
        since: f64,
        seconds: f64,
    ) -> f64 {
        let low = self.floor[cell];
        let mut high = SimMath::max(
            self.boxes[cell].height(water),
            self.shipped.highest(cell as i32),
        );
        for &index in &self.touching[cell] {
            let index = index as usize;
            let other = if self.first[index] == cell as i32 {
                self.second[index]
            } else {
                self.first[index]
            };
            high = SimMath::max(
                high,
                if other == Self::OUTSIDE {
                    sea
                } else {
                    heads[other as usize]
                },
            );
        }

        let start = SimMath::clamp(heads[cell], low, high);
        let at_start = self.surplus_of(cell, start, water, heads, sea, since, seconds, None);
        if SimMath::abs(at_start) <= Self::SURPLUS_TOLERANCE {
            return start;
        }

        // First as far as its slope there says the surplus runs out, then out from where it
        // stood, further each time, until the surplus turns.
        let rising = at_start > 0.0;
        let end = if rising { high } else { low };
        let slope = (self.surplus_of(
            cell,
            start + Self::NUDGE,
            water,
            heads,
            sea,
            since,
            seconds,
            None,
        ) - at_start)
            / Self::NUDGE;
        let mut reach = if slope < 0.0 {
            SimMath::abs(at_start / slope)
        } else {
            Self::REACH
        };
        let mut near = start;
        let mut at_near = at_start;
        let mut far = start;
        let mut at_far = at_start;
        while at_far * at_start > 0.0 {
            if far == end {
                return end;
            }

            near = far;
            at_near = at_far;
            far = if rising {
                SimMath::min(near + reach, high)
            } else {
                SimMath::max(near - reach, low)
            };
            at_far = self.surplus_of(cell, far, water, heads, sea, since, seconds, None);
            if SimMath::abs(at_far) <= Self::SURPLUS_TOLERANCE {
                return far;
            }

            reach *= 4.0;
        }

        let mut at_low = if rising { at_near } else { at_far };
        let mut at_high = if rising { at_far } else { at_near };
        let mut low = if rising { near } else { far };
        let mut high = if rising { far } else { near };
        let mut kept = 0;
        for _ in 0..Self::TRIES {
            if high - low <= Self::HEAD_TOLERANCE {
                break;
            }

            let at = low + ((high - low) * at_low / (at_low - at_high));
            let surplus = self.surplus_of(cell, at, water, heads, sea, since, seconds, None);
            if SimMath::abs(surplus) <= Self::SURPLUS_TOLERANCE {
                return at;
            }

            // Illinois: an end kept twice running counts for half, so both ends close in.
            if surplus > 0.0 {
                low = at;
                at_low = surplus;
                if kept == 1 {
                    at_high *= 0.5;
                }

                kept = 1;
            } else {
                high = at;
                at_high = surplus;
                if kept == -1 {
                    at_low *= 0.5;
                }

                kept = -1;
            }
        }

        low + ((high - low) * at_low / (at_low - at_high))
    }

    #[allow(clippy::too_many_arguments)]
    fn surplus_of(
        &mut self,
        cell: usize,
        at: f64,
        water: f64,
        heads: &mut [f64],
        sea: f64,
        since: f64,
        seconds: f64,
        mut flows: Option<&mut Vec<f64>>,
    ) -> f64 {
        let was = heads[cell];
        heads[cell] = at;
        let mut into = 0.0;
        for touched in 0..self.touching[cell].len() {
            let index = self.touching[cell][touched] as usize;
            let other = if self.first[index] == cell as i32 {
                self.second[index]
            } else {
                self.first[index]
            };
            let bottom = self.bottom[index];
            if at <= bottom
                && (if other == Self::OUTSIDE {
                    sea
                } else {
                    heads[other as usize]
                }) <= bottom
            {
                if let Some(flows) = flows.as_deref_mut() {
                    flows[index] = 0.0;
                }

                continue;
            }

            let amount = match flows.as_deref_mut() {
                None => self.transfer(index as i32, heads, sea, since, seconds, None),
                Some(flows) => {
                    if self.flow_pass[index] == self.pass {
                        flows[index]
                    } else {
                        let amount = self.transfer(index as i32, heads, sea, since, seconds, None);
                        flows[index] = amount;
                        self.flow_pass[index] = self.pass;
                        amount
                    }
                }
            };
            into += if self.second[index] == cell as i32 {
                amount
            } else {
                -amount
            };
        }

        // A full well is the sea's own: nothing comes over its edges (ShippedWater.Ship).
        if water < self.capacity[cell] {
            into += ShippedWater::into(&self.shipped, cell as i32, at) * seconds;
        }

        heads[cell] = was;
        into - (self.boxes[cell].volume(at) - water)
    }

    fn share_out(&mut self, since: f64) {
        self.shares_at = since;
        for index in 0..self.names.len() {
            self.shares[index] =
                SinkOpenings::open_share(self.shut_time[index], since, self.opened[index]);
        }
    }

    fn levelling(
        &mut self,
        up: i32,
        down: i32,
        heads: &[f64],
        sea: f64,
        sill: f64,
        lifted: f64,
    ) -> f64 {
        let up_held = up == Self::OUTSIDE || self.held[up as usize] == 1;
        let down_held = down == Self::OUTSIDE || self.held[down as usize] == 1;
        if up_held && down_held {
            return f64::INFINITY;
        }

        if up_held {
            let high = (if up == Self::OUTSIDE {
                sea
            } else {
                heads[up as usize]
            }) + lifted;
            let down = down as usize;
            return SimMath::max(
                self.boxes[down].volume(high) - self.boxes[down].volume(heads[down]),
                0.0,
            );
        }

        let up = up as usize;
        let water = self.boxes[up].volume(heads[up]);
        let mut level = (if down == Self::OUTSIDE {
            sea
        } else {
            heads[down as usize]
        }) - lifted;
        if !down_held {
            let down = down as usize;
            self.breaks[0] = self.floor[up];
            self.breaks[1] = self.ceiling[up];
            self.breaks[2] = self.floor[down];
            self.breaks[3] = self.ceiling[down];
            let total = water + self.boxes[down].volume(heads[down]);
            let (up_box, down_box) = two_of(&mut self.boxes, up, down);
            level = TiltedBox::common_level(up_box, down_box, &mut self.breaks, total);
        }

        SimMath::max(
            water - self.boxes[up].volume(SimMath::max(level, sill)),
            0.0,
        )
    }
}

/// The scratch Newton works in, out of the stepper while it calls back into it.
struct NewtonBuffers {
    standing: Vec<f64>,
    tried_flows: Vec<f64>,
    nudged: Vec<f64>,
    surplus: Vec<f64>,
    tried: Vec<f64>,
    slopes: Vec<f64>,
    values: Vec<f64>,
    change: Vec<f64>,
    filled: Vec<i32>,
    started: Vec<f64>,
}

/// Two different boxes of a list, each to change.
fn two_of(boxes: &mut [TiltedBox], a: usize, b: usize) -> (&mut TiltedBox, &mut TiltedBox) {
    if a < b {
        let (low, high) = boxes.split_at_mut(b);
        (&mut low[a], &mut high[0])
    } else {
        let (low, high) = boxes.split_at_mut(a);
        (&mut high[0], &mut low[b])
    }
}

fn same(a: &[f64], b: &[f64]) -> bool {
    if a.len() != b.len() {
        return false;
    }

    for index in 0..a.len() {
        if a[index] != b[index] {
            return false;
        }
    }

    true
}
