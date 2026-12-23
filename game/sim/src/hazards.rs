//! A crate at rest is passed over until something reaches it: stepped, it would come out the same.

use crate::body_hold::BodyHold;
use crate::brawl_rules::BrawlRules;
use crate::currents::Currents;
use crate::faces::Up;
use crate::match_config::MatchConfig;
use crate::match_state::MatchState;
use crate::movement::Movement;
use crate::pieces::Pieces;
use crate::plane_shapes::PlaneShapes;
use crate::player_state::PlayerBody;
use crate::player_state::PlayerState;
use crate::prop_kind::PropKind;
use crate::prop_stands::PropStands;
use crate::prop_state::PropBody;
use crate::prop_state::PropState;
use crate::room_burst::RoomBurst;
use crate::shared::Shared;
use crate::ship_layout::ShipLayout;
use crate::ship_pose::ShipPose;
use crate::ship_prop::ShipProp;
use crate::shove_resolver;
use crate::sim_event::SimEvent;
use crate::sim_math::SimMath;
use crate::sinking::cell_map::CellMap;
use crate::sinking::ship_structure::ShipStructure;
use crate::spatial_index::SpatialIndex;
use crate::surfaces;
use crate::surfaces::ObstacleBody;
use crate::surfaces::RailBody;
use crate::surfaces::Surfaces;
use crate::ticks::Ticks;
use crate::vec2::Vec2;
use crate::vec3::Vec3;
use std::sync::Arc;

/// What Step's stirring left for StepCrates.
struct Stirred<'a> {
    rolled: bool,
    loose: &'a [i32],
    unhung: &'a [i32],
    crates: &'a mut Vec<i32>,
}

/// `by` and `by_crate` are -1 for neither.
#[derive(Clone, Copy, Debug)]
pub struct Blow {
    pub railing: i32,
    pub amount: f64,
    pub by: i32,
    pub by_crate: i32,
}

/// How a tick takes a crate: `None` when it is not loose aboard.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Default)]
pub enum Turn {
    #[default]
    None = 0,
    Rests = 1,
    Steps = 2,
}

pub struct Hazards {
    /// Tests: every crate stepped every tick, to prove passing over changes nothing.
    pub never_rest: bool,
    rules: Arc<BrawlRules>,
    layout: Arc<ShipLayout>,
    /// Each as it stands or lies now: a fallen one's half and height are those it lies in.
    props: Vec<ShipProp>,
    fell: Vec<i32>,
    /// Per prop, its width over its height along her x and z: the slope it holds to (ADR 0304).
    holds: Vec<[f64; 2]>,
    least_hold: f64,
    tipping: Vec<(i32, i32, Vec3)>,
    kinds: Vec<Arc<PropKind>>,
    solid: Vec<u8>,
    grips: Vec<f64>,
    lifts: Vec<f64>,
    surfaces: Shared<Surfaces>,
    piece: i32,
    pieces: Option<Shared<Pieces>>,
    currents: Option<Shared<Currents>>,
    /// Per crate, 1 while it is over this piece's stretch.
    aboard: Vec<u8>,
    stagger_ticks: i32,
    hitstop_ticks: i32,
    hitstop_braced_ticks: i32,
    credit_window_ticks: i32,
    struck_ticks: i32,
    /// Kept: the crates honour them many times a tick, and only a break changes them.
    broken: Vec<i32>,
    /// What a crate moving among them may wake (Settle); `shapes` is -1 before the first step.
    at_rest: PropStands,
    rested_on: Vec<i32>,
    shapes: i32,
    doors_shut: Vec<f64>,
    /// Kept from tick to tick to spare allocations; none is filled while it is read.
    loose: Vec<i32>,
    unhung: Vec<i32>,
    stepped: Vec<i32>,
    stirring: Vec<i32>,
    reached: Vec<i32>,
    /// The last contact pass of this step each prop is still asked in.
    due: Vec<i8>,
    /// 1 while a box held where the slope pulls it rests there, asked again each `NAP` ticks.
    pinned: Vec<u8>,
    /// 1 while a box afloat, held where it drifts, is left where it is between two looks.
    still: Vec<u8>,
    /// What held a box this tick: bit 1 from its pull's left, bit 2 from its right.
    pins: Vec<u8>,
    /// The way each prop set off this tick, a unit, or zero for one that did not.
    pulls: Vec<Vec2>,
    slope: f64,
    now: i32,
    /// Whether any of her props is a box: with none, no pass asks more than it ever did.
    boxes: bool,
    /// While the deck is no steeper than `least_grip`, every crate at rest holds, unasked.
    rest_cells: Vec<i32>,
    rest_roofs: Vec<f64>,
    looked_in: Option<Arc<CellMap>>,
    least_grip: f64,
    /// `feet_before` and `came_from` as the tick's move began.
    turn: Vec<u8>,
    feet_before: Vec<f64>,
    came_from: Vec<Vec2>,
    /// By seat, metres of `Movement::PART_STEP` its body has been put out this tick.
    pub eased: Vec<f64>,
}

impl Hazards {
    /// Metres a box prop may be into what it touches and still rest.
    const FLUSH: f64 = 1e-4;

    /// How square on to a body's push what backs a prop holds it: a cosine.
    const BACKED: f64 = 0.7;

    /// Ticks a pinned box rests between two looks at what holds it.
    const NAP: i32 = 8;

    /// Metres across the squares whose pinned boxes are looked at on the same tick.
    const NAP_SQUARE: f64 = 8.0;

    /// The sine of the angle off a contact's normal within which it alone holds against a pull.
    const SQUARE_ON: f64 = 0.02;

    /// World metres a resting crate stays clear of its cell's water and ceiling: past any rounding.
    pub const DRY_MARGIN: f64 = 0.01;

    pub const UNKNOWN_CELL: i32 = -2;

    /// Metres past a crate's reach: past any float32 rounding of the offset (RunIntoBodies).
    pub const REACH_SLACK: f64 = 0.001;

    pub fn new(
        config: Arc<MatchConfig>,
        surfaces: Shared<Surfaces>,
        piece: i32,
        pieces: Option<Shared<Pieces>>,
        currents: Option<Shared<Currents>>,
    ) -> Self {
        let rules = config.rules.clone();
        let layout = config.ship.clone();
        let props = config.ship.props.clone();
        let count = props.len();
        let mut kinds = Vec::new();
        let mut solid = Vec::new();
        let mut grips = Vec::new();
        let mut lifts = Vec::new();
        let mut least_grip = f64::INFINITY;
        for prop in &props {
            let kind = prop.prop_kind().expect("every prop of hers has a kind");
            solid.push(if kind.solid { 1 } else { 0 });
            grips.push(prop.grip_angle_deg);
            lifts.push(kind.lift(&rules, prop.height));
            kinds.push(kind);
            least_grip = SimMath::min(least_grip, prop.grip_angle_deg);
        }

        let falls = |prop: &ShipProp| prop.lying(0) > 0.0 || prop.lying(1) > 0.0;
        let holds: Vec<[f64; 2]> = (props.iter().zip(&kinds))
            .map(|(prop, kind)| {
                [0, 1].map(|axis| {
                    let across = prop.lying(axis);
                    if kind.solid && kind.harmless && across > 0.0 {
                        across / prop.height
                    } else {
                        f64::INFINITY
                    }
                })
            })
            .collect();
        let least_hold =
            (holds.iter().flatten()).fold(f64::INFINITY, |least, &hold| SimMath::min(least, hold));
        let boxes = props.iter().any(|prop| prop.half != Vec2::ZERO)
            || (rules.fall_over_speed > 0.0 && props.iter().any(falls));
        let at_rest = PropStands::new(&config.ship, SpatialIndex::bounds_of(&config.ship));
        let doors = surfaces.borrow().doors.borrow().count() as usize;
        let stagger_ticks = Ticks::from_seconds(rules.stagger);
        let hitstop_ticks = Ticks::from_seconds(rules.hitstop);
        let hitstop_braced_ticks = Ticks::from_seconds(rules.hitstop_braced);
        let credit_window_ticks = Ticks::from_seconds(rules.credit_window);
        let struck_ticks = Ticks::from_seconds(rules.struck_stagger);
        Hazards {
            never_rest: false,
            rules,
            layout,
            fell: vec![0; props.len()],
            holds,
            least_hold,
            tipping: Vec::new(),
            props,
            kinds,
            solid,
            grips,
            lifts,
            surfaces,
            piece,
            pieces,
            currents,
            aboard: vec![1; count],
            stagger_ticks,
            hitstop_ticks,
            hitstop_braced_ticks,
            credit_window_ticks,
            struck_ticks,
            broken: Vec::new(),
            at_rest,
            rested_on: vec![0; count],
            shapes: -1,
            doors_shut: vec![0.0; doors],
            loose: Vec::new(),
            unhung: Vec::new(),
            stepped: Vec::new(),
            stirring: Vec::new(),
            reached: Vec::new(),
            due: vec![0; count],
            pinned: vec![0; count],
            still: vec![0; count],
            pins: vec![0; count],
            pulls: vec![Vec2::ZERO; count],
            slope: 0.0,
            now: 0,
            boxes,
            rest_cells: vec![Self::UNKNOWN_CELL; count],
            rest_roofs: vec![0.0; count],
            looked_in: None,
            least_grip,
            turn: vec![0; count],
            feet_before: vec![0.0; count],
            came_from: vec![Vec2::ZERO; count],
            eased: vec![0.0; config.seats as usize],
        }
    }

