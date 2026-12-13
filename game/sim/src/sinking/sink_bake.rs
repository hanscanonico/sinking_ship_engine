//! The bake: SinkStepper run from the hit to the end over every piece of her hull, into a timeline.

use crate::shared::Shared;
use crate::sim_math::SimMath;
use crate::sinking::attitude::Attitude;
use crate::sinking::bake_piece::BakePiece;
use crate::sinking::flood_state::FloodState;
use crate::sinking::hit_damage::HitDamage;
use crate::sinking::hull_break::HullBreak;
use crate::sinking::sea_physics::SeaPhysics;
use crate::sinking::ship_fitting::ShipFitting;
use crate::sinking::ship_power::Power;
use crate::sinking::ship_structure::ShipStructure;
use crate::sinking::sink_stepper::SinkStepper;
use crate::sinking::sink_timeline;
use crate::sinking::sink_timeline::SinkTimeline;
use crate::sinking::sink_timeline::TimelineEnd;
use crate::vec2::Vec2;
use indexmap::IndexMap;
use std::sync::Arc;

/// Per leaf: seas, rotations, heads, waters and pockets.
#[derive(Clone, Debug)]
struct Leafed {
    pub numbers: Vec<Vec<f64>>,
    pub lits: Vec<u8>,
}

/// Each step cut short to land on any threshold; a bake run in slices is the same bake.
#[derive(Clone, Debug)]
pub struct SinkBake {
    sea: Arc<SeaPhysics>,
    cap: f64,
    breaking: Option<HullBreak>,
    done: bool,
    end: sink_timeline::TimelineEnd,
    gone_at: f64,
    seconds: f64,
    /// The whole ship first, each after the piece it broke from.
    pieces: Vec<BakePiece>,
    spans: Vec<f64>,
    /// -1 for the whole ship.
    parents: Vec<i32>,
    born: Vec<f64>,
    /// Aft to fore.
    alive: Vec<i32>,
    /// Per state, then per piece alive: sea, rotation (nine numbers), per cell head, water, etc.
    times: Vec<f64>,
    alive_of: Vec<Vec<i32>>,
    seas: Vec<f64>,
    rotations: Vec<f64>,
    heads: Vec<f64>,
    waters: Vec<f64>,
    pockets: Vec<f64>,
    lits: Vec<u8>,
    /// m³ per state, each cell counted once; read-only outside the bake.
    pub water_held: Vec<f64>,
    pub passages: Vec<String>,
    /// m³ per state per passage over the step before, every piece's together.
    pub passed: Vec<f64>,
    /// The above per leaf, once the bake is over and she broke.
    leafed: Option<Leafed>,
    /// -1 for an opening the whole ship has not: a wall torn at a break.
    passage_of: Vec<Vec<i32>>,
    timeline: Option<Arc<SinkTimeline>>,
}

impl SinkBake {
    /// Metres from a ceiling or sill that count as reaching it: the timeline's millimetre.
    pub const REACHED: f64 = 1e-3;

    /// Guesses by false position at a landing, once per ceiling or sill.
    pub const LAND_TRIES: i32 = 4;

    pub const EVERY_STEP: i64 = 1 << 62;

