//! One piece of her hull as the bake follows it (SinkBake): a whole ship is one piece, a broken
//! one two or three (SH33, HullBreak) — each its own stepper (SinkStepper) over its own
//! sections, cells, mass and openings, and its own state. Each step it is carried to brings its
//! events — a cell's first water, a cell full, water first over a low wall or down a stair, a
//! pocket trapped or let out, a lurch, a side's boats useless, what gives way, the plunge, the
//! bottom, the piece going — and where a ceiling, a sill or a threshold comes within a step,
//! how far it stands from each (GapsOf), so the bake lands a step there. How it ends — gone,
//! afloat, aground — once it does: a piece that has ended is not stepped again.
//!
//! Ported from the C# `Sinking/BakePiece.cs`.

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

/// The lurch rule (§5b.4), followed step by step: a lurch while her list changes faster than lurch_rate_deg a second, the list it swings her by added up over it; warned at its precursor — the last time she lost her stability since the lurch before — and never less than lurch_warning seconds ahead, which is where the bake places the warning when the precursor comes later or never. Stood further on end than she is level along her length — past 45° of trim — she has no list to speak of: a roll then is no lurch.
#[derive(Clone, Debug)]
pub struct Lurches {
    pub events: Vec<sink_timeline::Event>,
    rate: f64,
    warning: f64,
    /// The second she last lost her stability, -1 for not since the last lurch; and the lurch under way: its first second, and the list it has swung her by, in radians, or -1 for none.
    lost_at: f64,
    from: f64,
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

    /// Follows the step from one state to the next, some seconds long.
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

