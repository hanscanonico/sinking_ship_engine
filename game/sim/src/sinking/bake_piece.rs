//! One piece of her hull as the bake follows it; one that has ended is not stepped again.

use crate::shared::Shared;
use crate::sim_math::SimMath;
use crate::sinking::flood_state::FloodState;
use crate::sinking::funnel_stays::FunnelStays;
use crate::sinking::sea_physics::SeaPhysics;
use crate::sinking::ship_fitting::ShipFitting;
use crate::sinking::ship_opening::OpeningKind;
use crate::sinking::ship_power::Power;
use crate::sinking::ship_power::ShipPower;
use crate::sinking::sink_bake::SinkBake;
use crate::sinking::sink_failures::SinkFailures;
use crate::sinking::sink_stepper::SinkStepper;
use crate::sinking::sink_timeline;
use crate::sinking::sink_timeline::{EventKind, SinkTimeline, TimelineEnd};
use crate::vec2::Vec2;
use crate::vec2i::Vec2i;
use std::sync::Arc;

/// A lurch while her list turns faster than `lurch_rate_deg` a second; past 45° of trim, none.
#[derive(Clone, Debug)]
pub struct Lurches {
    pub events: Vec<sink_timeline::Event>,
    rate: f64,
    warning: f64,
    /// -1 for not since the last lurch.
    lost_at: f64,
    /// The lurch under way's first second, -1 for none.
    from: f64,
    /// Radians.
    swung: f64,
}

impl Lurches {
    pub fn new(sea: Arc<SeaPhysics>) -> Self {
        Lurches {
            events: Vec::new(),
            rate: sea.lurch_rate_deg * SimMath::PI / 180.0,
            warning: sea.lurch_warning,
            lost_at: -1.0,
            from: -1.0,
            swung: 0.0,
        }
    }

    pub fn follow(&mut self, before: &FloodState, after: &FloodState, seconds: f64) {
        if after.roll_stiffness < 0.0 && before.roll_stiffness >= 0.0 {
            self.lost_at = after.seconds;
        }

        let fast = SimMath::abs(after.roll_rate) > self.rate
            && SimMath::abs(after.rotation[0]) > BakePiece::SQRT_HALF;
        if fast {
            if self.from < 0.0 {
                self.from = before.seconds;
                self.swung = 0.0;
            }

            self.swung += after.roll_rate * seconds;
        } else if self.from >= 0.0 {
            self.close(after);
        }
    }

    /// Its warning first (at least `lurch_warning` ahead), then the lurch.
    pub fn close(&mut self, at: &FloodState) {
        if self.from < 0.0 {
            return;
        }

        let mut warned = self.from - self.warning;
        if self.lost_at >= 0.0 && self.lost_at < warned {
            warned = self.lost_at;
        }

        warned = SimMath::max(warned, 0.0);
        let heel = self.swung * 180.0 / SimMath::PI;
        self.events.push(sink_timeline::Event::new(
            warned,
            EventKind::Lurching,
            "",
            heel,
            0.0,
        ));
        let mut lurch = sink_timeline::Event::new(
            self.from,
            EventKind::Lurched,
            "",
            heel,
            at.seconds - self.from,
        );
        lurch.warned = warned;
        self.events.push(lurch);
        self.from = -1.0;
        self.lost_at = -1.0;
    }
}

/// The events of what gives way (SinkFailures), step by step.
#[derive(Clone, Debug)]
pub struct Failures {
    pub events: Vec<sink_timeline::Event>,
    stepper: Shared<SinkStepper>,
    funnels: Shared<FunnelStays>,
    power: Shared<ShipPower>,
    generator: String,
    pub creaked: bool,
    warning: f64,
    stressed: f64,
    /// Per funnel, -1 when not creaking now.
    creak_at: Vec<f64>,
    /// Per opening, -1 when not straining now.
    strain_at: Vec<f64>,
}