    pub fn currents(&self) -> Option<Shared<Currents>> {
        self.currents.clone()
    }

    /// Funnels land first; once she stands on any face but her decks, loose cargo goes to sea.
    pub fn step(
        &mut self,
        state: &mut MatchState,
        pose: &Arc<ShipPose>,
        tick: i32,
        events: &mut Vec<SimEvent>,
    ) {
        self.shape(state);
        let here = pose.of_piece(self.piece);
        // Off her decks a funnel strikes nobody: the bodies' points are in another frame.
        if state.up[self.piece as usize] == Up::Deck as i32 {
            self.strike(state, &here, tick, events);
        }

        self.broken = state.broken_railings();
        let rolled = state.up[self.piece as usize] != Up::Deck as i32;
        let shapes = self.surfaces.borrow().shapes;
        if shapes != self.shapes {
            self.shapes = shapes;
            self.unrest();
        }

        for index in self.by_moved_doors() {
            self.at_rest.take(index);
        }

        let mut loose = std::mem::take(&mut self.loose);
        let mut unhung = std::mem::take(&mut self.unhung);
        let mut crates = std::mem::take(&mut self.stepped);
        loose.clear();
        unhung.clear();
        self.now = tick;
        self.stirring_into(state, pose, rolled, &mut loose, &mut unhung, &mut crates);
        // Laid at once, so what rests by one going over is asked up by the box it lies in.
        let tipped = !self.tipping.is_empty();
        for (prop, way, at) in self.tipping.drain(..) {
            let crate_ = &mut state.props[prop as usize];
            (crate_.pos, crate_.fell, crate_.fell_at) = (at, way, tick);
        }

        if tipped {
            self.shape(state);
        }

        let stirred = Stirred {
            rolled,
            loose: &loose,
            unhung: &unhung,
            crates: &mut crates,
        };
        self.step_crates(state, pose, &here, tick, events, stirred);
        self.loose = loose;
        self.unhung = unhung;
        self.stepped = crates;
    }

    fn step_crates(
        &mut self,
        state: &mut MatchState,
        pose: &Arc<ShipPose>,
        here: &Arc<ShipPose>,
        tick: i32,
        events: &mut Vec<SimEvent>,
        stirred: Stirred<'_>,
    ) {
        let Stirred {
            rolled,
            loose,
            unhung,
            crates,
        } = stirred;
        self.lose(state, unhung, tick, events);
        if loose.is_empty() {
            return;
        }

        if rolled {
            self.lose(state, loose, tick, events);
            return;
        }

        self.stand(state, pose);
        let shapes = self.surfaces.borrow().shapes;
        if shapes != self.shapes {
            // Her shape changed as the crates were told where they stand: none rests.
            self.shapes = shapes;
            self.unrest();
            crates.clear();
            crates.extend_from_slice(loose);
            for &crate_ in crates.iter() {
                self.turn[crate_ as usize] = Turn::Steps as u8;
            }
        }

        for index in self.by_moved_doors() {
            self.wake(state, crates, index);
        }

        if crates.len() < loose.len() {
            let mut stirring = std::mem::take(&mut self.stirring);
            stirring.clear();
            stirring.extend_from_slice(crates);
            for &crate_ in &stirring {
                self.stir_near(state, crates, crate_);
            }

            self.stirring = stirring;
        }

        self.slope = here.slope_deg();
        for &index in crates.iter() {
            let crate_ = &state.props[index as usize];
            let left = crate_.body == PropBody::Floating
                && crate_.vel == Vec3::ZERO
                && self.naps(crate_.pos);
            if !left {
                self.still[index as usize] = 0;
            }
        }

        self.forces(state, crates, here);
        for &index in crates.iter() {
            let vel = state.props[index as usize].vel;
            self.pulls[index as usize] = Vec2::new(vel.x, vel.z).normalized();
        }

        self.move_crates(state, crates, pose, tick, events);
        self.run_into_bodies(state, crates, pose, tick, events);
        self.ground(state, crates);
        self.sea(state, crates, here, tick, events);
        for &crate_ in crates.iter() {
            self.stand_one(state, crate_, pose);
        }

        self.settle(state, crates);
    }

    /// A crate rests while still on one floor, within its grip, the water short of lifting it.
    fn stirring_into(
        &mut self,
        state: &MatchState,
        pose: &Arc<ShipPose>,
        rolled: bool,
        loose: &mut Vec<i32>,
        unhung: &mut Vec<i32>,
        crates: &mut Vec<i32>,
    ) {
        for turn in self.turn.iter_mut() {
            *turn = Turn::None as u8;
        }

        let here = pose.of_piece(self.piece);
        let slope = here.slope_deg();
        let all_hold = slope <= self.least_grip;
        let same_cells = match (&here.cells, &self.looked_in) {
            (Some(cells), Some(looked_in)) => Arc::ptr_eq(cells, looked_in),
            (None, None) => true,
            _ => false,
        };
        if !same_cells {
            self.looked_in = here.cells.clone();
            for cell in self.rest_cells.iter_mut() {
                *cell = Self::UNKNOWN_CELL;
            }
        }

        let broken = self.is_broken();
        let standing = &pose.standing;
        let spans = if broken {
            self.pieces
                .as_ref()
                .expect("broken, she has pieces")
                .borrow()
                .walked(standing)
        } else {
            Vec::new()
        };
        // The at-rest grid read per crate where C# reads it once: Take() changes only its own.
        let passing = !self.never_rest;
        let basis = here.transform.basis;
        let up = basis.y().y;
        let upright = up > Self::DRY_MARGIN;
        let along_x = basis.x().y;
        let along_z = basis.z().y;
        let origin = here.transform.origin.y;
        let levels = &here.levels;
        let celled = !levels.is_empty();
        let pull = here.ship_gravity(self.rules.gravity);
        let steepest = SimMath::max(SimMath::abs(pull.x), SimMath::abs(pull.z));
        let tipping = self.rules.fall_over_speed > 0.0
            && pull.y < 0.0
            && steepest > -pull.y * self.least_hold;
        crates.clear();
        for crate_ in &state.props {
            let prop = crate_.prop as usize;
            let body = crate_.body;
            let loose_here = body != PropBody::Lost && body < PropBody::Hung;
            if broken {
                let over = Pieces::piece_in(standing, &spans, crate_.pos.x);
                self.aboard[prop] = if over == self.piece { 1 } else { 0 };
                // Over the tear between two pieces no piece steps it: the sea has it, told once.
                if over == -1 && loose_here && standing.first() == Some(&self.piece) {
                    unhung.push(crate_.prop);
                }
            }

            if self.aboard[prop] == 0 || !loose_here {
                // Held, hung or over another piece: not at rest here, wherever it comes back.
                self.at_rest.take(crate_.prop);
                if self.aboard[prop] == 1
                    && body == PropBody::Hung
                    && (rolled || self.span_gone(crate_, pose))
                {
                    unhung.push(crate_.prop);
                }

                continue;
            }

            loose.push(crate_.prop);
            if tipping && crate_.fell == 0 && body == PropBody::Grounded {
                // One held up is asked again an eighth of the ticks: the asking reads her walls.
                let way = if (self.now + crate_.prop) % 8 == 0 {
                    self.tips(crate_.prop, pull)
                } else {
                    0
                };
                let lies = if way == 0 {
                    None
                } else {
                    self.lies_at(crate_, way, &state.seats)
                };
                if let Some(at) = lies {
                    self.tipping.push((crate_.prop, way, at));
                    self.at_rest.take(crate_.prop);
                }
            }

            if passing && self.at_rest.gone[prop] == 0 {
                let pos = crate_.pos;
                if body == PropBody::Grounded
                    && crate_.vel == Vec3::ZERO
                    && pos == self.at_rest.feet[prop]
                    && crate_.surface == self.rested_on[prop]
                    && (all_hold
                        || slope <= self.grips[prop]
                        || (self.pinned[prop] == 1 && self.naps(pos)))
                {
                    let mut short_of = false;
                    if upright {
                        let mut level = 0.0;
                        let mut roof = f64::INFINITY;
                        if celled {
                            let mut cell = self.rest_cells[prop];
                            if cell == Self::UNKNOWN_CELL {
                                cell = self.rest_cell(prop, pos, &here);
                            }

                            if cell != CellMap::NONE {
                                level = levels[cell as usize];
                                roof = self.rest_roofs[prop];
                            }
                        }

                        let plane = (along_x * pos.x) + (along_z * pos.z) + origin;
                        short_of = level
                            < plane + (up * (pos.y + self.lifts[prop] - Self::DRY_MARGIN))
                            && level < plane + (up * roof) - Self::DRY_MARGIN;
                    }

                    if short_of || here.water_height(pos) - pos.y < self.lifts[prop] {
                        self.turn[prop] = Turn::Rests as u8;
                        continue;
                    }
                }

                self.at_rest.take(crate_.prop);
            }

            self.turn[prop] = Turn::Steps as u8;
            crates.push(crate_.prop);
        }
    }