    /// cap in physics seconds; no breaking, no break.
    pub fn new(
        stepper: Shared<SinkStepper>,
        sea: Arc<SeaPhysics>,
        cap: f64,
        breaking: Option<HullBreak>,
    ) -> Self {
        let more = match &breaking {
            Some(breaking) => vec![f64::INFINITY; breaking.count() as usize],
            None => Vec::new(),
        };
        let start = stepper.borrow_mut().start();
        let mut whole = BakePiece::new(stepper.clone(), Arc::clone(&sea), &start, 0, Some(&more));
        let passages = stepper.borrow().opening_names().to_vec();
        let ends = match &breaking {
            Some(breaking) => breaking.ends(),
            None => Vec2::ZERO,
        };
        if let Some(breaking) = &breaking {
            let more = breaking.gaps(&whole, ends, &whole.state, 1);
            let gaps = whole.gaps_of(&whole.state, Some(&more));
            whole.note(&gaps);
        }

        let seconds = whole.state.seconds;
        let mut bake = SinkBake {
            sea,
            cap,
            breaking,
            done: false,
            end: TimelineEnd::Capped,
            gone_at: -1.0,
            seconds,
            pieces: vec![whole],
            spans: vec![ends.x, ends.y],
            parents: vec![-1],
            born: vec![0.0],
            alive: vec![0],
            times: Vec::new(),
            alive_of: Vec::new(),
            seas: Vec::new(),
            rotations: Vec::new(),
            heads: Vec::new(),
            waters: Vec::new(),
            pockets: Vec::new(),
            lits: Vec::new(),
            water_held: Vec::new(),
            passages,
            passed: Vec::new(),
            leafed: None,
            passage_of: Vec::new(),
            timeline: None,
        };
        bake.keep(&[]);
        bake.done = bake.seconds >= bake.cap;
        bake
    }

    pub fn of(
        structure: &Arc<ShipStructure>,
        damage: &Arc<HitDamage>,
        sea: &Arc<SeaPhysics>,
        cap: f64,
    ) -> SinkBake {
        let stepper = SinkStepper::new(Arc::clone(structure), Arc::clone(damage), Arc::clone(sea));
        SinkBake::new(
            Shared::new(stepper),
            Arc::clone(sea),
            cap,
            HullBreak::of(structure, damage, sea),
        )
    }

    /// Whether the bake is over.
    pub fn run(&mut self, steps: i64) -> bool {
        let mut taken = 0;
        while !self.done && taken < steps {
            self.take();
            taken += 1;
        }

        self.done
    }

    pub fn is_done(&self) -> bool {
        self.done
    }

    pub fn steps(&self) -> i32 {
        self.times.len() as i32 - 1
    }

    pub fn seconds(&self) -> f64 {
        self.seconds
    }

    /// Compacted; runs the bake to its end first.
    pub fn timeline(&mut self) -> Arc<SinkTimeline> {
        if self.timeline.is_none() {
            self.run(Self::EVERY_STEP);
            let (level, turn, air) = (
                self.sea.keep_level,
                self.sea.keep_turn_deg,
                self.sea.keep_air,
            );
            self.timeline = Some(Arc::new(SinkTimeline::made(self, level, turn, air)));
        }

        Arc::clone(self.timeline.as_ref().expect("the timeline made"))
    }

    /// Every state kept: what the compaction is held to.
    pub fn uncompacted(&mut self) -> Arc<SinkTimeline> {
        self.run(Self::EVERY_STEP);
        Arc::new(SinkTimeline::made(self, 0.0, 0.0, 0.0))
    }

    pub fn times(&self) -> &[f64] {
        &self.times
    }

    pub fn seas(&mut self) -> Vec<f64> {
        self.kept(0)
    }

    pub fn rotations(&mut self) -> Vec<f64> {
        self.kept(1)
    }

    pub fn heads(&mut self) -> Vec<f64> {
        self.kept(2)
    }

    pub fn waters(&mut self) -> Vec<f64> {
        self.kept(3)
    }

    pub fn pockets(&mut self) -> Vec<f64> {
        self.kept(4)
    }

    pub fn lits(&mut self) -> Vec<u8> {
        if self.pieces.len() == 1 {
            return self.lits.clone();
        }

        if self.leafed.is_none() {
            self.leafed = Some(self.by_leaf());
        }

        self.leafed
            .as_ref()
            .expect("the states by leaf")
            .lits
            .clone()
    }

    pub fn cells(&self) -> i32 {
        self.leaves().iter().map(|&leaf| self.cells_of(leaf)).sum()
    }