    /// Ends the lurch under way, if any, at a state: its warning first, then the lurch, which carries the second it was warned at.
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

/// What gives way (SinkFailures), followed step by step: an opening or a wall's panel starting to leak, and giving way; a funnel's fall, warned at its creak — the last time it began to creak while it stood, creak_share of the way to a limit of its stays — and never less than fall_warning seconds ahead, the bake placing the warning where the creak comes later or never; her generator stopping and running again, and her going dark; a cell's water reaching its lamps; and her hull creaking once its bending passes stressed_share of its strength.
#[derive(Clone, Debug)]
pub struct Failures {
    pub events: Vec<sink_timeline::Event>,
    stepper: Shared<SinkStepper>,
    funnels: Shared<FunnelStays>,
    power: Shared<ShipPower>,
    generator: String,
    /// Whether her hull has creaked.
    pub creaked: bool,
    warning: f64,
    stressed: f64,
    /// Per funnel, the second it last began to creak while standing, or -1 for not now.
    creak_at: Vec<f64>,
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
        }
    }

    /// Follows the step from one state to the next.
    pub fn follow(&mut self, before: &FloodState, after: &FloodState) {
        let at = after.seconds;
        let names = self.stepper.borrow().opening_names().to_vec();
        for (index, name) in names.iter().enumerate() {
            let opened = after.opened[index];
            if opened == before.opened[index] {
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

    /// A cell's lamps shorted in the step: placed where its water reached them within it.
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

    /// A funnel fell at a state: its creak, warned at the last time it began to creak and never
    /// less than fall_warning ahead, then its fall.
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

    /// Adds an event after every one at or before its second.
    fn add_event(&mut self, happened: sink_timeline::Event) {
        let mut at = self.events.len();
        while at > 0 && self.events[at - 1].seconds > happened.seconds {
            at -= 1;
        }

        self.events.insert(at, happened);
    }
}

/// One piece of her hull as the bake follows it (SinkBake): a whole ship is one piece, a broken one two or three (SH33, HullBreak) — each its own stepper (SinkStepper) over its own sections, cells, mass and openings, and its own state. Each step it is carried to brings its events — a cell's first water, a cell full, water first over a low wall or down a stair, a pocket trapped or let out, a lurch, a side's boats useless, what gives way, the plunge, the bottom, the piece going — and where a ceiling, a sill or a threshold comes within a step, how far it stands from each (GapsOf), so the bake lands a step there. How it ends — gone, afloat, aground — once it does: a piece that has ended is not stepped again.
#[derive(Clone, Debug)]
pub struct BakePiece {
    pub stepper: Shared<SinkStepper>,
    pub state: FloodState,
    /// Its place among the pieces (SinkTimeline.Spans): 0 for the whole ship.
    pub id: i32,
    pub end: sink_timeline::TimelineEnd,
    /// The physics second it was wholly under, or -1 for never.
    pub gone_at: f64,
    /// Its pockets' pressures at its last state kept (SinkStepper.Pressures).
    pub pressures: Vec<f64>,
    /// The worst its bending came to, a share of its strength — positive hogging — and where.
    pub bending: f64,
    pub bending_x: f64,
    /// While a hinge is forming in it (HullBreak): the weak spot's index in her strength, and the second the hinge began; -1 for none.
    pub hinge: i32,
    pub hinged_at: f64,
    sea: Arc<SeaPhysics>,
    events: Vec<sink_timeline::Event>,
    cells: i32,
    wet: Vec<u8>,
    full: Vec<u8>,
    names: Vec<String>,
    /// Each opening's two sides (SinkStepper.OpeningSides), as they stay.
    sides: Vec<Vec2i>,
    spilled: Vec<u8>,
    doors_move_until: f64,
    plunged: bool,
    grounded: bool,
    lurches: Lurches,
    boats: Vec<ShipFitting>,
    useless: Vec<u8>,
    /// What gives way, with the failures stage on; and its events (Failures).
    failures: Option<Shared<SinkFailures>>,
    failing: Option<Failures>,
    /// Per ceiling and sill — every cell's ceiling, then every opening's sill, then with the air stage on every cell's highest opening top, then with the failures stage on every threshold of what can give way (SinkFailures.Gaps) — how far under it the water stood at the last state, and 1 once it was ever under it by more than Reached; and 1 once a step has landed on it, or for a sill no step lands on.
    gaps: Vec<f64>,
    under: Vec<u8>,
    landed: Vec<u8>,
}

impl BakePiece {
    /// A level this close to a ceiling or a sill, in metres, has reached it: the timeline's millimetre.
    pub const REACHED: f64 = 1e-3;

    /// Less than this many m³ a second of its water changing anywhere, and no door still moving: the water has stopped coming in — or its pumps lift out what still does (SH31) — (est.: a litre a second, under 20 t in the bake's whole cap, where sinking her within it takes hundreds).
    pub const STILL: f64 = 1e-3;

    /// Slower than this it lies still: m/s of heave, radians a second of pitch and roll (est.: a millimetre and a twentieth of a degree in a quarter of an hour).
    pub const STILL_RISE: f64 = 1e-6;

    pub const STILL_TURN: f64 = 1e-6;

    /// The cosine of 45°.
    pub const SQRT_HALF: f64 = std::f64::consts::FRAC_1_SQRT_2;

    /// The piece of an id the bake follows with a stepper under the sea, from a state — its state at the hit, or as a break left it — its gaps from there with more of the break's after its own (HullBreak.Gaps).
    /// C# defaults: more = null.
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

    /// Takes what a parent — the piece it broke from — had announced, by name, as announced here too: a cell's first water and its being full, water first over a sill, the plunge, the bottom, a side's boats, the hull's creak. A break is no news of those.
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

    /// Whether it has ended: it is not stepped again.
    pub fn has_ended(&self) -> bool {
        self.end != TimelineEnd::Capped
    }

    /// Its events, in the order they happen — its lurches' and failures' merged in once it has ended or the bake is over (Close).
    pub fn events(&self) -> &[sink_timeline::Event] {
        &self.events
    }

    /// How far under each ceiling and sill of its own a step lands on the water of a state stands, the stepper turned to its attitude: the water a cell still has room for, over its average surface — not a full cell's push, which stands over its ceiling —; the higher of an opening's two sides — the sea's, outside — under its sill; then more, the break's (HullBreak.Gaps).
    /// C# defaults: more = null.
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

    /// How high some water short of full leaves a cell, over its average surface at the attitude last turned to; under 0 past full.
    pub fn room(&self, cell: i32, water: f64) -> f64 {
        let stepper = self.stepper.borrow();
        let full = stepper.capacity_of(cell);
        (full - water) * (stepper.ceiling_of(cell) - stepper.floor_of(cell)) / full
    }

    /// The first ceiling or sill some gaps — its gaps after a step — carry the water past, not yet reached or landed on, as the share of the step that reaches it, then its index; infinity and -1 for none.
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

    /// The gap a crossing stood at, before the step.
    pub fn gap(&self, crossing: i32) -> f64 {
        self.gaps[crossing as usize]
    }

    /// A step is landing on a crossing: none lands there again.
    pub fn land(&mut self, crossing: i32) {
        self.landed[crossing as usize] = 1;
    }

    /// Takes some gaps as where the water now stands from each ceiling and sill, and marks each it now stands clearly under: one it then reaches, it reached from below.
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

    /// Carries it to the next state, some seconds after its state, and keeps the events the step brought; whether it ended there.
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

    /// It is over, by its end or the bake's: still capped and on the bottom, it is aground; its lurch under way ends, and its lurches' and failures' events join its own.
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

    /// Events found by its lurches or failures, marked as its own.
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

    /// Whether a side's boats were already useless: its first boat to become so says it.
    fn side_useless(&self, side: i32) -> bool {
        (0..self.boats.len()).any(|boat| self.useless[boat] == 1 && self.boats[boat].side == side)
    }

    /// Its name in events: none for the whole ship, else "piece" and its id.
    fn named(&self) -> String {
        if self.id == 0 {
            String::new()
        } else {
            format!("piece {}", self.id)
        }
    }

    /// Adds an event, from the break, after every one at or before its second.
    pub fn add(&mut self, happened: &mut sink_timeline::Event) {
        happened.piece = self.id;
        let mut at = self.events.len();
        while at > 0 && self.events[at - 1].seconds > happened.seconds {
            at -= 1;
        }

        self.events.insert(at, happened.clone());
    }

    /// How much water moved over a step, in all its cells, m³.
    fn changed(&self, before: &FloodState, after: &FloodState) -> f64 {
        let mut changed = 0.0;
        for cell in 0..self.cells as usize {
            changed += SimMath::abs(after.water[cell] - before.water[cell]);
        }

        changed
    }
}

/// Whether a state lies still: no heave, pitch or roll to speak of, and stable.
fn lies_still(at: &FloodState) -> bool {
    SimMath::abs(at.heave_rate) < BakePiece::STILL_RISE
        && SimMath::abs(at.pitch_rate) < BakePiece::STILL_TURN
        && SimMath::abs(at.roll_rate) < BakePiece::STILL_TURN
        && at.roll_stiffness >= 0.0
}

/// Whether water first over an opening of a kind is news (Spilling): over a low wall, down a
/// stair or through a hatch.
fn spills(kind: OpeningKind) -> bool {
    kind == OpeningKind::OverWall || kind == OpeningKind::Stairwell || kind == OpeningKind::Hatch
}

/// Whether two lifeboats are the same one: C#'s IndexOf finds the same object, which a piece
/// cut from her keeps unless it copied it with fewer emergency cells (PieceStructure.Cut);
/// here the same fitting by all it says.
fn same_fitting(first: &ShipFitting, second: &ShipFitting) -> bool {
    first.name == second.name
        && first.kind == second.kind
        && first.side == second.side
        && first.cell == second.cell
        && first.emergency_cells == second.emergency_cells
}
