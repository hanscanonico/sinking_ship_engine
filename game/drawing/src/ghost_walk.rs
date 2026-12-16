//! The ghost walks her by a Movement of its own: never sent, digested or replayed.

use sim::brawl_rules::BrawlRules;
use sim::faces::{Faces, Up};
use sim::input_frame::InputFrame;
use sim::match_config::MatchConfig;
use sim::match_state::{MatchPhase, MatchState};
use sim::movement::Movement;
use sim::pieces::Pieces;
use sim::player_state::{PlayerBody, PlayerState};
use sim::prop_state::PropState;
use sim::seat_rules::SeatRules;
use sim::shape_stock::ShapeStock;
use sim::shared::Shared;
use sim::ship_pose::ShipPose;
use sim::sim_event::SimEvent;
use sim::sink_schedule::SinkSchedule;
use sim::snapshot_field::{field, Snapshot};
use sim::surfaces::Surfaces;
use sim::ticks::Ticks;
use sim::vec3::Vec3;
use std::collections::BTreeMap;
use std::sync::Arc;

/// A frame's most: a hitch never runs it far on its own.
pub(crate) const MOST_TICKS: i32 = 4;

/// The match going on and only watched, or the local seat out of it.
pub fn may_walk(snapshot: &Snapshot, local_seat: i32) -> bool {
    if snapshot.is_empty()
        || MatchPhase::from_i32(field(snapshot, "phase").as_i32()) == Some(MatchPhase::Ended)
    {
        return false;
    }

    let seats = field(snapshot, "seats").as_records();
    local_seat < 0
        || (local_seat < seats.len() as i32 && field(&seats[local_seat as usize], "out").as_bool())
}

pub struct GhostWalk {
    pub active: bool,

    /// Radians, in the plane of the face it stands on.
    pub start_yaw: f64,

    /// `Faces::Up` from and to, for the client's look to turn by (LocalInputSource.TurnFace).
    pub turned: Option<(i32, i32)>,

    config: Arc<MatchConfig>,
    rules: Arc<BrawlRules>,
    schedule: Arc<SinkSchedule>,
    seat_rules: Vec<Arc<SeatRules>>,
    pieces: Option<Shared<Pieces>>,
    movements: BTreeMap<i32, Shared<Movement>>,
    state: MatchState,
    from: Vec3,
    owed: f64,
    crates: Vec<PropState>,
    honoured: Option<(i32, i32)>,
    events: Vec<SimEvent>,
}

impl GhostWalk {
    pub fn new(config: Arc<MatchConfig>, schedule: Arc<SinkSchedule>) -> GhostWalk {
        let rules = Arc::clone(&config.rules);
        let seat_rules = vec![Arc::new(SeatRules::of(&rules, None, None))];
        GhostWalk {
            active: false,
            start_yaw: 0.0,
            turned: None,
            config,
            rules,
            schedule,
            seat_rules,
            pieces: None,
            movements: BTreeMap::new(),
            state: MatchState::new(),
            from: Vec3::ZERO,
            owed: 0.0,
            crates: Vec::new(),
            honoured: None,
            events: Vec::new(),
        }
    }

    /// In its piece's space, as a snapshot keeps a seat's.
    pub fn body(&self) -> Option<&PlayerState> {
        self.state.seats.first()
    }