    /// Per piece, from and to along her (SinkTimeline.Spans).
    pub fn spans(&self) -> &[f64] {
        &self.spans
    }

    pub fn parents(&self) -> &[i32] {
        &self.parents
    }

    pub fn born(&self) -> &[f64] {
        &self.born
    }

    pub fn leaves(&self) -> Vec<i32> {
        (0..self.pieces.len() as i32)
            .filter(|piece| !self.parents.contains(piece))
            .collect()
    }

    pub fn cells_of(&self, leaf: i32) -> i32 {
        self.pieces[leaf as usize].state.water.len() as i32
    }

    /// In order; on the same second, the earlier piece's first.
    pub fn events(&self) -> Vec<sink_timeline::Event> {
        let mut found = Vec::new();
        for piece in &self.pieces {
            found = Self::merged(&found, piece.events());
        }

        found
    }

    pub fn end(&self) -> sink_timeline::TimelineEnd {
        self.end
    }

    pub fn gone_at(&self) -> f64 {
        self.gone_at
    }

    pub fn rest(&self) -> f64 {
        self.pieces[0].stepper.borrow().rest()
    }

    /// The worst of any piece (FloodState.Bending); 0 where nobody measured it.
    pub fn bending(&self) -> f64 {
        self.pieces[self.worst_piece()].bending
    }

    pub fn bending_x(&self) -> f64 {
        self.pieces[self.worst_piece()].bending_x
    }

    /// The first of any equal.
    fn worst_piece(&self) -> usize {
        let mut worst = 0;
        for piece in 0..self.pieces.len() {
            if SimMath::abs(self.pieces[piece].bending) > SimMath::abs(self.pieces[worst].bending) {
                worst = piece;
            }
        }

        worst
    }

    /// The whole ship's cell; under 0 past full.
    pub fn room(&self, cell: i32, water: f64) -> f64 {
        self.pieces[0].room(cell, water)
    }

    fn take(&mut self) {
        let stepping: Vec<i32> = self
            .alive
            .iter()
            .copied()
            .filter(|&index| !self.pieces[index as usize].has_ended())
            .collect();
        let nexts = self.next(&stepping);
        for (at, &index) in stepping.iter().enumerate() {
            let piece = &mut self.pieces[index as usize];
            let seconds = nexts[at].seconds - piece.state.seconds;
            if piece.follow(&nexts[at], seconds) {
                piece.close();
            }
        }

        self.seconds = nexts[0].seconds;
        self.keep(&stepping);
        if self.breaking.is_some() {
            self.break_pieces();
        }

        let still = self
            .alive
            .iter()
            .any(|&index| !self.pieces[index as usize].has_ended());
        self.done = self.seconds >= self.cap || !still;
        if self.done {
            self.finish();
        }
    }

    /// Her end is the first of capped, afloat, aground any piece ended so, else gone.
    fn finish(&mut self) {
        for &index in &self.alive {
            let piece = &mut self.pieces[index as usize];
            if !piece.has_ended() {
                piece.close();
            }
        }

        let mut ends = [false; SinkTimeline::END_COUNT as usize];
        let mut all_gone = true;
        for &index in &self.alive {
            let piece = &self.pieces[index as usize];
            ends[piece.end as usize] = true;
            all_gone = all_gone && piece.gone_at >= 0.0;
            self.gone_at = SimMath::max(self.gone_at, piece.gone_at);
        }

        if !all_gone {
            self.gone_at = -1.0;
        }

        self.end = if ends[TimelineEnd::Capped as usize] {
            TimelineEnd::Capped
        } else if ends[TimelineEnd::Afloat as usize] {
            TimelineEnd::Afloat
        } else if ends[TimelineEnd::Aground as usize] {
            TimelineEnd::Aground
        } else {
            TimelineEnd::Gone
        };
    }