    /// A pinned box rests through her slope until its square's tick comes round.
    fn naps(&self, pos: Vec3) -> bool {
        let square = (SimMath::floor_to_int(pos.x / Self::NAP_SQUARE) * 3)
            + (SimMath::floor_to_int(pos.z / Self::NAP_SQUARE) * 5)
            + (SimMath::floor_to_int(pos.y) * 7);
        (self.now + square).rem_euclid(Self::NAP) != 0
    }

    fn is_broken(&self) -> bool {
        match &self.pieces {
            Some(pieces) => pieces.borrow().count() > 1,
            None => false,
        }
    }

    /// Looked for once while it rests there, its ceiling kept.
    fn rest_cell(&mut self, prop: usize, pos: Vec3, pose: &ShipPose) -> i32 {
        let looked = pose.cell_at(pos);
        self.rest_cells[prop] = looked;
        self.rest_roofs[prop] = if looked == CellMap::NONE {
            f64::INFINITY
        } else {
            pose.cells
                .as_ref()
                .expect("a pose with levels keeps its cells")
                .ceiling_of(looked)
        };
        looked
    }

    /// Still, on a floor that keeps still (no lid, no lift), touching nothing: rests from next tick.
    fn settle(&mut self, state: &mut MatchState, crates: &[i32]) {
        for &index in crates {
            let crate_ = &mut state.props[index as usize];
            self.at_rest.take(crate_.prop);
            let held = self.is_held(crate_);
            let pinned = held && crate_.body == PropBody::Grounded;
            self.pinned[crate_.prop as usize] = u8::from(pinned);
            self.still[crate_.prop as usize] = u8::from(held && crate_.body == PropBody::Floating);
            if held {
                crate_.vel = Vec3::ZERO;
            }

            if crate_.body != PropBody::Grounded
                || crate_.vel != Vec3::ZERO
                || crate_.surface < 0
                || crate_.surface >= self.surfaces.borrow().count()
                || self.surfaces.borrow().is_car(crate_.surface)
                || (!pinned && self.touches(crate_))
            {
                continue;
            }

            self.at_rest.shape(crate_);
            self.at_rest.put(crate_.prop, crate_.pos);
            self.rested_on[crate_.prop as usize] = crate_.surface;
            self.rest_cells[crate_.prop as usize] = Self::UNKNOWN_CELL;
        }
    }

    /// A box pulled by her slope or the water, held from both sides of the pull and no further on.
    fn is_held(&self, crate_: &PropState) -> bool {
        let prop = crate_.prop as usize;
        let moved = Vec2::new(crate_.pos.x, crate_.pos.z) - self.came_from[prop];
        if moved.length() > Self::FLUSH {
            return false;
        }

        match crate_.body {
            PropBody::Grounded => self.pins[prop] == 3 && self.slope > self.grips[prop],
            // Left alone this tick it has no pins, and is held as it was.
            PropBody::Floating => self.pins[prop] == 3 || self.still[prop] == 1,
            _ => false,
        }
    }

    fn unrest(&mut self) {
        self.at_rest.clear();
    }

    /// Crates at rest in the doorway of a door slid since last asked; maybe one twice.
    fn by_moved_doors(&mut self) -> Vec<i32> {
        let mut found = Vec::new();
        let surfaces = self.surfaces.borrow();
        let doors = surfaces.doors.borrow();
        for door in 0..self.doors_shut.len() {
            let shut = doors.shut_of(door as i32);
            if shut == self.doors_shut[door] {
                continue;
            }

            self.doors_shut[door] = shut;
            let way = doors.doorway(door as i32);
            let middle = way.get_center();
            found.extend(self.at_rest.near(
                middle.x,
                middle.y,
                SimMath::max(way.size.x, way.size.y) * 0.5,
                -1,
            ));
        }

        found
    }

    fn touches(&self, crate_: &PropState) -> bool {
        let prop = &self.props[crate_.prop as usize];
        let surfaces = self.surfaces.borrow();
        let railed = surfaces.box_rail_contacts(
            &RailBody {
                ship_point: crate_.pos,
                radius: prop.radius,
                surface: crate_.surface,
                step: self.rules.step_height,
                railing_height: self.rules.railing_height,
                near: false,
                bevel: 0.0,
            },
            prop.half,
        );
        // A box stands flush against her walls and its neighbours as her data has it: that rests.
        let flush = if prop.half == Vec2::ZERO {
            f64::NEG_INFINITY
        } else if crate_.fell != 0 {
            // Put out of a neighbour it is a rounding into it yet: stepped, it would move by it.
            0.0
        } else {
            Self::FLUSH
        };
        if railed.iter().any(|contact| contact.depth > flush) {
            return true;
        }

        let held = surfaces.box_contacts(
            &ObstacleBody {
                ship_point: crate_.pos,
                radius: prop.radius,
                body_height: prop.height,
                step: self.rules.step_height,
                except_prop: crate_.prop,
                crawl_height: f64::INFINITY,
                crawl_reach: -1.0,
                there: true,
            },
            prop.half,
        );
        held.iter().any(|contact| contact.depth > flush)
    }

    /// Stepped from here on, in index order, as if it had been all along: it has not moved.
    fn wake(&mut self, state: &MatchState, crates: &mut Vec<i32>, other: i32) {
        let prop = other as usize;
        if self.turn[prop] != Turn::Rests as u8 {
            return;
        }

        let pos = state.props[prop].pos;
        self.turn[prop] = Turn::Steps as u8;
        self.pins[prop] = 0;
        self.due[prop] = self.due_at_first(prop);
        self.at_rest.take(other);
        self.feet_before[prop] = pos.y;
        self.came_from[prop] = Vec2::new(pos.x, pos.z);
        let mut at = crates.len();
        while at > 0 && crates[at - 1] > other {
            at -= 1;
        }

        crates.insert(at, other);
    }

    fn stir_near(&mut self, state: &MatchState, crates: &mut Vec<i32>, crate_: i32) {
        let prop = crate_ as usize;
        if self.solid[prop] == 0 {
            return;
        }

        let radius = self.props[prop].reach();
        let pos = state.props[prop].pos;
        let mut reached = std::mem::take(&mut self.reached);
        self.at_rest
            .near_into(&mut reached, pos.x, pos.z, radius, crate_);
        // Her decks lie one over another: only what stands at its height can meet it.
        let step = self.rules.step_height;
        let (low, high) = (pos.y - step, pos.y + self.props[prop].height + step);
        for &index in &reached {
            let other = index as usize;
            let foot = self.at_rest.feet[other].y;
            if self.turn[other] == Turn::Rests as u8
                && foot < high
                && foot + self.props[other].height > low
            {
                self.wake(state, crates, index);
            }
        }

        self.reached = reached;
    }

    fn span_gone(&self, crate_: &PropState, pose: &ShipPose) -> bool {
        let span = self.props[crate_.prop as usize].railing;

        // Span -1 (only test_grab) reads her last railing's deck, as GDScript's railings[-1].
        let hung_on = if span < 0 {
            self.layout.railings.len() as i32 + span
        } else {
            span
        };
        self.broken.contains(&span)
            || pose.broken_railings.contains(&span)
            || pose.collapsed.contains(
                &self.layout.platforms[self.layout.railings[hung_on as usize].platform as usize]
                    .name,
            )
    }

    fn strike(
        &self,
        state: &mut MatchState,
        pose: &ShipPose,
        tick: i32,
        events: &mut Vec<SimEvent>,
    ) {
        for fall in &pose.falls {
            if fall.lands_at != tick {
                continue;
            }

            let fall_base = Vec2::new(fall.fitting.base.x, fall.fitting.base.z);
            for player in state.seats.iter_mut() {
                if player.piece != self.piece {
                    continue;
                }

                if player.is_out() || player.is_climbing() || player.body == PlayerBody::Swimming {
                    continue;
                }

                if !fall.covers(player.pos, self.rules.body_radius) {
                    continue;
                }

                let off = Vec2::new(player.pos.x, player.pos.z) - fall_base;
                let aside = Vec2::new(fall.along.y, -fall.along.x);
                let away = aside
                    * (if off.dot(aside) >= 0.0 { 1.0 } else { -1.0 })
                    * self.rules.struck_knockback;
                let moving = if player.is_frozen() {
                    player.held_vel
                } else {
                    player.vel
                };
                player.stagger_ticks = SimMath::max_i32(player.stagger_ticks, self.struck_ticks);
                player.bracing = false;
                player.freeze(Vec3::new(away.x, moving.y, away.y), self.hitstop_ticks);
                events.push(SimEvent::knocked_down(
                    tick,
                    player.seat,
                    &fall.fitting.name,
                ));
            }
        }
    }

