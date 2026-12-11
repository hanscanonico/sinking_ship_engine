//! The hazards with state: the ship's loose cargo and furniture, and the damage her railings take.
//! Rules, never physics bodies; their state is MatchState's and in the snapshot. A crate at rest
//! is passed over until something reaches it: stepped, it would come out the same.

use crate::body_hold::BodyHold;
use crate::brawl_rules::BrawlRules;
use crate::currents::Currents;
use crate::faces::Up;
use crate::match_config::MatchConfig;
use crate::match_state::MatchState;
use crate::movement::Movement;
use crate::pieces::Pieces;
use crate::player_state::PlayerBody;
use crate::player_state::PlayerState;
use crate::prop_kind::PropKind;
use crate::prop_stands::PropStands;
use crate::prop_state::PropBody;
use crate::prop_state::PropState;
use crate::shared::Shared;
use crate::ship_layout::ShipLayout;
use crate::ship_pose::ShipPose;
use crate::ship_prop::ShipProp;
use crate::shove_resolver;
use crate::sim_event::SimEvent;
use crate::sim_math::SimMath;
use crate::sinking::cell_map::CellMap;
use crate::spatial_index::SpatialIndex;
use crate::surfaces;
use crate::surfaces::ObstacleBody;
use crate::surfaces::RailBody;
use crate::surfaces::Surfaces;
use crate::ticks::Ticks;
use crate::vec2::Vec2;
use crate::vec3::Vec3;
use std::sync::Arc;

/// What Step's stirring left for StepCrates: whether she rolled off her decks, the crates come
/// loose and unhung, and those that step (filled in place).
struct Stirred<'a> {
    rolled: bool,
    loose: &'a [i32],
    unhung: &'a [i32],
    crates: &'a mut Vec<i32>,
}

/// A blow to a railing's span (Damage): so much off it, by a seat's vault or a crate (C#'s
/// defaults: -1 for neither).
#[derive(Clone, Copy, Debug)]
pub struct Blow {
    pub railing: i32,
    pub amount: f64,
    pub by: i32,
    pub by_crate: i32,
}

/// How a tick takes a crate: none of its loose ones aboard, or at rest, or stepped.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Default)]
pub enum Turn {
    #[default]
    None = 0,
    Rests = 1,
    Steps = 2,
}

impl Turn {
    /// How many values it has (C#'s `...Count` beside an enum).
    pub const COUNT: i32 = 3;

    /// The value of a number, as C#'s cast from `int` (a loader's `ReadEnum`, a snapshot's field).
    pub fn from_i32(value: i32) -> Option<Turn> {
        match value {
            0 => Some(Turn::None),
            1 => Some(Turn::Rests),
            2 => Some(Turn::Steps),
            _ => None,
        }
    }
}