    /// `at` in a piece's space; false, the view unchanged, when nothing of her is under it.
    pub fn start(&mut self, snapshot: &Snapshot, at: Vec3, piece: i32, ahead: Vec3) -> bool {
        if snapshot.is_empty() {
            return false;
        }

        let pieces = self.ship();
        let count = pieces.borrow().count();
        let mut placed = PlayerState::new(0);
        placed.pos = at;
        placed.piece = piece;
        placed.body = PlayerBody::Airborne;
        placed.stamina = self.rules.stamina_max;
        let mut state = MatchState::new();
        state.seats.push(placed);
        let ups = field(snapshot, "up").as_ints();
        state.up = (0..count as usize)
            .map(|index| ups.get(index).copied().unwrap_or(-1))
            .collect();
        let tick = field(snapshot, "tick").as_i32();
        let pose = self.schedule.pose_at(tick);
        if piece < 0 || piece >= count || !self.rehome(&mut state, &pose, tick) {
            return false;
        }

        let piece = state.seats[0].piece;
        self.honour(snapshot, &pose, piece);
        let movement = self.movement_of(piece);
        self.events.clear();
        movement
            .borrow_mut()
            .face(&mut state, &pose.of_piece(piece), tick, &mut self.events);
        let floor = {
            let here = movement.borrow().surfaces();
            let here = here.borrow();
            let placed = &mut state.seats[0];
            let floor = here.landing(placed.pos + (Vec3::UP * self.rules.step_height), -1);
            if floor != Surfaces::NONE {
                placed.pos = placed.pos.with_y(here.height_at(floor, placed.pos));
                placed.body = PlayerBody::Grounded;
                placed.surface = floor;
            }

            floor
        };
        movement.borrow().unface(&mut state);
        if floor == Surfaces::NONE {
            return false;
        }

        self.from = state.seats[0].pos;
        self.state = state;
        self.owed = 0.0;
        let level = Faces::to_frame(self.up()) * ahead;
        self.start_yaw = level.z.atan2(level.x);
        self.turned = None;
        self.active = true;
        true
    }

    pub fn keep(&mut self, spectating: bool) {
        self.active = self.active && spectating;
    }

    /// False once it is off her (`walk`).
    pub fn advance(
        &mut self,
        snapshot: &Snapshot,
        delta: f64,
        mut next_frame: impl FnMut(i32) -> InputFrame,
    ) -> bool {
        self.owed += delta;
        let mut ticks = 0;
        while self.owed >= Ticks::SECONDS_PER_TICK {
            self.owed -= Ticks::SECONDS_PER_TICK;
            ticks += 1;
            if ticks > MOST_TICKS {
                self.owed = 0.0;
                break;
            }

            let tick = field(snapshot, "tick").as_i32();
            if !self.walk(snapshot, &next_frame(tick)) {
                return false;
            }
        }

        true
    }

    /// Stepped as MatchSim steps a live seat; false once it falls off her or her piece is gone.
    pub fn walk(&mut self, snapshot: &Snapshot, frame: &InputFrame) -> bool {
        let tick = field(snapshot, "tick").as_i32();
        let pose = self.schedule.pose_at(tick);
        self.from = self.state.seats[0].pos;
        self.turned = None;
        let mut state = std::mem::take(&mut self.state);
        if !self.rehome(&mut state, &pose, tick) {
            self.state = state;
            self.active = false;
            return false;
        }

        let piece = state.seats[0].piece;
        self.honour(snapshot, &pose, piece);
        let movement = self.movement_of(piece);
        self.events.clear();
        let was = state.up[piece as usize];
        let framed =
            movement
                .borrow_mut()
                .face(&mut state, &pose.of_piece(piece), tick, &mut self.events);
        {
            let body = &mut state.seats[0];
            body.last_move = frame.move_;
            body.last_look = frame.look_yaw;
            body.facing = InputFrame::yaw_angle(frame.look_yaw);
            body.last_buttons = frame.buttons;
            let pressed = body.last_buttons & !body.prev_buttons;
            body.prev_buttons = body.last_buttons;
            if (pressed & InputFrame::JUMP) != 0 && movement.borrow().can_leap(body, &framed) {
                movement
                    .borrow()
                    .leap(body, &framed, self.seat_rules[0].jump_height);
            }
        }

        let live = [0];
        let mut movement_now = movement.borrow_mut();
        movement_now.forces(&mut state, &live, &framed, &self.seat_rules);
        let feet_before = movement_now.move_(&mut state, &live, &framed, tick, &mut self.events);
        movement_now.ground(&mut state, &live, tick, &mut self.events, &feet_before);
        let off = state.seats[0].body == PlayerBody::Airborne
            && movement_now
                .surfaces()
                .borrow()
                .landing(state.seats[0].pos, -1)
                == Surfaces::NONE;
        movement_now.unface(&mut state);
        drop(movement_now);
        let now = state.up[piece as usize];
        if now != was {
            self.turned = Some((was, now));
            self.from = state.seats[0].pos;
        }

        self.state = state;
        if off {
            self.active = false;
        }

        !off
    }

    /// In its piece's space, between its last two ticks' as far as its frames have run on.
    pub fn feet(&self) -> Vec3 {
        let share = (self.owed / Ticks::SECONDS_PER_TICK).clamp(0.0, 1.0);
        self.from.lerp(self.state.seats[0].pos, share)
    }