    /// What stands loose before a room bursting is sent off as a shove sends it (ADR 0311).
    pub fn burst(
        &self,
        state: &mut MatchState,
        burst: &RoomBurst,
        structure: &ShipStructure,
        here: &ShipPose,
        tick: i32,
    ) {
        for index in 0..state.props.len() {
            let crate_ = &state.props[index];
            let prop = crate_.prop as usize;
            let gone = crate_.body == PropBody::Lost || crate_.body >= PropBody::Hung;
            if self.aboard[prop] == 0 || gone {
                continue;
            }

            let height = self.props[prop].height;
            let Some(sent) = burst.throws(&self.rules, structure, here, crate_.pos, height) else {
                continue;
            };
            let away = Vec2::new(sent.x, sent.z);
            let hit = shove_resolver::Hit::new(-1, index as i32, away.normalized());
            self.shove(state, &hit, 0, away.length(), tick);
        }
    }

    /// Her railing for one of this piece's Surfaces (Pieces.Rail).
    pub fn rail(&self, railing: i32) -> i32 {
        match &self.pieces {
            None => railing,
            Some(pieces) => pieces.borrow_mut().rail(self.piece, railing),
        }
    }

    /// Crate n is candidate first + n.
    pub fn candidates(
        &self,
        state: &MatchState,
        first: i32,
        origins: &[Vec2],
        reach: f64,
    ) -> Vec<shove_resolver::Candidate> {
        let mut near = Vec::new();
        {
            let surfaces = self.surfaces.borrow();
            for origin in origins {
                near.extend(surfaces.stands.near(
                    origin.x,
                    origin.y,
                    reach + self.rules.body_radius,
                    -1,
                ));
            }
        }

        near.sort_unstable();
        let mut found = Vec::new();
        let mut last = -1;
        for index in near {
            let crate_ = &state.props[index as usize];
            if index == last
                || !crate_.is_loose()
                || self.aboard[index as usize] == 0
                || self.solid[index as usize] == 0
            {
                continue;
            }

            last = index;
            let prop = &self.props[index as usize];
            found.push(
                shove_resolver::Candidate::new(first + index, crate_.pos, prop.radius, prop.height)
                    .boxed(prop.half),
            );
        }

        found
    }

    /// Weighed by the two masses, never faster than the shove: a light crate goes at its speed.
    pub fn shove(
        &self,
        state: &mut MatchState,
        hit: &shove_resolver::Hit,
        first: i32,
        speed: f64,
        tick: i32,
    ) {
        let MatchState { seats, props, .. } = state;
        let crate_ = &mut props[(hit.target - first) as usize];
        let mass = self.props[crate_.prop as usize].mass;

        // In Godot's 32-bit floats: a crate's speed is held to the bit (test_furniture).
        let mut sent = (hit.direction * SimMath::round_to_single(speed)).held();
        if mass > self.rules.body_mass {
            sent = (sent * SimMath::round_to_single(self.rules.body_mass)).held();
            sent = (sent / SimMath::round_to_single(mass)).held();
        }

        let before = Vec2::new(crate_.vel.x, crate_.vel.z);
        crate_.vel = Vec3::new(sent.x, crate_.vel.y, sent.y);
        crate_.shoved_by = hit.shover;
        crate_.shoved_at = tick;
        self.falls_over(crate_, seats, before, tick);
    }

    /// A strike that sped a light, slender prop up by `fall_over_speed` lays it that way.
    fn falls_over(&self, crate_: &mut PropState, seats: &[PlayerState], before: Vec2, tick: i32) {
        let speed = self.rules.fall_over_speed;
        let index = crate_.prop as usize;
        if speed <= 0.0
            || crate_.fell != 0
            || crate_.body != PropBody::Grounded
            || self.solid[index] == 0
            || !self.kinds[index].harmless
        {
            return;
        }

        // Sent, not stopped: what strikes another and is slowed by it stands.
        let after = Vec2::new(crate_.vel.x, crate_.vel.z);
        if after.length() <= before.length() {
            return;
        }

        // The way it can lie that the strike sent it most.
        let change = after - before;
        let prop = &self.layout.props[index];
        let along = if prop.lying(0) > 0.0 { change.x } else { 0.0 };
        let across = if prop.lying(1) > 0.0 { change.y } else { 0.0 };
        let (axis, sent) = if SimMath::abs(along) >= SimMath::abs(across) {
            (0, along)
        } else {
            (1, across)
        };
        let way = 1 + (2 * axis) + i32::from(sent < 0.0);
        if SimMath::abs(sent) < speed {
            return;
        }

        let Some(at) = self.lies_at(crate_, way, seats) else {
            return;
        };
        crate_.pos = at;
        crate_.fell = way;
        crate_.fell_at = tick;
    }

    /// Metres the box it lies in may be into her, a prop or a body: put out by less, none is thrown.
    const LAID_INTO: f64 = 0.05;

    /// Where it lies that way: its feet kept where they stood, else its head; None while held up.
    fn lies_at(&self, crate_: &PropState, way: i32, seats: &[PlayerState]) -> Option<Vec3> {
        let prop = &self.layout.props[crate_.prop as usize];
        let (half, height) = prop.laid(way);
        let along_x = way <= 2;
        let (laid, stood) = if along_x {
            (half.x, prop.half.x)
        } else {
            (half.y, prop.half.y)
        };
        let toward = if way % 2 == 1 {
            laid - stood
        } else {
            stood - laid
        };
        let put = |by: f64| {
            let shift = if along_x {
                Vec3::new(by, 0.0, 0.0)
            } else {
                Vec3::new(0.0, 0.0, by)
            };
            (crate_.pos + shift).held()
        };
        [toward, -toward]
            .into_iter()
            .map(put)
            .find(|&at| self.free_to_lie(crate_, at, half, height, seats))
            .or_else(|| (!self.seat_near(crate_, seats)).then(|| put(toward)))
    }

    /// Metres round a prop within which a body could be thrown by what its fall puts out.
    const NEAR: f64 = 2.5;

    /// With no body near, a pile goes over into her and itself, and is put out with none thrown.
    fn seat_near(&self, crate_: &PropState, seats: &[PlayerState]) -> bool {
        let at = crate_.pos;
        seats.iter().any(|seat| {
            !seat.is_out()
                && SimMath::abs(seat.pos.x - at.x) < Self::NEAR
                && SimMath::abs(seat.pos.z - at.z) < Self::NEAR
                && SimMath::abs(seat.pos.y - at.y) < Self::NEAR
        })
    }

    /// Nothing of her, no prop and no seat is where its box would lie: laid into one, it throws.
    fn free_to_lie(
        &self,
        crate_: &PropState,
        at: Vec3,
        half: Vec2,
        height: f64,
        seats: &[PlayerState],
    ) -> bool {
        let prop = &self.layout.props[crate_.prop as usize];
        let reach = self.rules.body_radius + prop.radius - Self::LAID_INTO;
        // Where each is a tick on: its box is laid at the next step, the strike's speed taken.
        let ahead = Ticks::SECONDS_PER_TICK;
        let then = at + (crate_.vel * ahead);
        let bodies = seats.iter().all(|seat| {
            let body = seat.pos + (seat.vel * ahead);
            seat.is_out()
                || SimMath::abs(body.x - then.x) >= half.x + reach
                || SimMath::abs(body.z - then.z) >= half.y + reach
                || body.y >= then.y + height
                || body.y + self.rules.body_height <= then.y
        });
        if !bodies {
            return false;
        }

        let surfaces = self.surfaces.borrow();
        let railed = surfaces.box_rail_contacts(
            &RailBody {
                ship_point: then,
                radius: prop.radius,
                surface: crate_.surface,
                step: self.rules.step_height,
                railing_height: self.rules.railing_height,
                near: false,
                bevel: 0.0,
            },
            half,
        );
        if railed.iter().any(|contact| contact.depth > Self::LAID_INTO) {
            return false;
        }

        let held = surfaces.box_contacts(
            &ObstacleBody {
                ship_point: then,
                radius: prop.radius,
                body_height: height,
                step: self.rules.step_height,
                except_prop: crate_.prop,
                crawl_height: f64::INFINITY,
                crawl_reach: -1.0,
                there: true,
            },
            half,
        );
        held.iter().all(|contact| contact.depth <= Self::LAID_INTO)
    }