    /// A piece whose hinge has formed parts there into two, aft then fore (HullBreak.Split).
    fn break_pieces(&mut self) {
        let breaking = self.breaking.take().expect("the break");
        let alive = self.alive.clone();
        for index in alive {
            let whole = index as usize;
            if self.pieces[whole].has_ended() {
                continue;
            }

            let span = Vec2::new(self.spans[whole * 2], self.spans[(whole * 2) + 1]);
            if breaking.follow(&mut self.pieces[whole], span, self.alive.len() as i32) == -1 {
                continue;
            }

            let at = self.pieces.len() as i32;
            let x = breaking.at(self.pieces[whole].hinge);
            let parted = breaking.split(&mut self.pieces[whole], span, at);
            self.pieces[whole].close();
            let cut = parted[1].state.seconds;
            let mut now = Vec::new();
            for &other in &self.alive {
                if other != index {
                    now.push(other);
                    continue;
                }

                now.push(at);
                now.push(at + 1);
            }

            self.alive = now;
            for (side, piece) in parted.into_iter().enumerate() {
                self.pieces.push(piece);
                if side == 0 {
                    self.spans.push(span.x);
                    self.spans.push(x);
                } else {
                    self.spans.push(x);
                    self.spans.push(span.y);
                }

                self.parents.push(index);
                self.born.push(cut);
            }

            for side in 0..2 {
                let made = (at + side) as usize;
                let child_span = Vec2::new(self.spans[made * 2], self.spans[(made * 2) + 1]);
                let child = &self.pieces[made];
                let more = breaking.gaps(child, child_span, &child.state, self.alive.len() as i32);
                let gaps = child.gaps_of(&child.state, Some(&more));
                self.pieces[made].note(&gaps);
            }
        }

        self.breaking = Some(breaking);
    }

    /// All cut to the shortest step, then to land on the first ceiling or sill any crosses.
    fn next(&mut self, stepping: &[i32]) -> Vec<FloodState> {
        let mut nexts = Vec::with_capacity(stepping.len());
        let mut used = Vec::with_capacity(stepping.len());
        let mut seconds = f64::INFINITY;
        for &index in stepping {
            let piece = &self.pieces[index as usize];
            let next = piece.stepper.borrow_mut().advance(&piece.state);
            used.push(next.seconds - piece.state.seconds);
            seconds = SimMath::min(seconds, next.seconds - piece.state.seconds);
            nexts.push(next);
        }

        for at in 0..stepping.len() {
            if used[at] > seconds {
                nexts[at] = Self::stepped(
                    &self.pieces[stepping[at] as usize],
                    seconds,
                    nexts[at].next_step,
                );
            }
        }

        let mut afters = Vec::with_capacity(stepping.len());
        let mut first = Vec2::new(1.0, -1.0);
        let mut landing: i32 = -1;
        for at in 0..stepping.len() {
            let more = self.more(stepping[at], &nexts[at]);
            let piece = &self.pieces[stepping[at] as usize];
            let after = piece.gaps_of(&nexts[at], Some(&more));
            let found = piece.first_crossing(&after);
            afters.push(after);
            if found.x < first.x {
                first = found;
                landing = at as i32;
            }
        }

        if landing == -1 {
            for at in 0..stepping.len() {
                self.pieces[stepping[at] as usize].note(&afters[at]);
            }

            return nexts;
        }

        let landing = landing as usize;
        let lands = stepping[landing];
        let crossing = first.y as i32;
        self.pieces[lands as usize].land(crossing);
        let mut low = 0.0;
        let mut low_gap = self.pieces[lands as usize].gap(crossing);
        let mut high = seconds;
        let mut high_gap = afters[landing][crossing as usize];
        let mut landed = nexts[landing].clone();
        let mut gaps = afters[landing].clone();
        let mut taken = seconds;
        for _ in 0..Self::LAND_TRIES {
            taken = low + ((high - low) * low_gap / (low_gap - high_gap));
            {
                let piece = &self.pieces[lands as usize];
                landed = piece.stepper.borrow_mut().step(&piece.state, taken);
            }

            let more = self.more(lands, &landed);
            gaps = self.pieces[lands as usize].gaps_of(&landed, Some(&more));
            let gap = gaps[crossing as usize];
            if SimMath::abs(gap) <= Self::REACHED {
                break;
            }

            if gap > 0.0 {
                low = taken;
                low_gap = gap;
            } else {
                high = taken;
                high_gap = gap;
            }
        }

        landed.above = self.pieces[lands as usize].stepper.borrow().above(&landed);
        landed.next_step = nexts[landing].next_step;
        self.pieces[lands as usize].note(&gaps);
        for at in 0..stepping.len() {
            if at == landing {
                nexts[at] = landed.clone();
                continue;
            }

            let index = stepping[at] as usize;
            nexts[at] = Self::stepped(&self.pieces[index], taken, nexts[at].next_step);
            let more = self.more(stepping[at], &nexts[at]);
            let gaps = self.pieces[index].gaps_of(&nexts[at], Some(&more));
            self.pieces[index].note(&gaps);
        }

        nexts
    }