    pub fn piece(&self) -> i32 {
        self.state.seats[0].piece
    }

    /// `Faces::Up`.
    pub fn up(&self) -> i32 {
        self.state.up[self.piece() as usize]
    }

    /// What its eye is held by (`eye_hold`).
    pub fn here(&mut self) -> Shared<Surfaces> {
        let piece = self.piece();
        let movement = self.movement_of(piece);
        let surfaces = movement.borrow().surfaces();
        surfaces
    }

    /// Made once as MatchSim makes hers, from the match's stock of shapes.
    fn ship(&mut self) -> Shared<Pieces> {
        if let Some(pieces) = &self.pieces {
            return pieces.clone();
        }

        let config = &self.config;
        let stock = config.shapes();
        let grid = config.grid();
        let deck = ShapeStock::deck_of(&stock, &config.ship, &grid);
        let surfaces = Shared::new(Surfaces::new(
            Arc::clone(&config.ship),
            Some(Arc::clone(&grid)),
            Some(&deck),
        ));
        let turns = config.sea().capsized_movement;
        let faces = Shared::new(Faces::new(
            Arc::clone(&config.ship),
            surfaces,
            self.rules.brace_holds_to,
            turns,
            Some(Arc::clone(&stock)),
            0,
        ));
        let pieces = Shared::new(Pieces::new(
            Arc::clone(&config.ship),
            Arc::clone(&self.schedule),
            faces,
            self.rules.brace_holds_to,
            turns,
            config.sea(),
            Some(stock),
        ));
        self.pieces = Some(pieces.clone());
        pieces
    }

    fn movement_of(&mut self, piece: i32) -> Shared<Movement> {
        if let Some(made) = self.movements.get(&piece) {
            return made.clone();
        }

        let faces = self.ship().borrow_mut().faces(piece);
        let mut movement = Movement::new(
            Arc::clone(&self.rules),
            faces,
            None,
            self.config.grid(),
            piece,
            None,
            None,
        );
        movement.ghost = true;
        let made = Shared::new(movement);
        self.movements.insert(piece, made.clone());
        made
    }

    /// As MatchSim's rehome moves a seat; false once its piece is gone, or none of her stands.
    fn rehome(&mut self, state: &mut MatchState, pose: &ShipPose, tick: i32) -> bool {
        let standing = &pose.standing;
        if standing.is_empty() {
            return false;
        }

        for &piece in standing {
            let mut from = piece;
            while state.up[from as usize] == -1 && self.schedule.parent_of(from) >= 0 {
                from = self.schedule.parent_of(from);
            }

            state.up[piece as usize] = if state.up[from as usize] == -1 {
                Up::Deck as i32
            } else {
                state.up[from as usize]
            };
        }

        let count = self.ship().borrow().count();
        while !standing.contains(&state.seats[0].piece) {
            let player_piece = state.seats[0].piece;
            let Some(aft) =
                (0..count).find(|other| self.schedule.parent_of(*other) == player_piece)
            else {
                return false;
            };

            let player = &mut state.seats[0];
            player.piece = if player.pos.x < self.schedule.span_of(aft).y {
                aft
            } else {
                aft + 1
            };
            player.surface = Surfaces::NONE;
            if player.body == PlayerBody::Grounded {
                player.body = PlayerBody::Airborne;
                player.jumped = false;
                player.fall_from =
                    (Faces::to_frame(state.up[player.piece as usize]) * player.pos).y;
            }
        }

        let gone = self.schedule.piece_gone_tick(state.seats[0].piece);
        gone == -1 || tick < gone
    }

    fn honour(&mut self, snapshot: &Snapshot, pose: &Arc<ShipPose>, piece: i32) {
        let tick = field(snapshot, "tick").as_i32();
        if self.honoured == Some((tick, piece)) {
            return;
        }

        self.honoured = Some((tick, piece));
        self.crates = PropState::from_snapshot(snapshot, Some(&self.crates), None);
        let broken = MatchState::broken_in(field(snapshot, "railing_hp").as_amounts());
        self.ship()
            .borrow_mut()
            .honour(piece, pose, &broken, &self.crates, false);
    }
}