impl Failures {
    pub fn new(stepper: Shared<SinkStepper>, sea: Arc<SeaPhysics>) -> Self {
        let failures = stepper.borrow().failures().expect("what gives way in her");
        let funnels = failures.borrow().funnels();
        let power = failures.borrow().power();
        let generator = power
            .borrow()
            .generator()
            .map(|generator| generator.name.clone())
            .unwrap_or_default();
        let creak_at = vec![-1.0; funnels.borrow().fittings().len()];
        let strain_at = vec![-1.0; stepper.borrow().opening_names().len()];
        Failures {
            events: Vec::new(),
            stepper,
            funnels,
            power,
            generator,
            creaked: false,
            warning: sea.fall_warning,
            stressed: sea.stressed_share,
            creak_at,
            strain_at,
        }
    }

    pub fn follow(&mut self, before: &FloodState, after: &FloodState) {
        let at = after.seconds;
        let names = self.stepper.borrow().opening_names().to_vec();
        let failures = self.stepper.borrow().failures();
        let strains = match &failures {
            Some(failures) => failures.borrow_mut().strains(after, &self.stepper.borrow()),
            None => Vec::new(),
        };
        for &(index, on, strained) in &strains {
            let index = index as usize;
            if before.opened[index] >= SinkFailures::GAVE_WAY {
                continue;
            }

            if after.opened[index] >= SinkFailures::GAVE_WAY {
                self.burst(index, &names[index], at, on);
            } else if !strained {
                self.strain_at[index] = -1.0;
            } else if self.strain_at[index] < 0.0 {
                self.strain_at[index] = at;
            }
        }

        for (index, name) in names.iter().enumerate() {
            let opened = after.opened[index];
            let burst = strains.iter().any(|strain| strain.0 == index as i32);
            if opened == before.opened[index] || (burst && opened >= SinkFailures::GAVE_WAY) {
                continue;
            }

            let mut kind = EventKind::GaveWay;
            if opened < SinkFailures::GAVE_WAY {
                kind = EventKind::Leaking;
            }

            self.add_event(sink_timeline::Event::new(at, kind, name, 0.0, 0.0));
        }

        for funnel in 0..self.creak_at.len() {
            if before.fallen[funnel] == 0 && after.fallen[funnel] == 1 {
                self.fall(funnel, after);
            } else if after.fallen[funnel] == 0
                && self.funnels.borrow().strained(after, funnel as i32)
            {
                if self.creak_at[funnel] < 0.0 {
                    self.creak_at[funnel] = at;
                }
            } else {
                self.creak_at[funnel] = -1.0;
            }
        }

        let main = Power::Main as i32;
        let dark = Power::Dark as i32;
        if before.power == main && after.power != main {
            let lost =
                sink_timeline::Event::new(at, EventKind::PowerLost, &self.generator, 0.0, 0.0);
            self.add_event(lost);
        } else if before.power != main && after.power == main {
            let back =
                sink_timeline::Event::new(at, EventKind::PowerBack, &self.generator, 0.0, 0.0);
            self.add_event(back);
        }

        if before.power != dark && after.power == dark {
            self.add_event(sink_timeline::Event::new(
                at,
                EventKind::LightsOut,
                "",
                0.0,
                0.0,
            ));
        }

        self.shorts(before, after);
        if !self.creaked && SimMath::abs(after.bending) >= self.stressed {
            self.creaked = true;
            self.add_event(sink_timeline::Event::new(
                at,
                EventKind::HullStressed,
                "",
                after.bending,
                0.0,
            ));
        }
    }