/// The loose cargo of one piece of her, and the damage its railings take.
pub struct Hazards {
    /// For tests: every crate stepped every tick, none passed over at rest — what proves that passing over changes nothing. One hazards' own here, where the Godot game keeps one switch for all of them: the sim has no static state, and a match hands its own to each piece's hazards (MatchSim.NeverRest).
    pub never_rest: bool,
    rules: Arc<BrawlRules>,
    layout: Arc<ShipLayout>,
    props: Vec<ShipProp>,
    /// Per prop, its kind; 1 for a solid one; its grip angle; and how deep the water lifts it (PropKind.Lift).
    kinds: Vec<Arc<PropKind>>,
    solid: Vec<u8>,
    grips: Vec<f64>,
    lifts: Vec<f64>,
    surfaces: Shared<Surfaces>,
    /// The piece of her these are, and her pieces; null for a ship that never breaks.
    piece: i32,
    pieces: Option<Shared<Pieces>>,
    /// The currents of the piece that drift its props afloat (Currents), or null for none.
    currents: Option<Shared<Currents>>,
    /// Per crate, 1 while it is over this piece's stretch, as of this tick's step.
    aboard: Vec<u8>,
    stagger_ticks: i32,
    hitstop_ticks: i32,
    hitstop_braced_ticks: i32,
    credit_window_ticks: i32,
    struck_ticks: i32,
    /// The railings the match has broken, as of this tick's step or the last break since: the crates honour them many times a tick, and only a break changes them.
    broken: Vec<i32>,
    /// The crates at rest, where they came to rest, on a grid of their own (Settle): what a crate moving among them may wake. Per crate, the floor it rests on; and her shape changes as of the last step (Surfaces.Shapes), -1 before the first.
    at_rest: PropStands,
    rested_on: Vec<i32>,
    shapes: i32,
    /// Per door of her, how far shut it stood when last asked (ByMovedDoors).
    doors_shut: Vec<f64>,
    /// The lists a step fills at every tick, kept from tick to tick to spare allocations: nothing
    /// keeps one past the step, and none is filled again while it is read.
    loose: Vec<i32>,
    unhung: Vec<i32>,
    stepped: Vec<i32>,
    stirring: Vec<i32>,
    reached: Vec<i32>,
    blocking: Vec<surfaces::Contact>,
    railing: Vec<surfaces::Contact>,
    /// Per crate at rest, the cell of her it rests in (CellMap, CellMap.None outside them, UnknownCell not yet looked for) and that cell's ceiling, in the cells they were looked for in; and the least grip of any crate: while the deck is no steeper, every crate at rest holds, unasked.
    rest_cells: Vec<i32>,
    rest_roofs: Vec<f64>,
    looked_in: Option<Arc<CellMap>>,
    least_grip: f64,
    /// Per crate, how this tick takes it (Turn); where its underside stood and its middle in the deck plane as the tick's move began.
    turn: Vec<u8>,
    feet_before: Vec<f64>,
    came_from: Vec<Vec2>,
}

impl Hazards {
    /// How far, in world metres, a crate at rest stands clear of the water of its cell, and the water of its ceiling, before its own water is looked for as a crate stepped looks (ShipPose.WaterHeight): what no rounding of the two reaches across.
    pub const DRY_MARGIN: f64 = 0.01;

    /// A crate at rest's cell not yet looked for.
    pub const UNKNOWN_CELL: i32 = -2;

    /// How far past a crate's reach, in metres, every body stands before it is not asked whether one is within it (RunIntoBodies): what no float32 rounding of the offset between the two reaches across.
    pub const REACH_SLACK: f64 = 0.001;