    /// The way her slope lays a prop, by its tangents along her x and z; 0 while it holds.
    fn tips(&self, prop: i32, pull: Vec3) -> i32 {
        let holds = self.holds[prop as usize];
        // Each holds a little longer than the last, so a roomful goes over one after another.
        let (mut most, mut way) = (1.0 + (f64::from(prop % 8) * 0.025), 0);
        for (axis, along) in [pull.x, pull.z].into_iter().enumerate() {
            let over = SimMath::abs(along) / (-pull.y * holds[axis]);
            if over > most {
                most = over;
                way = 1 + (2 * axis as i32) + i32::from(along < 0.0);
            }
        }

        way
    }

    /// Each prop's box brought to how it stands or lies in the state.
    fn shape(&mut self, state: &MatchState) {
        for crate_ in &state.props {
            let index = crate_.prop as usize;
            if self.fell[index] != crate_.fell {
                self.fell[index] = crate_.fell;
                let (half, height) = self.layout.props[index].laid(crate_.fell);
                self.props[index].half = half;
                self.props[index].height = height;
            }
        }
    }

    /// True when the span is broken: gone from Surfaces at once.
    pub fn damage(
        &mut self,
        state: &mut MatchState,
        blow: Blow,
        pose: &Arc<ShipPose>,
        tick: i32,
        events: &mut Vec<SimEvent>,
    ) -> bool {
        let Blow {
            railing,
            amount,
            by,
            by_crate,
        } = blow;
        let span = railing as usize;
        if state.railing_hp[span] <= 0.0 {
            return true;
        }

        state.railing_hp[span] = SimMath::max(state.railing_hp[span] - amount, 0.0);
        if state.railing_hp[span] > 0.0 {
            return false;
        }

        events.push(SimEvent::railing_broke(tick, railing, by, by_crate));
        self.broken = state.broken_railings();
        self.stand(state, pose);
        true
    }

    /// The crate is credited to the shove that sent the body; a body in a hit-stop never slams.
    pub fn slams(
        &self,
        state: &mut MatchState,
        seat: i32,
        contact: &surfaces::Contact,
        tick: i32,
    ) -> bool {
        let MatchState { seats, props, .. } = state;
        let player = &mut seats[seat as usize];
        if !player.is_staggered() || player.is_frozen() {
            return false;
        }

        let crate_ = &mut props[contact.prop as usize];
        let normal = contact.normal;
        let mut body = Vec2::new(player.vel.x, player.vel.z);
        let mut cargo = Vec2::new(crate_.vel.x, crate_.vel.z);
        let meeting = (cargo - body).dot(normal);
        if meeting < self.rules.crate_impact_speed {
            return false;
        }

        let mass = self.props[crate_.prop as usize].mass;
        let total = mass + self.rules.body_mass;
        let parting = 1.0 + self.rules.crate_restitution;
        body = body + (normal * (parting * mass / total * meeting));
        cargo = cargo - (normal * (parting * self.rules.body_mass / total * meeting));
        player.vel = Vec3::new(body.x, player.vel.y, body.y);
        let before = Vec2::new(crate_.vel.x, crate_.vel.z);
        crate_.vel = Vec3::new(cargo.x, crate_.vel.y, cargo.y);
        if player.last_hit_by != -1 && tick - player.last_hit_at < self.credit_window_ticks {
            crate_.shoved_by = player.last_hit_by;
            crate_.shoved_at = tick;
        }
        self.falls_over(crate_, seats, before, tick);

        true
    }

    /// Furniture that gives way shares the speed into it by the two masses.
    pub fn gives(&self, state: &mut MatchState, seat: i32, contact: &surfaces::Contact) -> bool {
        let MatchState { seats, props, .. } = state;
        let player = &mut seats[seat as usize];
        let crate_ = &mut props[contact.prop as usize];
        if !self.kinds[crate_.prop as usize].gives_way || player.is_frozen() {
            return false;
        }

        let normal = contact.normal;
        let mut body = Vec2::new(player.vel.x, player.vel.z);
        let mut cargo = Vec2::new(crate_.vel.x, crate_.vel.z);
        let into = -body.dot(normal);
        let ahead = -cargo.dot(normal);
        // Pushed on, it would only be put back and the body let in after it, tick after tick.
        if into > ahead && self.backed(crate_, normal) {
            return false;
        }

        player.pos = player.pos + (Vec3::new(normal.x, 0.0, normal.y) * contact.depth);
        if into <= ahead {
            return true;
        }

        let mass = self.props[crate_.prop as usize].mass;
        let shared =
            ((self.rules.body_mass * into) + (mass * ahead)) / (self.rules.body_mass + mass);
        body = body + (normal * (into - shared));
        cargo = cargo - (normal * (shared - ahead));
        player.vel = Vec3::new(body.x, player.vel.y, body.y);
        crate_.vel = Vec3::new(cargo.x, crate_.vel.y, cargo.y);
        true
    }

    /// Whether her blockers or railings hold it within `backed_reach` the way a body pushes it.
    fn backed(&self, crate_: &PropState, normal: Vec2) -> bool {
        let reach = self.rules.backed_reach;
        if reach <= 0.0 || crate_.body != PropBody::Grounded {
            return false;
        }

        let prop = &self.props[crate_.prop as usize];
        let pushed = crate_.pos - (Vec3::new(normal.x, 0.0, normal.y) * reach);
        let against = |contact: &surfaces::Contact| {
            contact.prop == -1 && contact.normal.dot(normal) > Self::BACKED
        };
        let surfaces = self.surfaces.borrow();
        let blockers = surfaces.box_contacts(
            &ObstacleBody {
                ship_point: pushed,
                radius: prop.radius,
                body_height: prop.height,
                step: self.rules.step_height,
                except_prop: crate_.prop,
                crawl_height: f64::INFINITY,
                crawl_reach: -1.0,
                there: true,
            },
            prop.half,
        );
        if blockers.iter().any(against) {
            return true;
        }

        let railings = surfaces.box_rail_contacts(
            &RailBody {
                ship_point: pushed,
                radius: prop.radius,
                surface: crate_.surface,
                step: self.rules.step_height,
                railing_height: self.rules.railing_height,
                near: false,
                bevel: 0.0,
            },
            prop.half,
        );
        railings.iter().any(against)
    }

    /// Afloat, crate_float_pull of the downhill pull at any slope, dragged toward the current.
    fn forces(&self, state: &mut MatchState, crates: &[i32], pose: &Arc<ShipPose>) {
        let dt = Ticks::SECONDS_PER_TICK;
        let gravity = pose.ship_gravity(self.rules.gravity);
        let downhill = Vec2::new(gravity.x, gravity.z) * dt;
        let slope = pose.slope_deg();
        for &index in crates {
            let crate_ = &mut state.props[index as usize];
            if crate_.body == PropBody::Airborne {
                crate_.vel = crate_.vel + (gravity * dt);
                continue;
            }

            if crate_.body == PropBody::Floating {
                if self.still[index as usize] == 1 {
                    continue;
                }

                let mut afloat = Vec2::new(crate_.vel.x, crate_.vel.z)
                    + (downhill * self.rules.crate_float_pull);
                let flowing = match &self.currents {
                    None => Vec2::ZERO,
                    Some(currents) => currents.borrow_mut().at(pose, crate_.pos),
                };
                if flowing == Vec2::ZERO {
                    afloat = afloat * self.rules.crate_float_drag;
                } else {
                    afloat = flowing + ((afloat - flowing) * self.rules.crate_float_drag);
                }

                crate_.vel = Vec3::new(afloat.x, 0.0, afloat.y);
                continue;
            }

            let prop = &self.props[crate_.prop as usize];
            let mut planar = Vec2::new(crate_.vel.x, crate_.vel.z);
            if slope > prop.grip_angle_deg {
                planar = planar + downhill;
            }

            planar = planar.move_toward(Vec2::ZERO, prop.friction * dt);
            crate_.vel = Vec3::new(planar.x, crate_.vel.y, planar.y);
        }
    }