    /// Each short placed within the step where its water reached the lamps.
    fn shorts(&mut self, before: &FloodState, after: &FloodState) {
        let mut gaps_before: Vec<f64> = Vec::new();
        let mut gaps_after: Vec<f64> = Vec::new();
        let seconds = after.seconds - before.seconds;
        for cell in 0..after.shorted.len() {
            if before.shorted[cell] == 1 || after.shorted[cell] == 0 {
                continue;
            }

            if gaps_before.is_empty() {
                gaps_before = self.power.borrow().lamp_gaps(before);
                gaps_after = self.power.borrow().lamp_gaps(after);
            }

            let was = gaps_before[cell];
            let mut share = 1.0;
            if was > gaps_after[cell] {
                share = SimMath::clamp(was / (was - gaps_after[cell]), 0.0, 1.0);
            }

            let at = before.seconds + (seconds * share);
            let name = self.stepper.borrow().cell_name(cell as i32);
            self.add_event(sink_timeline::Event::new(
                at,
                EventKind::Shorted,
                &name,
                0.0,
                0.0,
            ));
        }
    }

    /// Its creak, warned when it began and at least fall_warning ahead, then its fall.
    fn fall(&mut self, funnel: usize, state: &FloodState) {
        let (name, fall_time) = {
            let funnels = self.funnels.borrow();
            let fitting = &funnels.fittings()[funnel];
            (fitting.name.clone(), fitting.fall_time)
        };
        let at = state.seconds;
        let mut warned = at - self.warning;
        if self.creak_at[funnel] >= 0.0 && self.creak_at[funnel] < warned {
            warned = self.creak_at[funnel];
        }

        warned = SimMath::max(warned, 0.0);
        let toward = FunnelStays::toward(state);
        let mut creak =
            sink_timeline::Event::new(warned, EventKind::FunnelStraining, &name, 0.0, at - warned);
        creak.along = toward;
        self.add_event(creak);
        let mut falling =
            sink_timeline::Event::new(at, EventKind::FunnelFalling, &name, 0.0, fall_time);
        falling.warned = warned;
        falling.along = toward;
        self.add_event(falling);
        self.creak_at[funnel] = -1.0;
    }

    /// Warned as it began to strain; the schedule keeps the least warning, in match seconds.
    fn burst(&mut self, index: usize, name: &str, at: f64, on: f64) {
        let warned = if self.strain_at[index] >= 0.0 {
            self.strain_at[index]
        } else {
            at
        };
        let straining =
            sink_timeline::Event::new(warned, EventKind::Straining, name, on, at - warned);
        self.add_event(straining);
        let mut burst = sink_timeline::Event::new(at, EventKind::Burst, name, on, 0.0);
        burst.warned = warned;
        self.add_event(burst);
    }

    /// After every one at or before its second.
    fn add_event(&mut self, happened: sink_timeline::Event) {
        let mut at = self.events.len();
        while at > 0 && self.events[at - 1].seconds > happened.seconds {
            at -= 1;
        }

        self.events.insert(at, happened);
    }
}

/// Its own stepper over its own sections; gaps_of tells the bake where to land a step.
#[derive(Clone, Debug)]
pub struct BakePiece {
    pub stepper: Shared<SinkStepper>,
    pub state: FloodState,
    /// 0 for the whole ship.
    pub id: i32,
    pub end: sink_timeline::TimelineEnd,
    /// -1 for never.
    pub gone_at: f64,
    /// At its last state kept (SinkStepper.Pressures).
    pub pressures: Vec<f64>,
    /// The worst, a share of its strength: positive hogging.
    pub bending: f64,
    pub bending_x: f64,
    /// The weak spot's index in her strength while a hinge forms; -1 for none.
    pub hinge: i32,
    pub hinged_at: f64,
    sea: Arc<SeaPhysics>,
    events: Vec<sink_timeline::Event>,
    cells: i32,
    wet: Vec<u8>,
    full: Vec<u8>,
    names: Vec<String>,
    sides: Vec<Vec2i>,
    spilled: Vec<u8>,
    doors_move_until: f64,
    plunged: bool,
    grounded: bool,
    lurches: Lurches,
    boats: Vec<ShipFitting>,
    useless: Vec<u8>,
    failures: Option<Shared<SinkFailures>>,
    failing: Option<Failures>,
    /// Per ceiling, sill, opening top and failure threshold: water under it at the last state.
    gaps: Vec<f64>,
    under: Vec<u8>,
    landed: Vec<u8>,
}