    /// The hazards of a config's ship asked of the surfaces — or of a piece of her pieces, its decks' own — its props afloat drifting with the currents, the piece's (none without).
    /// C# defaults: piece = 0, pieces = null, currents = null.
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
            lifts.push(kind.lift(&rules));
            kinds.push(kind);
            least_grip = SimMath::min(least_grip, prop.grip_angle_deg);
        }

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
            blocking: Vec::new(),
            railing: Vec::new(),
            rest_cells: vec![Self::UNKNOWN_CELL; count],
            rest_roofs: vec![0.0; count],
            looked_in: None,
            least_grip,
            turn: vec![0; count],
            feet_before: vec![0.0; count],
            came_from: vec![Vec2::ZERO; count],
        }
    }

    /// The currents of the piece that drift what floats on it (Currents), or none.
    pub fn currents(&self) -> Option<Shared<Currents>> {
        self.currents.clone()
    }

    /// One tick of the cargo under a pose, every funnel landing first. Once the match stands on
    /// any face but her decks, what is still aboard and not held breaks loose into the sea.
    pub fn step(
        &mut self,
        state: &mut MatchState,
        pose: &Arc<ShipPose>,
        tick: i32,
        events: &mut Vec<SimEvent>,
    ) {
        let here = pose.of_piece(self.piece);
        // A funnel's strip lies on her decks: off them its landing strikes nobody, and
        // the bodies' points are in another frame's.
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

        // The kept lists, taken out for the step and handed back after it.
        let mut loose = std::mem::take(&mut self.loose);
        let mut unhung = std::mem::take(&mut self.unhung);
        let mut crates = std::mem::take(&mut self.stepped);
        loose.clear();
        unhung.clear();
        self.stirring_into(state, pose, rolled, &mut loose, &mut unhung, &mut crates);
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

    /// Step's work past Stirring, on the lists it filled: what C# does after it, returning where it returns.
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

        self.forces(state, crates, here);
        self.move_crates(state, crates, pose, tick, events);
        self.run_into_bodies(state, crates, pose, tick, events);
        self.ground(state, crates);
        self.sea(state, crates, here, tick, events);
        for &crate_ in crates.iter() {
            self.stand_one(state, crate_, pose);
        }

        self.settle(state, crates);
    }

    /// The crates this tick steps, in order: those loose over this piece, not at rest, into `loose`;
    /// those hung on a span gone (all, rolled) into `unhung`. A crate rests while it stands still
    /// on the same floor, the deck within its grip and the water short of lifting it.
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
        // Read of the at-rest grid per crate where C# reads its arrays once: a crate's own Take()
        // changes only its own; and the pose's numbers every crate at rest asks of.
        let passing = !self.never_rest;
        let basis = here.transform.basis;
        let up = basis.y().y;
        let upright = up > Self::DRY_MARGIN;
        let along_x = basis.x().y;
        let along_z = basis.z().y;
        let origin = here.transform.origin.y;
        let levels = &here.levels;
        let celled = !levels.is_empty();
        crates.clear();
        for crate_ in &state.props {
            let prop = crate_.prop as usize;
            if broken {
                self.aboard[prop] =
                    if Pieces::piece_in(standing, &spans, crate_.pos.x) == self.piece {
                        1
                    } else {
                        0
                    };
            }

            let body = crate_.body;
            let loose_here = body != PropBody::Lost && body < PropBody::Hung;
            if self.aboard[prop] == 0 || !loose_here {
                // Held, hung or over another piece, it is not at rest here, wherever it comes back.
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
            if passing && self.at_rest.gone[prop] == 0 {
                let pos = crate_.pos;
                if body == PropBody::Grounded
                    && crate_.vel == Vec3::ZERO
                    && pos == self.at_rest.feet[prop]
                    && crate_.surface == self.rested_on[prop]
                    && (all_hold || slope <= self.grips[prop])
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

    /// Whether she is in pieces: her pieces more than one.
    fn is_broken(&self) -> bool {
        match &self.pieces {
            Some(pieces) => pieces.borrow().count() > 1,
            None => false,
        }
    }

    /// The cell of her a crate rests in at a point under a pose (CellMap, CellMap.None outside them), looked for once while it rests there, its ceiling kept.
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

    /// Every crate of crates that came to rest this tick rests from the next: standing still on her own floor — not another crate's lid, which may move under it — touching nothing that would move it, so that stepping it would leave it as it is.
    fn settle(&mut self, state: &MatchState, crates: &[i32]) {
        for &index in crates {
            let crate_ = &state.props[index as usize];
            self.at_rest.take(crate_.prop);
            if crate_.body != PropBody::Grounded
                || crate_.vel != Vec3::ZERO
                || crate_.surface < 0
                || crate_.surface >= self.surfaces.borrow().count()
                || self.touches(crate_)
            {
                continue;
            }

            self.at_rest.put(crate_.prop, crate_.pos);
            self.rested_on[crate_.prop as usize] = crate_.surface;
            self.rest_cells[crate_.prop as usize] = Self::UNKNOWN_CELL;
        }
    }

    /// Every crate at rest stepped from the next tick on.
    fn unrest(&mut self) {
        self.at_rest.clear();
    }

    /// The crates at rest by the doorway of every door whose leaf has slid since this was last asked — all a leaf of it reaches (DoorLeaves.Doorway) — maybe one twice.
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

    /// Whether a crate, grounded, touches anything that would move it were it stepped: a railing, or anything holding it back in the deck plane.
    fn touches(&self, crate_: &PropState) -> bool {
        let prop = &self.props[crate_.prop as usize];
        let surfaces = self.surfaces.borrow();
        let railed = surfaces.rail_contacts(
            &RailBody {
                ship_point: crate_.pos,
                radius: prop.radius,
                surface: crate_.surface,
                step: self.rules.step_height,
                railing_height: self.rules.railing_height,
            },
            None,
            Some(&self.railing),
        );
        if !railed.is_empty() {
            return true;
        }

        let held = surfaces.obstacle_contacts(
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
            Some(&self.blocking),
        );
        !held.is_empty()
    }

    /// Another crate, met this tick by a crate of crates while at rest: stepped from here on with them, in their order, as if it had been all along — it has not moved.
    fn wake(&mut self, state: &MatchState, crates: &mut Vec<i32>, other: i32) {
        let prop = other as usize;
        if self.turn[prop] != Turn::Rests as u8 {
            return;
        }

        let pos = state.props[prop].pos;
        self.turn[prop] = Turn::Steps as u8;
        self.at_rest.take(other);
        self.feet_before[prop] = pos.y;
        self.came_from[prop] = Vec2::new(pos.x, pos.z);
        let mut at = crates.len();
        while at > 0 && crates[at - 1] > other {
            at -= 1;
        }

        crates.insert(at, other);
    }

    /// Wakes every crate at rest a solid crate's circle may reach where it stands now; one it has
    /// moved into is stepped in its turn, in index order.
    fn stir_near(&mut self, state: &MatchState, crates: &mut Vec<i32>, crate_: i32) {
        let prop = crate_ as usize;
        if self.solid[prop] == 0 {
            return;
        }

        let radius = self.props[prop].radius;
        let pos = state.props[prop].pos;
        let mut reached = std::mem::take(&mut self.reached);
        self.at_rest
            .near_into(&mut reached, pos.x, pos.z, radius, crate_);
        for &index in &reached {
            if self.turn[index as usize] == Turn::Rests as u8 {
                self.wake(state, crates, index);
            }
        }

        self.reached = reached;
    }

    /// Whether the span a crate hangs on is gone under a pose: failed by the sinking, broken by the match, or gone with its deck.
    fn span_gone(&self, crate_: &PropState, pose: &ShipPose) -> bool {
        let span = self.props[crate_.prop as usize].railing;

        // A prop hung on no span (-1: only a test hangs one so, test_grab) reads her last
        // railing's deck, as GDScript's railings[-1] does: ported as it is.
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

    /// Every body on board — not out, climbing or swimming — in the strip of a funnel landing on a tick knocked down, seat by seat in ascending order.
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

    /// The railing of hers that a railing of the Surfaces these are asked of is (Pieces.Rail).
    pub fn rail(&self, railing: i32) -> i32 {
        match &self.pieces {
            None => railing,
            Some(pieces) => pieces.borrow_mut().rail(self.piece, railing),
        }
    }

    /// The solid props on board over this piece as a shove may land on them, crate n being
    /// candidate first + n: only those within reach of a body's circle about one of the origins.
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
            found.push(shove_resolver::Candidate::new(
                first + index,
                crate_.pos,
                prop.radius,
                prop.height,
            ));
        }

        found
    }

    /// A shove of a speed landing on the crate a hit names, numbered from first as Candidates() numbered it: sent at that speed weighed by the two masses — never faster than the shove: a light one goes at its speed — and the shover's, for its credit.
    pub fn shove(
        &self,
        state: &mut MatchState,
        hit: &shove_resolver::Hit,
        first: i32,
        speed: f64,
        tick: i32,
    ) {
        let crate_ = &mut state.props[(hit.target - first) as usize];
        let mass = self.props[crate_.prop as usize].mass;

        // Worked in Godot's 32-bit floats: the doubles' product rounds a bit apart for some
        // shoves, and a crate's speed is held to the bit (test_furniture).
        let mut sent = (hit.direction * SimMath::round_to_single(speed)).held();
        if mass > self.rules.body_mass {
            sent = (sent * SimMath::round_to_single(self.rules.body_mass)).held();
            sent = (sent / SimMath::round_to_single(mass)).held();
        }

        crate_.vel = Vec3::new(sent.x, crate_.vel.y, sent.y);
        crate_.shoved_by = hit.shover;
        crate_.shoved_at = tick;
    }

    /// Takes a blow's amount off its span and breaks it when nothing is left: it is gone from Surfaces at once, under a pose. True when the span is broken.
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

    /// Whether a staggered player slams into the crate a contact is with at crate_impact_speed or
    /// more: the two then part by their masses, and the crate is credited to the shove that sent
    /// the body. A body frozen in a hit-stop never does.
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
        crate_.vel = Vec3::new(cargo.x, crate_.vel.y, cargo.y);
        if player.last_hit_by != -1 && tick - player.last_hit_at < self.credit_window_ticks {
            crate_.shoved_by = player.last_hit_by;
            crate_.shoved_at = tick;
        }

        true
    }

    /// Whether a player pushes the crate a contact is with before it: a piece of furniture that
    /// gives way, the body not in a hit-stop. The two share the speed into it by their masses.
    pub fn gives(&self, state: &mut MatchState, seat: i32, contact: &surfaces::Contact) -> bool {
        let MatchState { seats, props, .. } = state;
        let player = &mut seats[seat as usize];
        let crate_ = &mut props[contact.prop as usize];
        if !self.kinds[crate_.prop as usize].gives_way || player.is_frozen() {
            return false;
        }

        let normal = contact.normal;
        player.pos = player.pos + (Vec3::new(normal.x, 0.0, normal.y) * contact.depth);
        let mut body = Vec2::new(player.vel.x, player.vel.z);
        let mut cargo = Vec2::new(crate_.vel.x, crate_.vel.z);
        let into = -body.dot(normal);
        let ahead = -cargo.dot(normal);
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

    /// Gravity in the air; afloat, crate_float_pull of the downhill pull at any slope, and the water's drag toward the current there (Currents); on the deck, the downhill pull past its grip angle, and its friction.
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

    /// Integration, then contacts, crate by crate, pass after pass until nothing moves, the tick
    /// cut so no crate crosses more than its radius in a step. A crate at rest run into joins them.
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
            let reach = Vec2::new(crate_.vel.x, crate_.vel.z).length() * Ticks::SECONDS_PER_TICK;
            steps = SimMath::max_i32(steps, SimMath::ceil_to_int(reach / self.props[prop].radius));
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

            // Each crate meets the others where they stand now, the earlier ones moved:
            // Surfaces is told of each as it moves.
            for _contact_pass in 0..Movement::CONTACT_PASSES {
                let mut held = false;
                at = 0;
                while at < crates.len() {
                    let index = crates[at];
                    let blocked = self.blockers(state, crates, index, tick);
                    let railed = self.railings(state, index, pose, tick, events);
                    if blocked || railed {
                        self.stand_one(state, index, pose);
                        self.stir_near(state, crates, index);
                        held = true;
                    }

                    at = Self::after(crates, at, index);
                }

                if !held {
                    break;
                }
            }
        }
    }

    /// Where in crates the one after a crate is, which stood at a place before a crate woken in its turn may have come before it.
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

    /// Whatever stops a crate in the deck plane, met at the height its underside stood at before this tick's move: another crate takes its share of the speed (Knock) — one at rest joins crates (Wake) — anything else holds it. True when it moved it.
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
        let contacts = self.surfaces.borrow().obstacle_contacts(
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
            Some(&self.blocking),
        );
        for contact in &contacts {
            if contact.prop == -1 {
                Self::hold(&mut state.props[index as usize], contact);
            } else {
                self.wake(state, crates, contact.prop);
                self.knock(state, index, contact.prop, contact, tick);
            }
        }

        !contacts.is_empty()
    }

    /// Moves a crate out of another and parts the two by their masses, with crate_restitution of
    /// their speed from crate_impact_speed; the faster hands on its shover within credit_window.
    fn knock(
        &self,
        state: &mut MatchState,
        index: i32,
        other_index: i32,
        contact: &surfaces::Contact,
        tick: i32,
    ) {
        let props = &mut state.props;
        let (mine_at, theirs_at) = (index as usize, other_index as usize);
        let normal = contact.normal;
        // Held as Godot's Vector3 holds it: moved out, the two crates just touch, and the
        // float's last digit says whether the next pass still finds them meeting.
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
        props[mine_at].vel = Vec3::new(mine.x, props[mine_at].vel.y, mine.y);
        props[theirs_at].vel = Vec3::new(theirs.x, props[theirs_at].vel.y, theirs.y);
        if !impact {
            return;
        }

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

    /// A railing holds a crate as it holds a body — in the air, only from the side it came from — unless the crate crosses it at railing_break_speed or more and breaks it, as a harmless one never does. True when it moved it.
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
                surfaces.airborne_rail_contacts(
                    crate_.pos,
                    self.came_from[crate_.prop as usize],
                    prop.radius,
                    prop.height,
                    self.rules.railing_height,
                    Some(&self.railing),
                )
            } else {
                surfaces.rail_contacts(
                    &RailBody {
                        ship_point: crate_.pos,
                        radius: prop.radius,
                        surface: crate_.surface,
                        step: self.rules.step_height,
                        railing_height: self.rules.railing_height,
                    },
                    None,
                    Some(&self.railing),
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

    /// Moves a crate out of a contact in the deck plane and takes the velocity into it.
    fn hold(crate_: &mut PropState, contact: &surfaces::Contact) {
        // Held as Godot's Vector3 holds it: a crate pinned in a corner just touches both walls,
        // and the float's last digit says which of them the next pass finds it against.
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

    /// Every crate against every body whose circle and height it overlaps. A body on a crate's lid
    /// is not in its way, and a crate never comes down on a swimmer. A crate at rest met joins.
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
        // Once she is in pieces a crate may stand over one piece and be stood on another's
        // Surfaces: the crates at rest are asked of this piece's own, where every loose crate
        // over it not stepped this tick rests (Stirring), as it stood all along.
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
            let height = self.props[prop_at].height;
            let reach = radius + self.rules.body_radius;
            // Clear of the box round every body, as most crates are: no body within reach.
            let clear = reach + Self::REACH_SLACK;
            let pos = state.props[crate_at].pos;
            if pos.x <= box_[0] - clear
                || pos.x >= box_[1] + clear
                || pos.z <= box_[2] - clear
                || pos.z >= box_[3] + clear
            {
                continue;
            }

            for &seat in &bodies {
                // Out of reach first: the cheapest test, and most pairs fail it.
                let player_pos = state.seats[seat].pos;
                let crate_pos = state.props[crate_at].pos;
                let offset = Vec2::new(player_pos.x - crate_pos.x, player_pos.z - crate_pos.z);
                let distance = offset.length();
                if distance >= reach {
                    continue;
                }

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

                let normal = if distance > 0.0 {
                    offset / distance
                } else {
                    Vec2::RIGHT
                };
                self.wake(state, crates, index);
                self.collide(
                    &mut state.props[crate_at],
                    &mut state.seats[seat],
                    normal,
                    reach - distance,
                    tick,
                    events,
                );
                // Her walls hold the body the crate pushed, and the body the crate.
                BodyHold::walled(
                    &self.surfaces.borrow(),
                    &self.rules,
                    &mut state.seats[seat],
                    &mut state.props[crate_at],
                    reach,
                );
                box_ = Self::box_of(&state.seats, &bodies);
                // The body moved: a later crate at rest it now reaches is asked in its turn.
                self.within_reach(&mut visit, broken, state.seats[seat].pos, prop);
            }
        }

        for &index in crates.iter() {
            self.stand_one(state, index, pose);
        }
    }

    /// The least and most x and z of bodies' middles.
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

    /// Adds to visit every crate standing on a grid — the crates at rest once she is broken, else her Surfaces' stands — within reach of a player's circle (its feet at a point) whose index is above after, unless it is there already, keeping its order from after on.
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

    /// Godot's bsearch over a list: the first place a value could go in keeping the order — as Godot's binary search steps, whatever order the list is in.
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

    /// A crate and a player overlapping along a normal (crate to body) part by their masses: at
    /// crate_impact_speed or more a solid crate staggers the body, slower it pushes it. A hit
    /// credits the seat that shoved the crate within credit_window.
    fn collide(
        &self,
        crate_: &mut PropState,
        player: &mut PlayerState,
        normal: Vec2,
        overlap: f64,
        tick: i32,
        events: &mut Vec<SimEvent>,
    ) {
        let mass = self.props[crate_.prop as usize].mass;
        let total = mass + self.rules.body_mass;
        let apart = Vec3::new(normal.x, 0.0, normal.y) * overlap;
        player.pos = player.pos + (apart * (mass / total));

        // Held as a Godot Vector3 holds it: a body leaning on a laden crate presses it back a few
        // billionths of a metre a tick, which doubles add up into a creep (test_cargo_momentum).
        crate_.pos = (crate_.pos - (apart * (self.rules.body_mass / total))).held();
        let moving = if player.is_frozen() {
            player.held_vel
        } else {
            player.vel
        };
        let mut body_planar = Vec2::new(moving.x, moving.z);
        let mut crate_planar = Vec2::new(crate_.vel.x, crate_.vel.z);
        let closing = (crate_planar - body_planar).dot(normal);
        if closing <= 0.0 {
            return;
        }

        let impact =
            closing >= self.rules.crate_impact_speed && !self.kinds[crate_.prop as usize].harmless;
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

    /// Whether a player's last hit, within credit_window of a tick, is credited to anything but a crate.
    fn credited_elsewhere(&self, player: &PlayerState, prop: i32, tick: i32) -> bool {
        if tick - player.last_hit_at >= self.credit_window_ticks || player.last_hit_crate == prop {
            return false;
        }

        player.last_hit_by != -1 || player.last_hit_crate != -1
    }

    /// Whether a player's last hit, within credit_window of a tick, is a crate's.
    fn credited_to(&self, player: &PlayerState, prop: i32, tick: i32) -> bool {
        tick - player.last_hit_at < self.credit_window_ticks && player.last_hit_crate == prop
    }

    /// What each crate stands on: a grounded one follows its surface within step_height and goes over an edge deeper than that; a falling one comes down on the highest surface under it. Never on its own lid. A floating one is the water's (Float).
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

    /// A crate with its cell's water deep enough over its underside to lift it (PropKind.Lift): standing, it floats off its floor; falling, it is lost — or comes down afloat, if it floats aboard. One afloat rides the water (Float).
    fn sea(
        &mut self,
        state: &mut MatchState,
        crates: &[i32],
        pose: &Arc<ShipPose>,
        tick: i32,
        events: &mut Vec<SimEvent>,
    ) {
        let mut lost = Vec::new();
        for &index in crates {
            let crate_ = &mut state.props[index as usize];
            if crate_.body != PropBody::Floating {
                let kind = &self.kinds[crate_.prop as usize];
                if pose.water_height(crate_.pos) - crate_.pos.y < kind.lift(&self.rules) {
                    continue;
                }

                if crate_.body == PropBody::Airborne && !kind.floats_aboard {
                    lost.push(index);
                    continue;
                }

                crate_.body = PropBody::Floating;
                events.push(SimEvent::prop_afloat(tick, crate_.prop));
            }

            if self.float(crate_, pose) {
                lost.push(index);
            }
        }

        self.lose(state, &lost, tick, events);
    }

    /// Floats a crate on its cell's water under a pose, never under its floor, setting it down when
    /// the water falls crate_aground_slack short. True when it is lost: at the ceiling, adrift, or
    /// with nothing under it.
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
        if water - floor_height < kind.lift(&self.rules) - self.rules.crate_aground_slack {
            crate_.body = PropBody::Grounded;
            crate_.pos = crate_.pos.with_y(floor_height);
            return false;
        }

        crate_.pos = crate_.pos.with_y(SimMath::max(
            water - kind.ride(&self.rules, prop.height),
            floor_height,
        ));
        let floor_point = Vec3::new(crate_.pos.x, floor_height, crate_.pos.z);
        let roof = surfaces.ceiling(floor_point, self.rules.step_height);
        if roof == f64::INFINITY {
            return water - floor_height >= self.rules.crate_adrift_depth;
        }

        if kind.floats_aboard {
            crate_.pos = crate_.pos.with_y(SimMath::max(
                SimMath::min(crate_.pos.y, roof - prop.height),
                floor_height,
            ));
            return false;
        }

        crate_.pos.y + prop.height >= roof
    }

    /// Crates gone into the sea.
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

    /// Hands Surfaces the railings the match has broken and where its crates stand.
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

    /// Tells Surfaces where a crate alone stands now, under a pose, as Stand would tell it with the rest.
    fn stand_one(&self, state: &MatchState, index: i32, pose: &Arc<ShipPose>) {
        let crate_ = &state.props[index as usize];
        match &self.pieces {
            None => self.surfaces.borrow_mut().stands.stand(crate_),
            Some(pieces) => pieces.borrow_mut().stand(self.piece, pose, crate_),
        }
    }
}