    /// next_step kept as the step it was cut from had it.
    fn stepped(piece: &BakePiece, seconds: f64, next_step: f64) -> FloodState {
        let mut stepper = piece.stepper.borrow_mut();
        let mut next = stepper.step(&piece.state, seconds);
        next.above = stepper.above(&next);
        next.next_step = next_step;
        next
    }

    /// HullBreak.Gaps; none without breaking.
    fn more(&self, index: i32, at: &FloodState) -> Vec<f64> {
        let Some(breaking) = &self.breaking else {
            return Vec::new();
        };

        let whole = index as usize;
        let span = Vec2::new(self.spans[whole * 2], self.spans[(whole * 2) + 1]);
        breaking.gaps(&self.pieces[whole], span, at, self.alive.len() as i32)
    }

    fn keep(&mut self, stepping: &[i32]) {
        self.times.push(self.seconds);
        let at = self.passed.len();
        self.passed.resize(at + self.passages.len(), 0.0);
        for &index in stepping {
            let index = index as usize;
            while self.passage_of.len() <= index {
                let names = self.pieces[self.passage_of.len()]
                    .stepper
                    .borrow()
                    .opening_names()
                    .to_vec();
                let found = names
                    .iter()
                    .map(|name| {
                        self.passages
                            .iter()
                            .position(|passage| passage == name)
                            .map_or(-1, |passage| passage as i32)
                    })
                    .collect();
                self.passage_of.push(found);
            }

            let piece = &self.pieces[index];
            for (opening, &passage) in self.passage_of[index].iter().enumerate() {
                if passage != -1 {
                    self.passed[at + passage as usize] += SimMath::abs(piece.state.moved[opening]);
                }
            }
        }

        self.alive_of.push(self.alive.clone());
        let mut held = 0.0;
        for &index in &self.alive {
            let piece = &self.pieces[index as usize];
            let state = &piece.state;
            for water in &state.water {
                held += water;
            }

            self.seas.push(state.sea);
            self.rotations.extend_from_slice(&state.rotation);
            self.heads.extend_from_slice(&state.heads);
            self.waters.extend_from_slice(&state.water);
            self.pockets.extend_from_slice(&piece.pressures);
            if !state.lit.is_empty() {
                self.lits.extend_from_slice(&state.lit);
            } else {
                self.lits
                    .extend(std::iter::repeat_n(Power::Main as u8, state.water.len()));
            }
        }

        self.water_held.push(held);
    }

    /// kind: sea, rotation, heads, water, pockets.
    fn kept(&mut self, kind: usize) -> Vec<f64> {
        if self.pieces.len() == 1 {
            return match kind {
                0 => self.seas.clone(),
                1 => self.rotations.clone(),
                2 => self.heads.clone(),
                3 => self.waters.clone(),
                _ => self.pockets.clone(),
            };
        }

        if self.leafed.is_none() {
            self.leafed = Some(self.by_leaf());
        }

        self.leafed.as_ref().expect("the states by leaf").numbers[kind].clone()
    }