impl BakePiece {
    /// Metres: the timeline's millimetre.
    pub const REACHED: f64 = 1e-3;

    /// m³/s under which the water has stopped (est.: under 20 t over the whole cap).
    pub const STILL: f64 = 1e-3;

    /// m/s of heave (est.: a millimetre in a quarter of an hour).
    pub const STILL_RISE: f64 = 1e-6;

    /// Radians a second of pitch and roll.
    pub const STILL_TURN: f64 = 1e-6;

    pub const SQRT_HALF: f64 = std::f64::consts::FRAC_1_SQRT_2;

    /// From the hit or as a break left it; `more`, the break's gaps, after its own.
    pub fn new(
        piece_stepper: Shared<SinkStepper>,
        sea: Arc<SeaPhysics>,
        from: &FloodState,
        piece_id: i32,
        more: Option<&[f64]>,
    ) -> Self {
        let more = more.unwrap_or(&[]);
        let failures = piece_stepper.borrow().failures();
        let cells = from.water.len();
        let pressures = piece_stepper.borrow_mut().pressures(from);
        let mut wet = vec![0; cells];
        let (names, sides) = {
            let stepper = piece_stepper.borrow();
            for (cell, wet) in wet.iter_mut().enumerate() {
                *wet = u8::from(
                    from.heads[cell] >= stepper.floor_of(cell as i32) + SinkTimeline::FIRST_WATER,
                );
            }

            let names = stepper.opening_names().to_vec();
            let sides: Vec<Vec2i> = (0..names.len())
                .map(|index| stepper.opening_sides(index as i32))
                .collect();
            (names, sides)
        };
        let lurches = Lurches::new(Arc::clone(&sea));
        let mut piece = BakePiece {
            stepper: piece_stepper,
            state: from.clone(),
            id: piece_id,
            end: TimelineEnd::Capped,
            gone_at: -1.0,
            pressures,
            bending: 0.0,
            bending_x: 0.0,
            hinge: -1,
            hinged_at: -1.0,
            sea: Arc::clone(&sea),
            events: Vec::new(),
            cells: cells as i32,
            wet,
            full: vec![0; cells],
            spilled: vec![0; names.len()],
            names,
            sides,
            doors_move_until: 0.0,
            plunged: false,
            grounded: false,
            lurches,
            boats: Vec::new(),
            useless: Vec::new(),
            failures,
            failing: None,
            gaps: Vec::new(),
            under: Vec::new(),
            landed: Vec::new(),
        };
        piece.gaps = piece.gaps_of(from, Some(more));
        piece.under = vec![0; piece.gaps.len()];
        piece.landed = vec![0; piece.gaps.len()];
        for index in 0..piece.names.len() {
            let watched = piece
                .failures
                .as_ref()
                .is_some_and(|failures| failures.borrow().watches(index as i32));
            let kind = piece.stepper.borrow().opening_kind(index as i32);
            if !spills(kind) || watched || piece.state.opened[index] > 0.0 {
                piece.spilled[index] = 1;
                piece.landed[cells + index] = 1;
            }
        }

        piece.note_under();
        piece.doors_move_until = piece.stepper.borrow().last_door();
        piece.boats = piece.stepper.borrow().lifeboats().to_vec();
        piece.useless = piece
            .boats
            .iter()
            .map(|boat| u8::from(SinkBake::boats_useless(&piece.state.rotation, boat)))
            .collect();
        if piece.failures.is_some() {
            piece.failing = Some(Failures::new(piece.stepper.clone(), sea));
        }

        piece
    }