    /// The tick cut so no crate crosses more than its radius in a step.
    fn move_crates(
        &mut self,
        state: &mut MatchState,
        crates: &mut Vec<i32>,
        pose: &Arc<ShipPose>,
        tick: i32,
        events: &mut Vec<SimEvent>,
    ) {
        let mut steps = 1;
        for &index in crates.iter() {
            let crate_ = &state.props[index as usize];
            let prop = crate_.prop as usize;
            self.feet_before[prop] = crate_.pos.y;
            self.came_from[prop] = Vec2::new(crate_.pos.x, crate_.pos.z);
            self.pins[prop] = 0;
            let reach = Vec2::new(crate_.vel.x, crate_.vel.z).length() * Ticks::SECONDS_PER_TICK;
            // A box by the circle within its thinner side, not by its corners' rounding.
            let half = self.props[prop].half;
            let thin = self.props[prop].radius + SimMath::min(half.x, half.y);
            steps = SimMath::max_i32(steps, SimMath::ceil_to_int(reach / thin));
        }

        let dt = Ticks::SECONDS_PER_TICK / steps as f64;
        for _step in 0..steps {
            let mut at = 0;
            while at < crates.len() {
                let index = crates[at];
                let moving = {
                    let crate_ = &mut state.props[index as usize];
                    crate_.pos = crate_.pos + (crate_.vel * dt);
                    crate_.vel != Vec3::ZERO
                };
                if moving {
                    self.stand_one(state, index, pose);
                    self.stir_near(state, crates, index);
                }

                at = Self::after(crates, at, index);
            }

            for &index in crates.iter() {
                self.due[index as usize] = self.due_at_first(index as usize);
            }

            // Each meets the others where they stand now: Surfaces is told of each as it moves.
            for contact_pass in 0..Movement::CONTACT_PASSES {
                let mut held = false;
                at = 0;
                while at < crates.len() {
                    let index = crates[at];
                    // A box is asked again only once it or one standing by it has moved.
                    if i32::from(self.due[index as usize]) >= contact_pass {
                        let blocked = self.blockers(state, crates, index, tick);
                        let railed = self.railings(state, index, pose, tick, events);
                        if blocked || railed {
                            self.stand_one(state, index, pose);
                            self.stir_near(state, crates, index);
                            self.owe(state, index, contact_pass + 1);
                            held = true;
                        }
                    }

                    at = Self::after(crates, at, index);
                }

                if !held {
                    break;
                }
            }
        }
    }

    /// A round prop is asked in every pass, as ever; a box once, then as those by it move.
    fn due_at_first(&self, prop: usize) -> i8 {
        if self.props[prop].half == Vec2::ZERO || self.solid[prop] == 0 {
            i8::MAX
        } else if self.still[prop] == 1 {
            -1
        } else {
            0
        }
    }

    /// It moved: the boxes that may meet it where it stands now are asked up to pass `until`.
    fn owe(&mut self, state: &MatchState, index: i32, until: i32) {
        let at = index as usize;
        if !self.boxes || self.solid[at] == 0 {
            return;
        }

        let until = until as i8;
        self.due[at] = self.due[at].max(until);
        let pos = state.props[at].pos;
        let mut reached = std::mem::take(&mut self.reached);
        let reach = self.props[at].reach();
        (self.surfaces.borrow().stands).near_into(&mut reached, pos.x, pos.z, reach, index);
        for &near in &reached {
            // One left still is not asked: what moves against it moves off it alone.
            if self.still[near as usize] == 0 {
                let due = &mut self.due[near as usize];
                *due = (*due).max(until);
            }
        }

        self.reached = reached;
    }

    /// A crate woken in its turn may have come before the one at `at`.
    fn after(crates: &[i32], at: usize, crate_: i32) -> usize {
        if crates[at] == crate_ {
            return at + 1;
        }

        // C#'s IndexOf: -1, so 0 after it, for one not there.
        match crates.iter().position(|&other| other == crate_) {
            Some(found) => found + 1,
            None => 0,
        }
    }

    /// Met at the height its underside stood at before this tick's move. True when it moved it.
    fn blockers(
        &mut self,
        state: &mut MatchState,
        crates: &mut Vec<i32>,
        index: i32,
        tick: i32,
    ) -> bool {
        let crate_ = &state.props[index as usize];
        let prop = &self.props[crate_.prop as usize];
        let feet = Vec3::new(
            crate_.pos.x,
            self.feet_before[crate_.prop as usize],
            crate_.pos.z,
        );
        let contacts = self.surfaces.borrow().box_contacts(
            &ObstacleBody {
                ship_point: feet,
                radius: prop.radius,
                body_height: prop.height,
                step: self.rules.step_height,
                except_prop: crate_.prop,
                crawl_height: f64::INFINITY,
                crawl_reach: -1.0,
                there: true,
            },
            prop.half,
        );
        // A box only flush with what holds it is held, and asks no pass more; a fallen one is none.
        let boxed = prop.half != Vec2::ZERO && state.props[index as usize].fell == 0;
        let flush = if boxed {
            Self::FLUSH
        } else {
            f64::NEG_INFINITY
        };
        let mut blocked = false;
        for contact in &contacts {
            blocked |= contact.depth > flush;
            let pull = self.pulls[index as usize];
            if boxed && pull.dot(contact.normal) < 0.0 {
                let aside = pull.cross(contact.normal);
                let left = u8::from(aside <= Self::SQUARE_ON);
                let right = u8::from(aside >= -Self::SQUARE_ON) << 1;
                self.pins[index as usize] |= left | right;
            }

            if contact.prop == -1 {
                Self::hold(&mut state.props[index as usize], contact);
            } else {
                self.wake(state, crates, contact.prop);
                self.knock(state, index, contact.prop, contact, tick);
            }
        }

        blocked
    }

    /// The faster crate hands on its shover within credit_window.
    fn knock(
        &self,
        state: &mut MatchState,
        index: i32,
        other_index: i32,
        contact: &surfaces::Contact,
        tick: i32,
    ) {
        let MatchState { seats, props, .. } = state;
        let (mine_at, theirs_at) = (index as usize, other_index as usize);
        let normal = contact.normal;
        // Held as Godot's Vector3: the last digit says if the next pass still finds them meeting.
        props[mine_at].pos =
            (props[mine_at].pos + (Vec3::new(normal.x, 0.0, normal.y) * contact.depth)).held();
        let mut mine = Vec2::new(props[mine_at].vel.x, props[mine_at].vel.z);
        let mut theirs = Vec2::new(props[theirs_at].vel.x, props[theirs_at].vel.z);
        let toward = -mine.dot(normal);
        let back = theirs.dot(normal);
        let meeting = toward + back;
        if meeting <= 0.0 {
            return;
        }

        let impact = meeting >= self.rules.crate_impact_speed;
        let parting = 1.0
            + (if impact {
                self.rules.crate_restitution
            } else {
                0.0
            });
        let mass = self.props[props[mine_at].prop as usize].mass;
        let other_mass = self.props[props[theirs_at].prop as usize].mass;
        let total = mass + other_mass;
        mine = mine + (normal * (parting * other_mass / total * meeting));
        theirs = theirs - (normal * (parting * mass / total * meeting));
        let was = (
            Vec2::new(props[mine_at].vel.x, props[mine_at].vel.z),
            Vec2::new(props[theirs_at].vel.x, props[theirs_at].vel.z),
        );
        props[mine_at].vel = Vec3::new(mine.x, props[mine_at].vel.y, mine.y);
        props[theirs_at].vel = Vec3::new(theirs.x, props[theirs_at].vel.y, theirs.y);
        if !impact {
            return;
        }

        self.falls_over(&mut props[mine_at], seats, was.0, tick);
        self.falls_over(&mut props[theirs_at], seats, was.1, tick);

        let (hitter, struck) = if toward >= back {
            (mine_at, theirs_at)
        } else {
            (theirs_at, mine_at)
        };
        if props[hitter].shoved_by != -1
            && tick - props[hitter].shoved_at < self.credit_window_ticks
        {
            props[struck].shoved_by = props[hitter].shoved_by;
            props[struck].shoved_at = tick;
        }
    }

    /// Held as a body is, unless crossing at railing_break_speed breaks it. True when it moved it.
    fn railings(
        &mut self,
        state: &mut MatchState,
        index: i32,
        pose: &Arc<ShipPose>,
        tick: i32,
        events: &mut Vec<SimEvent>,
    ) -> bool {
        let at = index as usize;
        let contacts = {
            let crate_ = &state.props[at];
            let prop = &self.props[crate_.prop as usize];
            let surfaces = self.surfaces.borrow();
            if crate_.body == PropBody::Airborne {
                surfaces.airborne_box_rail_contacts(
                    crate_.pos,
                    self.came_from[crate_.prop as usize],
                    prop.radius,
                    prop.half,
                    (prop.height, self.rules.railing_height),
                )
            } else {
                surfaces.box_rail_contacts(
                    &RailBody {
                        ship_point: crate_.pos,
                        radius: prop.radius,
                        surface: crate_.surface,
                        step: self.rules.step_height,
                        railing_height: self.rules.railing_height,
                        near: false,
                        bevel: 0.0,
                    },
                    prop.half,
                )
            }
        };

        let mut held = false;
        for contact in &contacts {
            let prop = state.props[at].prop;
            let vel = state.props[at].vel;
            let into = -Vec2::new(vel.x, vel.z).dot(contact.normal);
            if into >= self.rules.railing_break_speed
                && self.solid[prop as usize] == 1
                && !self.kinds[prop as usize].harmless
            {
                let span = self.rail(contact.railing);
                let damage = self.rules.crate_damage;
                let blow = Blow {
                    railing: span,
                    amount: damage,
                    by: -1,
                    by_crate: prop,
                };
                if self.damage(state, blow, pose, tick, events) {
                    continue;
                }
            }

            Self::hold(&mut state.props[at], contact);
            held = true;
        }

        held
    }