    /// Each leaf's numbers as the piece then holding it had them, cells found by name.
    fn by_leaf(&self) -> Leafed {
        let mut made = Leafed {
            numbers: vec![Vec::new(); 5],
            lits: Vec::new(),
        };
        let leaf_pieces = self.leaves();
        let mut places: IndexMap<(i32, i32), Vec<i32>> = IndexMap::new();
        let mut pose_at = 0;
        let mut cell_at = 0;
        for state in 0..self.times.len() {
            let alive = &self.alive_of[state];
            let mut starts = vec![0; alive.len()];
            let mut cells_from = cell_at;
            for at in 0..alive.len() {
                starts[at] = cells_from;
                cells_from += self.cells_of(alive[at]) as usize;
            }

            for &leaf in &leaf_pieces {
                let holder = self.holder(alive, leaf) as usize;
                let pose = pose_at + holder;
                made.numbers[0].push(self.seas[pose]);
                made.numbers[1].extend_from_slice(&self.rotations[pose * 9..(pose * 9) + 9]);
                let place = places.entry((leaf, alive[holder])).or_insert_with(|| {
                    Self::cells_in(
                        &self.pieces[leaf as usize],
                        &self.pieces[alive[holder] as usize],
                    )
                });
                for &placed in place.iter().take(self.cells_of(leaf) as usize) {
                    let at = (starts[holder] as i64 + placed as i64) as usize;
                    made.numbers[2].push(self.heads[at]);
                    made.numbers[3].push(self.waters[at]);
                    made.numbers[4].push(self.pockets[at]);
                    made.lits.push(self.lits[at]);
                }
            }

            pose_at += alive.len();
            cell_at = cells_from;
        }

        made
    }

    /// The first piece alive whose span takes in the leaf's.
    fn holder(&self, alive: &[i32], leaf: i32) -> i32 {
        let leaf = leaf as usize;
        for (at, &piece) in alive.iter().enumerate() {
            let piece = piece as usize;
            if self.spans[piece * 2] <= self.spans[leaf * 2]
                && self.spans[(leaf * 2) + 1] <= self.spans[(piece * 2) + 1]
            {
                return at as i32;
            }
        }

        -1
    }

    /// By name, the first of a name; -1 for none.
    fn cells_in(leaf: &BakePiece, piece: &BakePiece) -> Vec<i32> {
        let mut first: IndexMap<String, i32> = IndexMap::new();
        {
            let stepper = piece.stepper.borrow();
            for cell in 0..piece.state.water.len() as i32 {
                first.entry(stepper.cell_name(cell)).or_insert(cell);
            }
        }

        let stepper = leaf.stepper.borrow();
        (0..leaf.state.water.len() as i32)
            .map(|cell| first.get(&stepper.cell_name(cell)).copied().unwrap_or(-1))
            .collect()
    }

    /// The boat's side up past its list limit, or she is past her beam ends either way.
    pub fn boats_useless(rotation: &[f64], boat: &ShipFitting) -> bool {
        let leaning = rotation[7] * boat.side as f64;
        -leaning >= Attitude::sine_of_degrees(boat.list_limit_deg) || rotation[8] < 0.0
    }

    /// On the same second, the first list's first.
    pub fn merged(
        first: &[sink_timeline::Event],
        second: &[sink_timeline::Event],
    ) -> Vec<sink_timeline::Event> {
        let mut made = Vec::with_capacity(first.len() + second.len());
        let mut at = 0;
        for happened in first {
            while at < second.len() && second[at].seconds < happened.seconds {
                made.push(second[at].clone());
                at += 1;
            }

            made.push(happened.clone());
        }

        while at < second.len() {
            made.push(second[at].clone());
            at += 1;
        }

        made
    }
}