    /// What the piece it broke from announced, by name, stays announced: a break is no news.
    pub fn carry_news(&mut self, parent: &BakePiece) {
        {
            let stepper = self.stepper.borrow();
            let parent_stepper = parent.stepper.borrow();
            for cell in 0..self.cells as usize {
                let named = stepper.cell_name(cell as i32);
                for other in 0..parent.cells as usize {
                    if parent_stepper.cell_name(other as i32) == named {
                        self.wet[cell] = parent.wet[other];
                        self.full[cell] = parent.full[other];
                    }
                }
            }
        }

        let cells = self.cells as usize;
        for index in 0..self.names.len() {
            let was = parent
                .names
                .iter()
                .position(|name| *name == self.names[index]);
            if let Some(was) = was {
                if parent.spilled[was] == 1 {
                    self.spilled[index] = 1;
                    self.landed[cells + index] = 1;
                }
            }
        }

        self.plunged = parent.plunged;
        self.grounded = parent.grounded;
        for boat in 0..self.boats.len() {
            let was = parent
                .boats
                .iter()
                .position(|other| same_fitting(other, &self.boats[boat]));
            if let Some(was) = was {
                self.useless[boat] = parent.useless[was];
            }
        }

        if let (Some(failing), Some(parent_failing)) = (&mut self.failing, &parent.failing) {
            failing.creaked = parent_failing.creaked;
        }
    }

    pub fn has_ended(&self) -> bool {
        self.end != TimelineEnd::Capped
    }

    /// Its lurches' and failures' merged in only once closed.
    pub fn events(&self) -> &[sink_timeline::Event] {
        &self.events
    }

    /// Water under each ceiling and sill, the stepper turned to its attitude; then `more`.
    pub fn gaps_of(&self, at: &FloodState, more: Option<&[f64]>) -> Vec<f64> {
        let more = more.unwrap_or(&[]);
        let cells = self.cells as usize;
        let failing = self
            .failures
            .as_ref()
            .map_or(0, |failures| failures.borrow().gap_count()) as usize;
        let air = if self.sea.air { cells } else { 0 };
        let mut gaps = vec![0.0; cells + self.names.len() + air + failing + more.len()];
        let mut put = 0;
        let stepper = self.stepper.borrow();
        let floors = stepper.floors();
        let ceilings = stepper.ceilings();
        let capacities = stepper.capacities();
        let sills = stepper.sills();
        let water = &at.water;
        let heads = &at.heads;
        for cell in 0..cells {
            let full = capacities[cell];
            gaps[put] = (full - water[cell]) * (ceilings[cell] - floors[cell]) / full;
            put += 1;
        }

        for index in 0..self.names.len() {
            let sides = self.sides[index];
            let first = if sides.x == SinkStepper::OUTSIDE {
                at.sea
            } else {
                heads[sides.x as usize]
            };
            let second = if sides.y == SinkStepper::OUTSIDE {
                at.sea
            } else {
                heads[sides.y as usize]
            };
            gaps[put] = sills[index] - SimMath::max(first, second);
            put += 1;
        }

        if self.sea.air {
            for (cell, head) in at.heads.iter().enumerate().take(cells) {
                gaps[put] = stepper.highest_top(cell as i32) - head;
                put += 1;
            }
        }

        if let Some(failures) = &self.failures {
            failures
                .borrow_mut()
                .gaps_into(at, &stepper, &mut gaps, put as i32);
            put += failing;
        }

        gaps[put..put + more.len()].copy_from_slice(more);
        gaps
    }

    /// Over its average surface at the attitude last turned to; under 0 past full.
    pub fn room(&self, cell: i32, water: f64) -> f64 {
        let stepper = self.stepper.borrow();
        let full = stepper.capacity_of(cell);
        (full - water) * (stepper.ceiling_of(cell) - stepper.floor_of(cell)) / full
    }