    fn hold(crate_: &mut PropState, contact: &surfaces::Contact) {
        // Held as Godot's Vector3: in a corner, the last digit says which wall the next pass finds.
        crate_.pos = (crate_.pos
            + (Vec3::new(contact.normal.x, 0.0, contact.normal.y) * contact.depth))
            .held();
        let mut planar = Vec2::new(crate_.vel.x, crate_.vel.z);
        let into = -planar.dot(contact.normal);
        if into > 0.0 {
            planar = planar + (contact.normal * into);
            crate_.vel = Vec3::new(planar.x, crate_.vel.y, planar.y);
        }
    }

    /// A body on a crate's lid is not in its way, and a crate never comes down on a swimmer.
    fn run_into_bodies(
        &mut self,
        state: &mut MatchState,
        crates: &mut Vec<i32>,
        pose: &Arc<ShipPose>,
        tick: i32,
        events: &mut Vec<SimEvent>,
    ) {
        let mut bodies: Vec<usize> = Vec::new();
        for (seat, player) in state.seats.iter().enumerate() {
            if player.piece != self.piece {
                continue;
            }

            if player.is_out() || player.is_climbing() || player.body == PlayerBody::Swimming {
                continue;
            }

            bodies.push(seat);
        }

        if bodies.is_empty() {
            return;
        }

        let mut visit: Vec<i32> = Vec::new();
        // In pieces, a crate over one may stand in another's Surfaces: ask this piece's at_rest.
        let broken = self.is_broken();
        for &index in crates.iter() {
            visit.push(state.props[index as usize].prop);
        }

        for &seat in &bodies {
            self.within_reach(&mut visit, broken, state.seats[seat].pos, -1);
        }

        visit.sort_unstable();
        let mut box_ = Self::box_of(&state.seats, &bodies);
        let mut at = 0;
        while at < visit.len() {
            let index = visit[at];
            let prop = state.props[index as usize].prop;
            at += 1;
            if prop == (if at > 1 { visit[at - 2] } else { -1 }) {
                continue;
            }

            let crate_at = index as usize;
            let prop_at = prop as usize;
            if self.solid[prop_at] == 0
                || !state.props[crate_at].is_loose()
                || self.aboard[prop_at] == 0
            {
                continue;
            }

            let radius = self.props[prop_at].radius;
            let half = self.props[prop_at].half;
            let height = self.props[prop_at].height;
            let reach = radius + self.rules.body_radius;
            // Clear of the box round every body, as most crates are.
            let clear = reach + Self::REACH_SLACK;
            let pos = state.props[crate_at].pos;
            if pos.x <= box_[0] - (half.x + clear)
                || pos.x >= box_[1] + (half.x + clear)
                || pos.z <= box_[2] - (half.y + clear)
                || pos.z >= box_[3] + (half.y + clear)
            {
                continue;
            }

            for &seat in &bodies {
                // Reach first: the cheapest test, and most pairs fail it.
                let player_pos = state.seats[seat].pos;
                let crate_pos = state.props[crate_at].pos;
                let offset = Vec2::new(player_pos.x - crate_pos.x, player_pos.z - crate_pos.z);
                let Some((normal, overlap)) = PlaneShapes::prop_meets(offset, half, reach) else {
                    continue;
                };

                if player_pos.y + self.rules.step_height >= crate_pos.y + height
                    || player_pos.y + self.rules.body_height <= crate_pos.y
                    // A crawler's head is lower: asked last, it is the dearest test.
                    || player_pos.y
                        + self
                            .rules
                            .height_at(&self.surfaces.borrow(), player_pos)
                        <= crate_pos.y
                {
                    continue;
                }

                self.wake(state, crates, index);
                self.collide(
                    &mut state.props[crate_at],
                    &mut state.seats[seat],
                    normal,
                    overlap,
                    tick,
                    events,
                );
                // Ours: a wall gives back the crate's push, and what is left of the body's step.
                let mut most = f64::INFINITY;
                if self.rules.foot_round > 0.0 {
                    let left = SimMath::max(Movement::PART_STEP - self.eased[seat], 0.0);
                    most = (state.seats[seat].pos - player_pos).length() + left;
                }
                BodyHold::walled(
                    &self.surfaces.borrow(),
                    &self.rules,
                    &mut state.seats[seat],
                    &mut state.props[crate_at],
                    (half, reach),
                    most,
                );
                box_ = Self::box_of(&state.seats, &bodies);
                // The body moved: a later crate it now reaches is asked in its turn.
                self.within_reach(&mut visit, broken, state.seats[seat].pos, prop);
            }
        }

        for &index in crates.iter() {
            self.stand_one(state, index, pose);
        }
    }

    /// Min x, max x, min z, max z.
    fn box_of(seats: &[PlayerState], bodies: &[usize]) -> [f64; 4] {
        let mut box_ = [
            f64::INFINITY,
            f64::NEG_INFINITY,
            f64::INFINITY,
            f64::NEG_INFINITY,
        ];
        for &seat in bodies {
            let player = &seats[seat];
            box_[0] = SimMath::min(box_[0], player.pos.x);
            box_[1] = SimMath::max(box_[1], player.pos.x);
            box_[2] = SimMath::min(box_[2], player.pos.z);
            box_[3] = SimMath::max(box_[3], player.pos.z);
        }

        box_
    }

    /// Crates above `after` within a body's reach, kept sorted; broken, only those at rest.
    fn within_reach(&self, visit: &mut Vec<i32>, broken: bool, feet: Vec3, after: i32) {
        let near = if broken {
            self.at_rest
                .near(feet.x, feet.z, self.rules.body_radius, -1)
        } else {
            self.surfaces
                .borrow()
                .stands
                .near(feet.x, feet.z, self.rules.body_radius, -1)
        };
        for index in near {
            if index <= after {
                continue;
            }

            let at = Self::lower_bound(visit, index);
            if at < visit.len() && visit[at] == index {
                continue;
            }

            visit.insert(at, index);
        }
    }

    /// Godot's bsearch, step for step, whatever order the list is in.
    fn lower_bound(values: &[i32], value: i32) -> usize {
        let mut low = 0;
        let mut high = values.len();
        while low < high {
            let middle = (low + high) / 2;
            if values[middle] < value {
                low = middle + 1;
            } else {
                high = middle;
            }
        }

        low
    }

    /// `normal` from crate to body; a hit credits whoever shoved the crate within credit_window.
    fn collide(
        &mut self,
        crate_: &mut PropState,
        player: &mut PlayerState,
        normal: Vec2,
        overlap: f64,
        tick: i32,
        events: &mut Vec<SimEvent>,
    ) {
        let mass = self.props[crate_.prop as usize].mass;
        let total = mass + self.rules.body_mass;
        let moving = if player.is_frozen() {
            player.held_vel
        } else {
            player.vel
        };
        let mut body_planar = Vec2::new(moving.x, moving.z);
        let mut crate_planar = Vec2::new(crate_.vel.x, crate_.vel.z);
        let closing = (crate_planar - body_planar).dot(normal);
        let share = mass / total;
        let (mut body_out, mut crate_out) = (overlap, overlap);
        if self.rules.foot_round > 0.0 {
            // Ours: what their speeds closed parts at once, the rest of an overlap a step a tick.
            let closed = SimMath::max(closing, 0.0) * Ticks::SECONDS_PER_TICK;
            let eased = &mut self.eased[player.seat as usize];
            let left = SimMath::max(Movement::PART_STEP - *eased, 0.0);
            body_out = SimMath::min(overlap, closed + (left / share));
            crate_out = SimMath::min(overlap, closed + Movement::PART_STEP);
            *eased += SimMath::max(body_out - closed, 0.0) * share;
        }

        let apart = Vec3::new(normal.x, 0.0, normal.y);
        player.pos = player.pos + (apart * body_out * share);

        // Held as Godot's Vector3, or a body leaning on it makes doubles creep (test_cargo_momentum).
        crate_.pos = (crate_.pos - (apart * crate_out * (self.rules.body_mass / total))).held();
        if closing <= 0.0 {
            return;
        }

        let kind = &self.kinds[crate_.prop as usize];
        // What gives way strikes by its own speed: a body walking into it is not struck by it.
        let striking = if kind.gives_way {
            crate_planar.dot(normal)
        } else {
            closing
        };
        let impact = striking >= self.rules.crate_impact_speed && !kind.harmless;
        let parting = 1.0
            + (if impact {
                self.rules.crate_restitution
            } else {
                0.0
            });
        crate_planar = crate_planar - (normal * (parting * self.rules.body_mass / total * closing));
        crate_.vel = Vec3::new(crate_planar.x, crate_.vel.y, crate_planar.y);
        let along = body_planar.dot(normal);
        let mut away = along + (parting * mass / total * closing);
        let mut stop = 0;
        if impact {
            away = SimMath::max(away, self.rules.crate_knockback);
            stop = self.hitstop_ticks;
            if player.braced_against(normal, self.rules.brace_arc_deg) {
                away *= 1.0 - self.rules.crate_brace_reduction;
                stop = self.hitstop_braced_ticks;
            }

            player.stagger_ticks = SimMath::max_i32(player.stagger_ticks, self.stagger_ticks);
            player.bracing = false;
            events.push(SimEvent::prop_hit(tick, player.seat, crate_.prop));
        }

        body_planar = body_planar + (normal * (away - along));
        player.freeze(Vec3::new(body_planar.x, moving.y, body_planar.y), stop);
        if !impact && self.credited_elsewhere(player, crate_.prop, tick) {
            return;
        }

        if crate_.shoved_by != -1 && tick - crate_.shoved_at < self.credit_window_ticks {
            player.last_hit_by = crate_.shoved_by;
        } else if !self.credited_to(player, crate_.prop, tick) {
            player.last_hit_by = -1;
        }

        player.last_hit_crate = crate_.prop;
        player.last_hit_at = tick;
    }