    /// Share of the step and index of the first crossing not yet landed on; infinity, -1 for none.
    pub fn first_crossing(&self, after: &[f64]) -> Vec2 {
        let mut first = -1;
        let mut share = f64::INFINITY;
        for crossing in 0..self.gaps.len() {
            let gap = self.gaps[crossing];
            if self.landed[crossing] == 1
                || gap <= Self::REACHED
                || after[crossing] >= -Self::REACHED
            {
                continue;
            }

            let at = gap / (gap - after[crossing]);
            if at < share {
                share = at;
                first = crossing as i32;
            }
        }

        Vec2::new(share, first as f64)
    }

    /// Before the step.
    pub fn gap(&self, crossing: i32) -> f64 {
        self.gaps[crossing as usize]
    }

    /// None lands there again.
    pub fn land(&mut self, crossing: i32) {
        self.landed[crossing as usize] = 1;
    }

    /// Marks each it stands clearly under: one it then reaches, it reached from below.
    pub fn note(&mut self, gaps: &[f64]) {
        self.gaps = gaps.to_vec();
        self.note_under();
    }

    pub fn note_under(&mut self) {
        for crossing in 0..self.gaps.len() {
            if self.gaps[crossing] > Self::REACHED {
                self.under[crossing] = 1;
            }
        }
    }

    /// Whether it ended there.
    pub fn follow(&mut self, next: &FloodState, seconds: f64) -> bool {
        let before = std::mem::replace(&mut self.state, next.clone());
        let pressures = self.stepper.borrow_mut().pressures(next);
        let held = std::mem::replace(&mut self.pressures, pressures);
        let at = next.seconds;
        let cells = self.cells as usize;
        for index in 0..self.names.len() {
            let moved = SimMath::abs(next.moved[index]);
            let reached =
                self.under[cells + index] == 1 && self.gaps[cells + index] <= Self::REACHED;
            if self.spilled[index] == 0 && (moved > 0.0 || reached) {
                self.spilled[index] = 1;
                let name = self.names[index].clone();
                self.add_own(EventKind::Spilling, &name, at);
            }
        }

        for cell in 0..cells {
            let head = next.heads[cell];
            let (floor, name) = {
                let stepper = self.stepper.borrow();
                (
                    stepper.floor_of(cell as i32),
                    stepper.cell_name(cell as i32),
                )
            };
            if self.wet[cell] == 0 && head >= floor + SinkTimeline::FIRST_WATER {
                self.wet[cell] = 1;
                self.add_own(EventKind::Flooding, &name, at);
            }

            if self.full[cell] == 0 && self.gaps[cell] <= Self::REACHED {
                self.full[cell] = 1;
                self.add_own(EventKind::Full, &name, at);
            }

            let had = held[cell] > 0.0;
            let holds = self.pressures[cell] > 0.0;
            if holds && !had {
                self.add_own(EventKind::Trapped, &name, at);
            } else if had && next.air[cell] < 0.0 {
                self.add_own(EventKind::Vented, &name, at);
            }
        }

        self.lurches.follow(&before, next, seconds);
        for boat in 0..self.boats.len() {
            if self.useless[boat] == 0 && SinkBake::boats_useless(&next.rotation, &self.boats[boat])
            {
                let side = self.boats[boat].side;
                if !self.side_useless(side) {
                    let named = if side == 1 { "starboard" } else { "port" };
                    self.add_own(EventKind::BoatsUseless, named, at);
                }

                self.useless[boat] = 1;
            }
        }

        if let Some(failing) = &mut self.failing {
            self.failures
                .as_ref()
                .expect("what gives way in her")
                .borrow_mut()
                .measure(&mut self.state);
            failing.follow(&before, &self.state);
            if SimMath::abs(self.state.bending) > SimMath::abs(self.bending) {
                self.bending = self.state.bending;
                self.bending_x = self.state.bending_x;
            }
        }

        if next.sea > SinkTimeline::MAIN_DECK && !self.plunged {
            self.plunged = true;
            let named = self.named();
            self.add_own(EventKind::Plunging, &named, at);
        }

        let above = next.above;
        let grounded = self.stepper.borrow().grounded(&self.state);
        if grounded && !self.grounded {
            self.grounded = true;
            let named = self.named();
            self.add_own(EventKind::Grounded, &named, at);
        }

        if self.gone_at < 0.0 && above < 0.0 {
            self.gone_at = at;
            let named = self.named();
            self.add_own(EventKind::Gone, &named, at);
        }

        if self.gone_at >= 0.0 && (-above >= self.sea.gone_depth || (above < 0.0 && grounded)) {
            self.end = TimelineEnd::Gone;
        } else if self.gone_at < 0.0
            && self.changed(&before, &self.state) < Self::STILL * seconds
            && at >= self.doors_move_until
            && lies_still(&self.state)
            && (grounded || self.state.rotation[4] > 0.0)
        {
            self.end = if grounded {
                TimelineEnd::Aground
            } else {
                TimelineEnd::Afloat
            };
        }

        self.has_ended()
    }

    /// Still capped and on the bottom, it is aground.
    pub fn close(&mut self) {
        if self.end == TimelineEnd::Capped && self.stepper.borrow().grounded(&self.state) {
            self.end = TimelineEnd::Aground;
        }

        self.lurches.close(&self.state);
        let lurched = self.owned(&self.lurches.events);
        self.events = SinkBake::merged(&self.events, &lurched);
        if let Some(failing) = &self.failing {
            let failed = self.owned(&failing.events);
            self.events = SinkBake::merged(&self.events, &failed);
        }
    }

    fn owned(&self, found: &[sink_timeline::Event]) -> Vec<sink_timeline::Event> {
        found
            .iter()
            .map(|happened| {
                let mut own = happened.clone();
                own.piece = self.id;
                own
            })
            .collect()
    }

    fn add_own(&mut self, kind: EventKind, named: &str, at: f64) {
        let mut happened = sink_timeline::Event::new(at, kind, named, 0.0, 0.0);
        happened.piece = self.id;
        self.events.push(happened);
    }

    /// Its first boat to become useless says it for the side.
    fn side_useless(&self, side: i32) -> bool {
        (0..self.boats.len()).any(|boat| self.useless[boat] == 1 && self.boats[boat].side == side)
    }

    fn named(&self) -> String {
        if self.id == 0 {
            String::new()
        } else {
            format!("piece {}", self.id)
        }
    }

    /// From the break, after every one at or before its second.
    pub fn add(&mut self, happened: &mut sink_timeline::Event) {
        happened.piece = self.id;
        let mut at = self.events.len();
        while at > 0 && self.events[at - 1].seconds > happened.seconds {
            at -= 1;
        }

        self.events.insert(at, happened.clone());
    }

    /// m³.
    fn changed(&self, before: &FloodState, after: &FloodState) -> f64 {
        let mut changed = 0.0;
        for cell in 0..self.cells as usize {
            changed += SimMath::abs(after.water[cell] - before.water[cell]);
        }

        changed
    }
}

fn lies_still(at: &FloodState) -> bool {
    SimMath::abs(at.heave_rate) < BakePiece::STILL_RISE
        && SimMath::abs(at.pitch_rate) < BakePiece::STILL_TURN
        && SimMath::abs(at.roll_rate) < BakePiece::STILL_TURN
        && at.roll_stiffness >= 0.0
}

/// Whether water first over it is news (Spilling).
fn spills(kind: OpeningKind) -> bool {
    kind == OpeningKind::OverWall || kind == OpeningKind::Stairwell || kind == OpeningKind::Hatch
}

/// C#'s IndexOf by reference, here by value (PieceStructure.Cut copies a boat it changes).
fn same_fitting(first: &ShipFitting, second: &ShipFitting) -> bool {
    first.name == second.name
        && first.kind == second.kind
        && first.side == second.side
        && first.cell == second.cell
        && first.emergency_cells == second.emergency_cells
}