    fn credited_elsewhere(&self, player: &PlayerState, prop: i32, tick: i32) -> bool {
        if tick - player.last_hit_at >= self.credit_window_ticks || player.last_hit_crate == prop {
            return false;
        }

        player.last_hit_by != -1 || player.last_hit_crate != -1
    }

    fn credited_to(&self, player: &PlayerState, prop: i32, tick: i32) -> bool {
        tick - player.last_hit_at < self.credit_window_ticks && player.last_hit_crate == prop
    }

    /// Never on its own lid; a floating one is the water's (Float).
    fn ground(&self, state: &mut MatchState, crates: &[i32]) {
        let surfaces = self.surfaces.borrow();
        for &index in crates {
            let crate_ = &mut state.props[index as usize];
            if crate_.body == PropBody::Floating {
                continue;
            }

            if crate_.body == PropBody::Grounded {
                let surface = surfaces.under(crate_.pos, self.rules.step_height, crate_.prop);
                crate_.surface = surface;
                if surface == Surfaces::NONE {
                    crate_.body = PropBody::Airborne;
                    continue;
                }

                crate_.pos = crate_.pos.with_y(surfaces.height_at(surface, crate_.pos));
                continue;
            }

            if crate_.vel.y > 0.0 {
                continue;
            }

            let from = Vec3::new(
                crate_.pos.x,
                self.feet_before[crate_.prop as usize],
                crate_.pos.z,
            );
            let below = surfaces.landing(from, crate_.prop);
            if below == Surfaces::NONE || crate_.pos.y > surfaces.height_at(below, crate_.pos) {
                continue;
            }

            crate_.body = PropBody::Grounded;
            crate_.surface = below;
            crate_.pos = crate_.pos.with_y(surfaces.height_at(below, crate_.pos));
            crate_.vel = crate_.vel.with_y(0.0);
        }
    }

    /// Lifted (PropKind.Lift), a falling crate is lost unless it floats aboard.
    fn sea(
        &mut self,
        state: &mut MatchState,
        crates: &[i32],
        pose: &Arc<ShipPose>,
        tick: i32,
        events: &mut Vec<SimEvent>,
    ) {
        let mut lost = Vec::new();
        let pull = pose.ship_gravity(self.rules.gravity);
        let MatchState { seats, props, .. } = &mut *state;
        for &index in crates {
            let crate_ = &mut props[index as usize];
            if crate_.body != PropBody::Floating {
                let kind = &self.kinds[crate_.prop as usize];
                if pose.water_height(crate_.pos) - crate_.pos.y < self.lifts[crate_.prop as usize] {
                    continue;
                }

                if crate_.body == PropBody::Airborne && !kind.floats_aboard {
                    lost.push(index);
                    continue;
                }

                crate_.body = PropBody::Floating;
                events.push(SimEvent::prop_afloat(tick, crate_.prop));
                self.lies_afloat(crate_, seats, pull, tick);
            } else if (tick + crate_.prop) % 8 == 0 {
                self.lies_afloat(crate_, seats, pull, tick);
            }

            if self.float(crate_, pose) {
                lost.push(index);
            }
        }

        self.lose(state, &lost, tick, events);
    }

    /// Afloat nothing slender stands: it lies the way her slope pulls it most (ADR 0307).
    fn lies_afloat(&self, crate_: &mut PropState, seats: &[PlayerState], pull: Vec3, tick: i32) {
        let index = crate_.prop as usize;
        if self.rules.fall_over_speed <= 0.0
            || crate_.fell != 0
            || self.solid[index] == 0
            || !self.kinds[index].harmless
        {
            return;
        }

        let prop = &self.layout.props[index];
        let ways = [(0, pull.x), (1, pull.z)]
            .into_iter()
            .filter(|&(axis, _)| prop.lying(axis as usize) > 0.0);
        let Some((axis, along)) =
            ways.max_by(|a, b| SimMath::abs(a.1).total_cmp(&SimMath::abs(b.1)))
        else {
            return;
        };
        // On an even keel nothing pulls it: one lies one way and the next the other.
        let back = if along == 0.0 {
            crate_.prop % 2 == 1
        } else {
            along < 0.0
        };
        let way = 1 + (2 * axis) + i32::from(back);
        if let Some(at) = self.lies_at(crate_, way, seats) {
            (crate_.pos, crate_.fell, crate_.fell_at) = (at, way, tick);
        }
    }

    /// True when it is lost: at the ceiling, adrift, or with nothing under it.
    fn float(&self, crate_: &mut PropState, pose: &ShipPose) -> bool {
        let prop = &self.props[crate_.prop as usize];
        let kind = &self.kinds[crate_.prop as usize];
        let surfaces = self.surfaces.borrow();
        let floor_surface = surfaces.landing(crate_.pos, crate_.prop);
        if floor_surface == Surfaces::NONE {
            return true;
        }

        let floor_height = surfaces.height_at(floor_surface, crate_.pos);
        let water = pose.water_height(crate_.pos);
        crate_.surface = floor_surface;
        crate_.vel = crate_.vel.with_y(0.0);
        let lift = self.lifts[crate_.prop as usize];
        if water - floor_height < lift - self.rules.crate_aground_slack {
            crate_.body = PropBody::Grounded;
            crate_.pos = crate_.pos.with_y(floor_height);
            return false;
        }

        let tall = self.layout.props[crate_.prop as usize].laid(crate_.fell).1;
        crate_.pos = crate_.pos.with_y(SimMath::max(
            water - kind.ride(&self.rules, tall),
            floor_height,
        ));
        let floor_point = Vec3::new(crate_.pos.x, floor_height, crate_.pos.z);
        let roof = surfaces.ceiling(floor_point, self.rules.step_height);
        if roof == f64::INFINITY {
            return water - floor_height >= self.rules.crate_adrift_depth;
        }

        if kind.floats_aboard {
            crate_.pos = crate_.pos.with_y(SimMath::max(
                SimMath::min(crate_.pos.y, roof - tall),
                floor_height,
            ));
            return false;
        }

        crate_.pos.y + prop.height >= roof
    }

    fn lose(
        &mut self,
        state: &mut MatchState,
        crates: &[i32],
        tick: i32,
        events: &mut Vec<SimEvent>,
    ) {
        for &index in crates {
            let crate_ = &mut state.props[index as usize];
            crate_.body = PropBody::Lost;
            crate_.surface = Surfaces::NONE;
            crate_.vel = Vec3::ZERO;
            self.at_rest.take(crate_.prop);
            events.push(SimEvent::prop_lost(tick, crate_.prop));
        }
    }

    fn stand(&self, state: &MatchState, pose: &Arc<ShipPose>) {
        match &self.pieces {
            None => self.surfaces.borrow_mut().honour(
                pose,
                Some(&self.broken),
                Some(&state.props),
                false,
            ),
            Some(pieces) => {
                pieces
                    .borrow_mut()
                    .honour(self.piece, pose, &self.broken, &state.props, false);
            }
        }
    }

    fn stand_one(&self, state: &MatchState, index: i32, pose: &Arc<ShipPose>) {
        let crate_ = &state.props[index as usize];
        match &self.pieces {
            None => self.surfaces.borrow_mut().stands.stand(crate_),
            Some(pieces) => pieces.borrow_mut().stand(self.piece, pose, crate_),
        }
    }
}
