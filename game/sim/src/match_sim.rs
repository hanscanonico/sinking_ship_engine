//! The match as an engine-free fixed-tick sim: `snapshot` is the whole truth.

mod bonus_upkeep;

use crate::bonus_plan::BonusPlan;
use crate::bonus_rules::BonusRules;
use crate::brawl_rules::BrawlRules;
use crate::currents::Currents;
use crate::faces::Faces;
use crate::faces::Up;
use crate::falls::Falls;
use crate::grab_reach::{GrabReach, Grabber};
use crate::hazards::Hazards;
use crate::input_frame::InputFrame;
use crate::match_config::MatchConfig;
use crate::match_state::MatchPhase;
use crate::match_state::MatchState;
use crate::match_verdict::MatchVerdict;
use crate::movement::Movement;
use crate::pieces::Pieces;
use crate::player_state::{Cause, PlayerAction, PlayerBody, PlayerState};
use crate::prop_kind::PropKind;
use crate::prop_state::{PropBody, PropState};
use crate::rect2::Rect2;
use crate::seat_rules::SeatRules;
use crate::seed_streams::SeedStreams;
use crate::shape_stock::ShapeStock;
use crate::shared::Shared;
use crate::ship_pose::ShipPose;
use crate::shove_resolver::{self, ShoveResolver};
use crate::sim_event::SimEvent;
use crate::sim_math::SimMath;
use crate::sink_schedule::SinkSchedule;
use crate::snapshot_field::field;
use crate::snapshot_field::Snapshot;
use crate::surfaces::Surfaces;
use crate::swim_meters::SwimMeters;
use crate::ticks::Ticks;
use crate::vec2::Vec2;
use crate::vec3::Vec3;
use indexmap::IndexMap;
use std::sync::Arc;

/// Once she breaks, a tick runs piece by piece of her (Pieces), aft to fore.
pub struct MatchSim {
    pub config: Arc<MatchConfig>,
    pub schedule: Arc<SinkSchedule>,
    /// The frame of her decks, what presentation asks.
    pub surfaces: Shared<Surfaces>,
    pub faces: Shared<Faces>,
    /// The whole ship first.
    pub pieces: Shared<Pieces>,
    pub state: MatchState,
    /// For tests: every crate stepped every tick, on every piece (Hazards.NeverRest).
    pub never_rest: bool,
    /// For tests: crates the last Restore made anew, what C#'s tests tell by ReferenceEquals.
    #[doc(hidden)]
    pub remade: Vec<bool>,
    rules: Arc<BrawlRules>,
    /// The piece in play's; each piece's made the first time a tick stands on it.
    hazards: Shared<Hazards>,
    movement: Shared<Movement>,
    hazards_of: IndexMap<i32, Shared<Hazards>>,
    movements: IndexMap<i32, Shared<Movement>>,
    windup_ticks: i32,
    active_ticks: i32,
    recovery_ticks: i32,
    stagger_ticks: i32,
    stagger_guard_ticks: i32,
    charge_threshold_ticks: i32,
    charge_full_ticks: i32,
    regen_delay_ticks: i32,
    hitstop_ticks: i32,
    hitstop_charged_ticks: i32,
    hitstop_braced_ticks: i32,
    credit_window_ticks: i32,
    kinds: Vec<Option<Arc<PropKind>>>,
    reach: GrabReach,
    /// Read as the tick starts; PropState.Holder and PlayerState.Bonuses are the truth.
    hands: Vec<i32>,
    rules_by_seat: Vec<Arc<SeatRules>>,
    /// Keyed by the held prop (-1 for none) and its bonuses' kind indices (Rerule).
    made_rules: IndexMap<String, Arc<SeatRules>>,
    grabbing: Vec<i32>,
    plan: BonusPlan,
    /// x along her, z across: what a bonus afloat drifts off.
    footprint: Rect2,
    /// Landing as the tick ends: empty between ticks.
    loosened: Vec<bonus_upkeep::Loosened>,
    dropped: Vec<(i32, Vec<i32>)>,
    /// Whether the last honour stood every crate on the whole ship, piece 0, alone.
    whole: bool,
}

impl MatchSim {
    pub const SNAPSHOT_VERSION: i32 = 16;

    pub fn new(match_config: Arc<MatchConfig>) -> Self {
        let config = match_config;
        let rules = Arc::clone(&config.rules);
        let schedule = config.schedule();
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
            surfaces.clone(),
            rules.brace_holds_to,
            turns,
            Some(Arc::clone(&stock)),
            0,
        ));
        let pieces = Shared::new(Pieces::new(
            Arc::clone(&config.ship),
            Arc::clone(&schedule),
            faces.clone(),
            rules.brace_holds_to,
            turns,
            config.sea(),
            Some(Arc::clone(&stock)),
        ));
        let currents = Currents::of_piece(&config, &schedule, 0).map(Shared::new);
        let hazards = Shared::new(Hazards::new(
            Arc::clone(&config),
            surfaces.clone(),
            0,
            Some(pieces.clone()),
            currents.clone(),
        ));
        let falls = Falls::of_piece(&config, &schedule, 0, currents.as_ref()).map(Shared::new);
        let movement = Shared::new(Movement::new(
            Arc::clone(&rules),
            faces.clone(),
            Some(hazards.clone()),
            Arc::clone(&grid),
            0,
            currents,
            falls,
        ));
        let mut hazards_of = IndexMap::new();
        hazards_of.insert(0, hazards.clone());
        let mut movements = IndexMap::new();
        movements.insert(0, movement.clone());
        let kinds = config
            .ship
            .props
            .iter()
            .map(|prop| prop.prop_kind())
            .collect();
        let reach = GrabReach::new(
            Arc::clone(&config.ship),
            Arc::clone(&rules),
            config.bonus_rules.clone(),
        );
        let plan = BonusPlan::drawn(
            config.bonus_rules.as_ref(),
            config.match_seed,
            config.scenario.clock,
            schedule.end_tick(),
        )
        .spilled(config.bonus_rules.as_ref(), config.match_seed, &schedule);
        MatchSim {
            windup_ticks: Ticks::from_seconds(rules.shove_windup),
            active_ticks: Ticks::from_seconds(rules.shove_active),
            recovery_ticks: Ticks::from_seconds(rules.shove_recovery),
            stagger_ticks: Ticks::from_seconds(rules.stagger),
            stagger_guard_ticks: Ticks::from_seconds(rules.stagger_guard),
            charge_threshold_ticks: Ticks::from_seconds(rules.charge_threshold),
            charge_full_ticks: Ticks::from_seconds(rules.charge_full),
            regen_delay_ticks: Ticks::from_seconds(rules.stamina_regen_delay),
            hitstop_ticks: Ticks::from_seconds(rules.hitstop),
            hitstop_charged_ticks: Ticks::from_seconds(rules.hitstop_charged),
            hitstop_braced_ticks: Ticks::from_seconds(rules.hitstop_braced),
            credit_window_ticks: Ticks::from_seconds(rules.credit_window),
            config,
            schedule,
            surfaces,
            faces,
            pieces,
            // C#'s State is null until Create or Restore sets it.
            state: MatchState::new(),
            never_rest: false,
            remade: Vec::new(),
            rules,
            hazards,
            movement,
            hazards_of,
            movements,
            kinds,
            reach,
            hands: Vec::new(),
            rules_by_seat: Vec::new(),
            made_rules: IndexMap::new(),
            grabbing: Vec::new(),
            plan,
            footprint: Rect2::from_xywh(0.0, 0.0, 0.0, 0.0),
            loosened: Vec::new(),
            dropped: Vec::new(),
            whole: false,
        }
        .with_footprint()
    }

    fn with_footprint(mut self) -> Self {
        self.footprint = Self::footprint_of(&self);
        self
    }

    /// Seats shuffled onto the spawns by the match stream, each facing amidships.
    pub fn create(match_config: &Arc<MatchConfig>) -> MatchSim {
        let mut sim = MatchSim::new(Arc::clone(match_config));
        let mut match_state = MatchState::new();
        match_state.match_seed = match_config.match_seed;
        match_state.rng = SeedStreams::derive(match_config.match_seed, "match");
        match_state.phase = if match_config.countdown_ticks > 0 {
            MatchPhase::Countdown
        } else {
            MatchPhase::Live
        };
        let spawns = &match_config.ship.spawns;
        let mut order: Vec<usize> = (0..spawns.len()).collect();
        for index in (1..order.len()).rev() {
            let other = match_state.rng.randi_range(0, index as i32) as usize;
            order.swap(index, other);
        }

        let rules = &match_config.rules;
        for seat in 0..match_config.seats {
            let mut player = PlayerState::new(seat);
            player.pos = spawns[order[seat as usize]];
            player.last_look =
                InputFrame::quantize_yaw(Vec2::new(-player.pos.x, -player.pos.z).angle());
            player.facing = InputFrame::yaw_angle(player.last_look);
            player.surface =
                sim.surfaces
                    .borrow()
                    .under(player.pos, rules.step_height, Surfaces::NONE);
            player.stamina = rules.stamina_max;
            player.cold = rules.cold_meter;
            player.breath = rules.breath_meter;
            match_state.seats.push(player);
        }

        match_state.props = PropState::from_layout(&match_config.ship);
        match_state.railing_hp = vec![rules.railing_hp; match_config.ship.railings.len()];
        let count = sim.pieces.borrow().count();
        while (match_state.up.len() as i32) < count {
            match_state.up.push(-1);
        }

        sim.state = match_state;
        sim
    }

    pub fn from_snapshot(snapshot: &Snapshot, match_config: &Arc<MatchConfig>) -> MatchSim {
        let mut sim = MatchSim::new(Arc::clone(match_config));
        sim.restore(snapshot);
        sim
    }

    /// Without building the ship again, as a predicting client does; crates as they stand are kept.
    pub fn restore(&mut self, snapshot: &Snapshot) {
        let version = field(snapshot, "v").as_i32();
        assert!(
            version == Self::SNAPSHOT_VERSION,
            "snapshot version {version}"
        );

        let kept = std::mem::take(&mut self.state.props);
        let mut made = Vec::new();
        self.state = MatchState::from_dict(snapshot, Some(&kept), Some(&mut made));
        self.remade = self
            .state
            .props
            .iter()
            .map(|crate_| made.iter().any(|anew| anew.prop == crate_.prop))
            .collect();
        let pose_now = self.pose();
        if kept.is_empty() || !self.whole || !Self::is_whole(&pose_now) {
            self.honour(&pose_now);
            return;
        }

        let broken = self.state.broken_railings();
        self.pieces
            .borrow_mut()
            .honour(0, &pose_now, &broken, &made, true);
    }

    pub fn snapshot(&mut self) -> Arc<Snapshot> {
        Arc::new(self.state.to_dict(Self::SNAPSHOT_VERSION))
    }

    /// What comes when, and what her events spill (ADR 0105).
    pub fn bonus_plan(&self) -> &BonusPlan {
        &self.plan
    }

    pub fn pose(&self) -> Arc<ShipPose> {
        self.schedule.pose_at(self.state.tick)
    }

    /// Metres over its feet a swimmer there swims over now: what the soak sorts the thrown by.
    pub fn swum_over(&self, feet: Vec3) -> f64 {
        self.movement.borrow().swum_over(feet, &self.pose())
    }

    /// Nobody left, her sinking over, or the winner out after the win (ADR 0107).
    pub fn is_over(&self) -> bool {
        self.state.phase == MatchPhase::Ended
    }

    /// Won, though play may go on.
    pub fn is_decided(&self) -> bool {
        self.state.decided()
    }

    /// One tick; a missing frame repeats that seat's last one.
    pub fn step(&mut self, frames: &[Option<InputFrame>]) -> Vec<SimEvent> {
        let mut events = Vec::new();
        if self.is_over() {
            self.state.events = Vec::new();
            return events;
        }

        let tick = self.state.tick;

        // Nobody goes out before Water: one list of the seats still in serves until then.
        let live = self.live_seats();
        Self::take_frames(&mut self.state, frames, tick, &live);
        self.count_hands();
        let pose_now = self.schedule.pose_at(tick);
        self.sinking_events(&pose_now, tick, &mut events);
        self.rehome(&pose_now, tick, &mut events);
        let playing = tick >= self.config.countdown_ticks;
        let mut exits: Vec<i32> = Vec::new();
        let mut going: Vec<i32> = Vec::new();
        let mut framed_of: IndexMap<i32, Arc<ShipPose>> = IndexMap::new();
        let standing = pose_now.standing.clone();
        for &piece in &standing {
            self.stand_on(piece);
            let here = self.on(&live, piece);

            // Till the piece's turn ends, points and pose are in its floor faces' frame (Movement.Face).
            let movement = self.movement.clone();
            let framed = movement.borrow_mut().face(
                &mut self.state,
                &pose_now.of_piece(piece),
                tick,
                &mut events,
            );
            framed_of.insert(piece, Arc::clone(&framed));
            if !playing {
                for player in &mut self.state.seats {
                    if player.piece == piece {
                        player.prev_buttons = player.last_buttons;
                    }
                }
            } else {
                self.intent(&here, &framed);
                self.grabs(tick, &mut events, &framed);
                self.brace_and_stamina(&here);
                movement
                    .borrow_mut()
                    .forces(&mut self.state, &here, &framed, &self.rules_by_seat);
                self.scramble_stamina(&here);
                movement
                    .borrow()
                    .hang(&mut self.state, &here, &framed, tick, &mut events);
                let gone_tick = self.schedule.piece_gone_tick(piece);
                let held_under = self.rules.outlast_a_piece && gone_tick >= 0 && tick >= gone_tick;
                let feet_before =
                    movement
                        .borrow_mut()
                        .move_(&mut self.state, &here, &framed, tick, &mut events);
                movement.borrow_mut().ground(
                    &mut self.state,
                    &here,
                    tick,
                    &mut events,
                    &feet_before,
                );
                Self::thaw(&mut self.state, &here);
                self.burst(piece, &here, &pose_now.of_piece(piece), tick, &mut events);
                let hazards = self.hazards.clone();
                hazards
                    .borrow_mut()
                    .step(&mut self.state, &pose_now, tick, &mut events);
                self.shoves(&here, &framed, tick, &mut events);
                let wet = self.water(&here, &framed, tick, &mut events, &feet_before, held_under);
                exits.extend(wet);
                let takes_tick = self.takes_tick(gone_tick);
                let on_piece = self.on(&self.live_seats(), piece);
                let players: Vec<&PlayerState> = on_piece
                    .iter()
                    .map(|&seat| &self.state.seats[seat as usize])
                    .collect();
                going.extend(MatchVerdict::gone_with(&players, &framed, tick, takes_tick));
            }

            movement.borrow_mut().unface(&mut self.state);
        }

        // Once every press is done, the sea takes its own and the plan brings what is due.
        self.bonuses_kept(&pose_now, tick, &mut events);
        self.bonuses_come(&pose_now, tick, &mut events);
        if playing {
            self.carry(&pose_now, &live);
            let left: Vec<i32> = self
                .live_seats()
                .into_iter()
                .filter(|seat| !going.contains(seat))
                .collect();

            // Spares before any seat goes out: one going down with her has none to count.
            let spares = self.spares(&left);
            let cold = {
                let players: Vec<&PlayerState> = left
                    .iter()
                    .map(|&seat| &self.state.seats[seat as usize])
                    .collect();
                let movements = &self.movements;
                let wade_depth = self.rules.wade_depth;
                let mut sunk = || Self::sunk(movements, wade_depth, &standing, &framed_of);
                MatchVerdict::by_the_cold(&players, &mut sunk, &spares)
            };
            for &seat in &going {
                self.out(seat, tick, &mut events, Cause::WithHer);
                exits.push(seat);
            }

            for &seat in &cold {
                self.out(seat, tick, &mut events, Cause::Cold);
                exits.push(seat);
            }

            MatchVerdict::place(
                &mut self.state,
                &exits,
                tick,
                &mut events,
                self.schedule.end_tick(),
                Some(&spares),
            );
        }

        self.bonuses_loosed(&pose_now, tick, &mut events);
        self.ride_the_lifts(&pose_now, tick);
        self.ride_with_holders();
        self.state.tick += 1;
        if self.state.phase == MatchPhase::Countdown
            && self.state.tick >= self.config.countdown_ticks
        {
            self.state.phase = MatchPhase::Live;
        }

        // C# hands the state the very list it fills; nothing reads it before the step is done.
        self.state.events = events.clone();
        events
    }

    /// What stands in a moving car ends the tick on its floor as the next tick has it.
    fn ride_the_lifts(&mut self, pose_now: &Arc<ShipPose>, tick: i32) {
        if !self.whole || pose_now.lifts.is_empty() {
            return;
        }

        let next = self.schedule.pose_at(tick + 1);
        let surfaces = self.surfaces.borrow();
        let floor = |surface: i32| {
            let lift = surfaces.lift_of(surface)?;
            let to = next.lifts.get(lift)?.floor;
            (to != pose_now.lifts[lift].floor).then_some(to)
        };
        let seats = &mut self.state.seats;
        for player in seats.iter_mut().filter(|p| p.body == PlayerBody::Grounded) {
            if let Some(floor) = floor(player.surface) {
                player.pos = player.pos.with_y(floor).held();
            }
        }

        let props = &mut self.state.props;
        for prop in props.iter_mut().filter(|p| p.body == PropBody::Grounded) {
            if let Some(floor) = floor(prop.surface) {
                prop.pos = prop.pos.with_y(floor).held();
            }
        }
    }

    fn sinking_events(&mut self, pose_now: &Arc<ShipPose>, tick: i32, events: &mut Vec<SimEvent>) {
        self.honour(pose_now);
        events.extend(self.schedule.events_at(tick));
    }

    fn honour(&mut self, pose_now: &Arc<ShipPose>) {
        self.whole = Self::is_whole(pose_now);
        for &piece in &pose_now.standing {
            let broken = self.state.broken_railings();
            self.pieces
                .borrow_mut()
                .honour(piece, pose_now, &broken, &self.state.props, false);
        }
    }

    fn is_whole(pose: &ShipPose) -> bool {
        pose.standing.len() == 1 && pose.standing[0] == 0
    }

    fn stand_on(&mut self, piece: i32) {
        if !self.movements.contains_key(&piece) {
            let faces = self.pieces.borrow_mut().faces(piece);
            let deck = faces.borrow_mut().surfaces(Up::Deck as i32, None);
            let currents = Currents::of_piece(&self.config, &self.schedule, piece).map(Shared::new);
            let hazards = Shared::new(Hazards::new(
                Arc::clone(&self.config),
                deck,
                piece,
                Some(self.pieces.clone()),
                currents.clone(),
            ));
            self.hazards_of.insert(piece, hazards.clone());
            let falls = Falls::of_piece(&self.config, &self.schedule, piece, currents.as_ref())
                .map(Shared::new);
            let movement = Shared::new(Movement::new(
                Arc::clone(&self.rules),
                faces,
                Some(hazards),
                self.config.grid(),
                piece,
                currents,
                falls,
            ));
            self.movements.insert(piece, movement);
        }

        self.movement = self.movements[&piece].clone();
        self.hazards = self.hazards_of[&piece].clone();
        self.hazards.borrow_mut().never_rest = self.never_rest;
    }

    /// When a piece takes whoever is still in it down: as it goes, or once all of her is gone.
    fn takes_tick(&self, gone_tick: i32) -> i32 {
        if gone_tick < 0 || !self.rules.outlast_a_piece {
            return gone_tick;
        }

        let whole = self.schedule.gone_tick();
        if whole < 0 {
            -1
        } else {
            whole.max(gone_tick)
        }
    }

    fn on(&self, seats: &[i32], piece: i32) -> Vec<i32> {
        seats
            .iter()
            .copied()
            .filter(|&seat| self.state.seats[seat as usize].piece == piece)
            .collect()
    }

    /// Seats on a piece gone move to its child under them; a seat stood on nothing there falls.
    fn rehome(&mut self, pose_now: &Arc<ShipPose>, tick: i32, events: &mut Vec<SimEvent>) {
        let standing = &pose_now.standing;
        for &piece in standing {
            let mut from = piece;
            while self.state.up[from as usize] == -1 {
                from = self.schedule.parent_of(from);
            }

            self.state.up[piece as usize] = self.state.up[from as usize];
        }

        for seat in 0..self.state.seats.len() {
            if standing.contains(&self.state.seats[seat].piece) {
                continue;
            }

            while !standing.contains(&self.state.seats[seat].piece) {
                let aft = self.children_of(self.state.seats[seat].piece);
                let x = self.state.seats[seat].pos.x;
                self.state.seats[seat].piece = if x < self.schedule.span_of(aft).y {
                    aft
                } else {
                    aft + 1
                };
            }

            self.state.seats[seat].climb_left = 0;
            self.state.seats[seat].hang = 0;
            if self.state.seats[seat].body != PlayerBody::Grounded {
                continue;
            }

            let piece = self.state.seats[seat].piece;
            let up = self.state.up[piece as usize];
            let feet = Faces::to_frame(up) * self.state.seats[seat].pos;
            let faces = self.pieces.borrow_mut().faces(piece);
            let surfaces = faces.borrow_mut().surfaces(up, None);
            let under = surfaces
                .borrow()
                .under(feet, self.rules.step_height, Surfaces::NONE);
            let player = &mut self.state.seats[seat];
            player.surface = under;
            if player.surface == Surfaces::NONE {
                player.body = PlayerBody::Airborne;
                player.jumped = false;
                player.fall_from = feet.y;
                events.push(SimEvent::fell(tick, player.seat));
            }
        }
    }

    /// The aft one of the two pieces it broke into.
    fn children_of(&self, piece: i32) -> i32 {
        let count = self.pieces.borrow().count();
        for other in 0..count {
            if self.schedule.parent_of(other) == piece {
                return other;
            }
        }

        -1
    }

    /// A body in the air or sea over another piece goes across to it, through the world.
    fn carry(&mut self, pose_now: &Arc<ShipPose>, live: &[i32]) {
        let standing = &pose_now.standing;
        if standing.len() == 1 {
            return;
        }

        for &seat in live {
            let player = &self.state.seats[seat as usize];
            let loose = player.body == PlayerBody::Airborne || player.body == PlayerBody::Swimming;
            if !loose
                || player.is_climbing()
                || player.is_hanging()
                || self.pieces.borrow().piece_at(standing, player.pos.x) == player.piece
            {
                continue;
            }

            let world = pose_now.of_piece(player.piece).transform * player.pos;
            for &other in standing {
                let there = pose_now.of_piece(other).transform.affine_inverse() * world;
                let from = self.state.seats[seat as usize].piece;
                if other != from && self.pieces.borrow().piece_at(standing, there.x) == other {
                    Pieces::carry(&mut self.state.seats[seat as usize], from, other, pose_now);
                    break;
                }
            }
        }
    }

    fn sunk(
        movements: &IndexMap<i32, Shared<Movement>>,
        wade_depth: f64,
        standing: &[i32],
        framed_of: &IndexMap<i32, Arc<ShipPose>>,
    ) -> bool {
        for piece in standing {
            let surfaces = movements[piece].borrow().surfaces();
            if !surfaces.borrow().sunk(&framed_of[piece], wade_depth) {
                return false;
            }
        }

        true
    }

    fn here(&self) -> Shared<Surfaces> {
        self.movement.borrow().surfaces()
    }

    fn live_seats(&self) -> Vec<i32> {
        self.state
            .seats
            .iter()
            .filter(|player| !player.is_out())
            .map(|player| player.seat)
            .collect()
    }

    fn take_frames(state: &mut MatchState, frames: &[Option<InputFrame>], tick: i32, live: &[i32]) {
        for &seat in live {
            let player = &mut state.seats[seat as usize];
            let frame = if (player.seat as usize) < frames.len() {
                frames[player.seat as usize]
            } else {
                None
            };
            let Some(frame) = frame else {
                continue;
            };

            let valid = frame.validated(player.seat, tick);
            player.last_move = valid.move_;
            player.last_look = valid.look_yaw;
            player.last_buttons = valid.buttons;

            // A seat's facing is its look, by any amount, every tick.
            player.facing = InputFrame::yaw_angle(valid.look_yaw);
        }
    }

    fn intent(&mut self, live: &[i32], pose_now: &Arc<ShipPose>) {
        for &seat in live {
            let s = seat as usize;
            if self.state.seats[s].is_frozen() {
                continue;
            }

            // A stagger drops the shove being readied; a charge is paid on release, so none is refunded.
            let action = self.state.seats[s].action;
            let readying = action == PlayerAction::Windup || action == PlayerAction::Charge;
            if readying && self.state.seats[s].is_staggered() {
                Self::enter(&mut self.state.seats[s], PlayerAction::Idle);
            }

            if self.state.seats[s].action != PlayerAction::Idle {
                self.state.seats[s].action_ticks += 1;
                self.advance_action(seat, live);
            }

            let player = &mut self.state.seats[s];
            let pressed = player.last_buttons & !player.prev_buttons;
            player.prev_buttons = player.last_buttons;
            if player.is_staggered() {
                continue;
            }

            if (pressed & InputFrame::GRAB) != 0 {
                self.grabbing.push(seat);
            }

            // A swimmer with Undertow shoves from the water (ADR 0109).
            let swims_up = player.body == PlayerBody::Swimming
                && !player.is_climbing()
                && self.rules_by_seat[s].undertow > 0.0;
            if (pressed & InputFrame::SHOVE) != 0
                && player.action == PlayerAction::Idle
                && (player.body == PlayerBody::Grounded || swims_up)
                && !player.is_hanging()
            {
                player.action = PlayerAction::Windup;
                player.action_ticks = 0;
                player.shove_spent = false;
            }

            if (pressed & InputFrame::JUMP) != 0 {
                if player.is_hanging() {
                    // Hanging, a jump is a pull up onto the deck over the hold (ADR 0106).
                    let movement = self.movement.clone();
                    movement
                        .borrow()
                        .pull_up(&mut self.state.seats[s], pose_now);
                } else {
                    self.jump(seat, pose_now);
                }
            }
        }
    }

    fn jump(&mut self, seat: i32, pose_now: &Arc<ShipPose>) {
        let movement = self.movement.clone();
        let player = &self.state.seats[seat as usize];
        if player.action != PlayerAction::Idle
            || (player.last_buttons & InputFrame::BRACE) != 0
            || player.exhausted
            || player.stamina < self.rules.jump_cost
            || !movement.borrow().can_leap(player, pose_now)
        {
            return;
        }

        self.spend(seat, self.rules.jump_cost);
        let height = self.rules_by_seat[seat as usize].jump_height;
        movement
            .borrow()
            .leap(&mut self.state.seats[seat as usize], pose_now, height);
    }

    fn count_hands(&mut self) {
        let count = self.state.seats.len();
        if self.hands.len() != count {
            self.hands = vec![-1; count];
        }

        for hand in self.hands.iter_mut() {
            *hand = -1;
        }

        for prop in &self.state.props {
            if prop.holder != -1 {
                self.hands[prop.holder as usize] = prop.prop;
            }
        }

        // C# pads the list with nulls and cuts it to the seats, then rerules every seat.
        self.rules_by_seat.truncate(count);
        for seat in 0..count {
            let made = self.made_for(seat as i32);
            if seat < self.rules_by_seat.len() {
                self.rules_by_seat[seat] = made;
            } else {
                self.rules_by_seat.push(made);
            }
        }
    }

    fn hold(&mut self, seat: i32, prop: i32) {
        self.hands[seat as usize] = prop;
        self.rerule(seat);
    }

    fn rerule(&mut self, seat: i32) {
        let made = self.made_for(seat);
        let had = self.rules_by_seat[seat as usize].stamina;
        if made.stamina != had {
            // Its bar keeps its share: a bonus taken never tires a seat, one lost never rests it.
            let player = &mut self.state.seats[seat as usize];
            player.stamina = player.stamina * made.stamina / had;
        }

        self.rules_by_seat[seat as usize] = made;
    }

    fn made_for(&mut self, seat: i32) -> Arc<SeatRules> {
        let player = &self.state.seats[seat as usize];
        let bonuses: Vec<String> = player.bonuses.iter().map(|kind| kind.to_string()).collect();
        let has = format!("{} {}", self.hands[seat as usize], bonuses.join(","));
        if let Some(made) = self.made_rules.get(&has) {
            return Arc::clone(made);
        }

        let kinds = BonusRules::kinds_of(self.config.bonus_rules.as_ref(), &player.bonuses);
        let held = self.held_kind(seat);
        let made = Arc::new(SeatRules::of(&self.rules, held.as_ref(), Some(&kinds)));
        self.made_rules.insert(has, Arc::clone(&made));
        made
    }

    fn held_kind(&self, seat: i32) -> Option<Arc<PropKind>> {
        let held = self.hands[seat as usize];
        if held != -1 {
            self.kinds[held as usize].clone()
        } else {
            None
        }
    }

    fn ride_with_holders(&mut self) {
        for index in 0..self.state.props.len() {
            let holder = self.state.props[index].holder;
            if holder != -1 {
                self.state.props[index].pos = self.state.seats[holder as usize].pos;
            }
        }
    }

    /// A hanger lets go, a falling body catches a hold (ADR 0106), else what the press reaches.
    fn grabs(&mut self, tick: i32, events: &mut Vec<SimEvent>, pose_now: &Arc<ShipPose>) {
        let mut claims: IndexMap<i32, i32> = IndexMap::new();
        let mut bonus_claims: IndexMap<i32, i32> = IndexMap::new();
        let grabbing = std::mem::take(&mut self.grabbing);
        let standing: Vec<i32> = (0..self.state.seats.len() as i32)
            .filter(|seat| !grabbing.contains(seat))
            .filter(|&seat| {
                let player = &self.state.seats[seat as usize];
                player.grab_left > 0 && !player.is_out()
            })
            .collect();
        let buffer = Ticks::from_seconds(self.config.rules.grab_buffer);
        for &seat in &grabbing {
            let s = seat as usize;
            if self.state.seats[s].is_hanging() {
                Movement::let_go(&mut self.state.seats[s]);
                self.state.seats[s].grab_left = 0;
                continue;
            }

            let reached =
                self.reach_for(seat, tick, pose_now, &mut claims, &mut bonus_claims, events);
            self.state.seats[s].grab_left = if reached { 0 } else { buffer };
        }

        // A press made a moment early takes what comes within reach (ADR 0291).
        for seat in standing {
            let s = seat as usize;
            self.state.seats[s].grab_left -= 1;
            if self.hands[s] != -1
                || self.state.seats[s].is_hanging()
                || self.reach_for(seat, tick, pose_now, &mut claims, &mut bonus_claims, events)
            {
                self.state.seats[s].grab_left = 0;
            }
        }

        self.take_bonuses(&bonus_claims, tick, events);
        let mut claimed: Vec<i32> = claims.keys().copied().collect();
        claimed.sort();
        for prop in claimed {
            let seat = claims[&prop];
            let taken = &mut self.state.props[prop as usize];
            taken.body = PropBody::Held;
            taken.holder = seat;
            taken.vel = Vec3::ZERO;
            taken.surface = Surfaces::NONE;
            self.hold(seat, prop);
            events.push(SimEvent::prop_grabbed(tick, seat, prop));
        }
    }

    /// A falling body catches a hold, else the press takes, or lets go; false for none of them.
    fn reach_for(
        &mut self,
        seat: i32,
        tick: i32,
        pose_now: &Arc<ShipPose>,
        claims: &mut IndexMap<i32, i32>,
        bonus_claims: &mut IndexMap<i32, i32>,
        events: &mut Vec<SimEvent>,
    ) -> bool {
        let s = seat as usize;
        let mine = Arc::clone(&self.rules_by_seat[s]);
        if self
            .movement
            .borrow()
            .catch(&mut self.state.seats[s], pose_now, &mine)
        {
            return true;
        }

        let here = self.here();
        let height = self.movement.borrow().height_of(&self.state.seats[s]);
        let press = {
            let surfaces = here.borrow();
            let player = &self.state.seats[s];
            let by = Grabber {
                player,
                up: self.state.up[player.piece as usize],
                height,
                tick,
            };
            self.reach.press(
                by,
                self.hands[s],
                &self.state.bonuses,
                &self.state.props,
                &surfaces,
            )
        };
        if press.aboard != -1 {
            let point = self.state.bonuses[press.aboard as usize].point(&self.config.ship);
            self.claim(bonus_claims, press.aboard, seat, point);
        } else if press.let_go != -1 {
            events.push(SimEvent::prop_let_go(tick, seat, press.let_go));
            self.let_go(seat, tick, events);
        } else if press.prop != -1 {
            let point = self.state.props[press.prop as usize].pos;
            self.claim(claims, press.prop, seat, point);
        } else {
            return false;
        }

        true
    }

    fn claim(&self, claims: &mut IndexMap<i32, i32>, claimed: i32, seat: i32, at: Vec3) {
        let nearer = match claims.get(&claimed) {
            None => true,
            Some(&other) => Self::nearer(
                &self.state.seats[seat as usize],
                &self.state.seats[other as usize],
                at,
            ),
        };
        if nearer {
            claims.insert(claimed, seat);
        }
    }

    fn take_bonuses(&mut self, claims: &IndexMap<i32, i32>, tick: i32, events: &mut Vec<SimEvent>) {
        let mut taken: Vec<i32> = claims.keys().copied().collect();
        taken.sort();
        for &index in &taken {
            let bonus = self.state.bonuses[index as usize].clone();
            let seat = claims[&index];
            self.state.seats[seat as usize].add_bonus(bonus.kind);
            self.rerule(seat);
            events.push(SimEvent::bonus_taken(tick, seat, bonus.kind, bonus.spot));
        }

        taken.reverse();
        for index in taken {
            self.state.bonuses.remove(index as usize);
        }
    }

    fn let_go(&mut self, seat: i32, tick: i32, events: &mut Vec<SimEvent>) {
        let prop = self.hands[seat as usize];
        self.hold(seat, -1);
        let piece = self.state.seats[seat as usize].piece;
        let pos = self.state.seats[seat as usize].pos;
        let deck = self.state.up[piece as usize] == Up::Deck as i32;
        let held = &mut self.state.props[prop as usize];
        held.holder = -1;
        held.vel = Vec3::ZERO;
        held.surface = Surfaces::NONE;
        if !deck {
            Self::lose_prop(held, tick, events);
            return;
        }

        held.body = PropBody::Airborne;
        held.pos = pos;
    }

    fn lose_prop(prop: &mut PropState, tick: i32, events: &mut Vec<SimEvent>) {
        prop.body = PropBody::Lost;
        prop.holder = -1;
        prop.surface = Surfaces::NONE;
        prop.vel = Vec3::ZERO;
        events.push(SimEvent::prop_lost(tick, prop.prop));
    }

    fn nearer(player: &PlayerState, other: &PlayerState, point: Vec3) -> bool {
        let at = Vec2::new(point.x, point.z);
        let mine = (Vec2::new(player.pos.x, player.pos.z) - at).length_squared();
        mine < (Vec2::new(other.pos.x, other.pos.z) - at).length_squared()
    }

    fn advance_action(&mut self, seat: i32, live: &[i32]) {
        let s = seat as usize;
        let held = (self.state.seats[s].last_buttons & InputFrame::SHOVE) != 0;
        match self.state.seats[s].action {
            PlayerAction::Windup => {
                let ticks = self.state.seats[s].action_ticks;
                if held && ticks >= self.charge_threshold_ticks {
                    let player = &self.state.seats[s];
                    if player.exhausted
                        || player.stamina < self.rules.charge_cost
                        || !self.rules_by_seat[s].may_charge
                    {
                        self.fire(seat, live);
                    } else {
                        let player = &mut self.state.seats[s];
                        player.charge = player.action_ticks;
                        Self::enter(player, PlayerAction::Charge);
                    }
                } else if !held && ticks >= self.windup_ticks {
                    self.fire(seat, live);
                }
            }
            PlayerAction::Charge => {
                let player = &mut self.state.seats[s];
                player.charge = SimMath::min_i32(player.charge + 1, self.charge_full_ticks);
                if !held {
                    self.spend(seat, self.rules.charge_cost);
                    self.fire(seat, live);
                }
            }
            PlayerAction::Active => {
                if self.state.seats[s].action_ticks >= self.active_ticks {
                    Self::enter(&mut self.state.seats[s], PlayerAction::Recovery);
                }
            }
            PlayerAction::Recovery => {
                if self.state.seats[s].action_ticks >= self.recovery_ticks {
                    Self::enter(&mut self.state.seats[s], PlayerAction::Idle);
                }
            }
            PlayerAction::Idle => {}
        }
    }

    fn enter(player: &mut PlayerState, action: PlayerAction) {
        player.action = action;
        player.action_ticks = 0;
        if action == PlayerAction::Idle || action == PlayerAction::Recovery {
            player.charge = 0;
        }
    }

    fn fire(&mut self, seat: i32, live: &[i32]) {
        Self::enter(&mut self.state.seats[seat as usize], PlayerAction::Active);
        let pos = self.state.seats[seat as usize].pos;
        let shover = self.candidate(seat);
        let candidates = self.candidates(live, &[Vec2::new(pos.x, pos.z)]);
        let here = self.here();
        let facing = ShoveResolver::autoaim_up(
            &shover,
            self.reach_up(seat),
            self.state.seats[seat as usize].facing,
            &candidates,
            (self.rules.shove_reach, self.rules.autoaim_cone_deg),
            &here.borrow(),
            self.rules.step_height,
        );
        self.state.seats[seat as usize].shove_facing = facing;
    }

    fn brace_and_stamina(&mut self, live: &[i32]) {
        let dt = Ticks::SECONDS_PER_TICK;
        for &seat in live {
            let s = seat as usize;
            if self.state.seats[s].is_frozen() {
                continue;
            }

            if self.state.seats[s].is_hanging() {
                // A hold is kept by the arms (ADR 0106): run dry, they let go.
                self.state.seats[s].bracing = false;
                self.spend(seat, self.rules.hang_drain * dt);
                if self.state.seats[s].exhausted {
                    Movement::let_go(&mut self.state.seats[s]);
                }

                continue;
            }

            let may_brace = self.rules_by_seat[s].may_brace;
            let holds = self.rules_by_seat[s].stamina;
            let player = &mut self.state.seats[s];
            player.bracing = (player.last_buttons & InputFrame::BRACE) != 0
                && may_brace
                && player.action == PlayerAction::Idle
                && player.body == PlayerBody::Grounded
                && !player.is_staggered()
                && !player.exhausted;
            if player.bracing {
                self.spend(seat, self.rules.brace_drain * dt);
                let player = &mut self.state.seats[s];
                player.bracing = !player.exhausted;
            } else if player.stamina_wait > 0 {
                player.stamina_wait -= 1;
            } else {
                let full = self.rules.stamina_max * holds;
                player.stamina = SimMath::min(
                    player.stamina + (self.rules.stamina_regen * dt * holds),
                    full,
                );
                if player.stamina == full {
                    player.exhausted = false;
                }
            }
        }
    }

    fn scramble_stamina(&mut self, live: &[i32]) {
        let drain = self.rules.scramble_drain * Ticks::SECONDS_PER_TICK;
        for &seat in live {
            if self.state.seats[seat as usize].scrambling {
                self.spend(seat, drain);
            }
        }
    }

    fn spend(&mut self, seat: i32, amount: f64) {
        let player = &mut self.state.seats[seat as usize];
        player.stamina = SimMath::max(player.stamina - amount, 0.0);
        player.stamina_wait = self.regen_delay_ticks;
        if player.stamina == 0.0 {
            player.exhausted = true;
        }
    }

    fn thaw(state: &mut MatchState, live: &[i32]) {
        for &seat in live {
            let player = &mut state.seats[seat as usize];
            if !player.is_frozen() {
                continue;
            }

            player.hitstop -= 1;
            if !player.is_frozen() {
                player.vel = player.held_vel;
                player.held_vel = Vec3::ZERO;
            }
        }
    }

    /// How much higher a shove reaches over its feet: a swimmer's Undertow, else none.
    fn reach_up(&self, seat: i32) -> f64 {
        if self.state.seats[seat as usize].body == PlayerBody::Swimming {
            self.rules_by_seat[seat as usize].undertow
        } else {
            0.0
        }
    }

    /// By charge and Heavy hands, and from a braced stance its Brace kick (ADR 0109).
    fn shove_speed(&self, seat: usize, pose_now: &Arc<ShipPose>) -> (f64, bool) {
        let shover = &self.state.seats[seat];
        let mine = &self.rules_by_seat[seat];
        let braced = (shover.last_buttons & InputFrame::BRACE) != 0
            || shover.scrambling
            || pose_now.slope_deg() > mine.grip_angle_deg;
        let kick = mine.kick > 1.0 && shover.body == PlayerBody::Grounded && braced;
        let speed = self.knockback(shover) * mine.shove_mult;
        if kick {
            (speed * mine.kick, true)
        } else {
            (speed, false)
        }
    }

    fn shoves(
        &mut self,
        live: &[i32],
        pose_now: &Arc<ShipPose>,
        tick: i32,
        events: &mut Vec<SimEvent>,
    ) {
        let mut attempts: Vec<shove_resolver::Attempt> = Vec::new();
        let mut origins: Vec<Vec2> = Vec::new();
        for &seat in live {
            let player = &self.state.seats[seat as usize];
            if player.action == PlayerAction::Active
                && !player.shove_spent
                && !player.is_staggered()
            {
                attempts.push(
                    shove_resolver::Attempt::new(
                        player.seat,
                        player.pos,
                        self.rules.body_radius,
                        Vec2::from_angle(player.shove_facing),
                    )
                    .reaching_up(self.reach_up(seat)),
                );
                origins.push(Vec2::new(player.pos.x, player.pos.z));
            }
        }

        if attempts.is_empty() {
            return;
        }

        let here = self.here();
        let candidates = self.candidates(live, &origins);
        let hits = ShoveResolver::resolve(
            &attempts,
            &candidates,
            self.rules.shove_reach,
            self.rules.shove_cone_deg,
            &here.borrow(),
            self.rules.step_height,
        );
        let count = self.state.seats.len();
        let mut knock = vec![Vec2::ZERO; count];
        let mut rock = vec![Vec2::ZERO; count];
        let mut hit_by = vec![-1; count];
        let mut charged_by = vec![-1; count];
        let mut open_to = vec![-1; count];
        let mut landed = vec![0i32; count];
        let mut staggers = vec![0i32; count];
        let mut stops = vec![0i32; count];
        for hit in &hits {
            let target_seat = hit.target as usize;
            let shover_seat = hit.shover as usize;
            let (mut speed, kick) = self.shove_speed(shover_seat, pose_now);
            let mut stop = self.hitstop_of(&self.state.seats[shover_seat]);
            if self.state.seats[target_seat].is_staggered() {
                speed *= self.rules.restagger_mult;
            }

            speed *= self.rules_by_seat[target_seat].knockback_share;
            if self.braced_against(
                &self.state.seats[target_seat],
                &self.state.seats[shover_seat],
                hit.direction,
            ) {
                speed *= 1.0 - self.rules.brace_reduction;
                stop = self.hitstop_braced_ticks;
            } else {
                // Unbraced, it may knock bonuses loose; a brace keeps them (ADR 0116).
                if open_to[target_seat] == -1 {
                    open_to[target_seat] = hit.shover;
                }

                if !self.guarded(&self.state.seats[target_seat], tick) {
                    let longer = Ticks::from_seconds(self.rules_by_seat[shover_seat].shove_stagger);
                    staggers[target_seat] = SimMath::max_i32(staggers[target_seat], 1 + longer);
                }
            }

            // From the water, a shove at a seat out of it pulls that seat toward the sea.
            let pulls = self.state.seats[shover_seat].body == PlayerBody::Swimming
                && self.state.seats[target_seat].body != PlayerBody::Swimming;
            let way = if pulls { -hit.direction } else { hit.direction };
            knock[target_seat] = knock[target_seat] + (way * speed);
            if kick {
                events.push(SimEvent::kicked(tick, hit.shover, hit.target));
            }

            if pulls {
                events.push(SimEvent::pulled_in(tick, hit.target, hit.shover));
            }

            // One shove landing on two bodies rocks its shover back once.
            rock[shover_seat] = -hit.direction * self.rules.recoil;
            self.state.seats[shover_seat].shoves += 1 - landed[shover_seat];
            landed[shover_seat] = 1;
            stops[target_seat] = SimMath::max_i32(stops[target_seat], stop);
            stops[shover_seat] = SimMath::max_i32(stops[shover_seat], stop);
            events.push(SimEvent::shove_landed(tick, hit.shover, hit.target));
            if hit_by[target_seat] == -1 {
                hit_by[target_seat] = hit.shover;
            }

            if self.state.seats[shover_seat].is_charged() && charged_by[target_seat] == -1 {
                charged_by[target_seat] = hit.shover;
            }
        }

        let hazards = self.hazards.clone();
        let crate_candidates = hazards.borrow().candidates(
            &self.state,
            count as i32,
            &origins,
            self.rules.shove_reach,
        );
        let crate_hits = ShoveResolver::resolve(
            &attempts,
            &crate_candidates,
            self.rules.shove_reach,
            self.rules.shove_cone_deg,
            &here.borrow(),
            self.rules.step_height,
        );
        for hit in &crate_hits {
            let shover_seat = hit.shover as usize;
            let (knockback, _) = self.shove_speed(shover_seat, pose_now);
            hazards
                .borrow_mut()
                .shove(&mut self.state, hit, count as i32, knockback, tick);
            rock[shover_seat] = -hit.direction * self.rules.recoil;
            landed[shover_seat] = 1;
            let stop = self.hitstop_of(&self.state.seats[shover_seat]);
            stops[shover_seat] = SimMath::max_i32(stops[shover_seat], stop);
        }

        for &seat in live {
            let s = seat as usize;
            if hit_by[s] == -1 && landed[s] == 0 {
                continue;
            }

            if landed[s] == 1 {
                self.state.seats[s].shove_spent = true;
            }

            let moving = {
                let player = &self.state.seats[s];
                if player.is_frozen() {
                    player.held_vel
                } else {
                    player.vel
                }
            };
            let mut planar = Vec2::new(moving.x, moving.z);
            if hit_by[s] != -1 {
                planar = knock[s] + rock[s];
                {
                    let player = &mut self.state.seats[s];
                    player.last_hit_by = hit_by[s];
                    player.last_hit_crate = -1;
                    player.last_hit_at = tick;
                }

                let kind = self.held_kind(seat);
                if charged_by[s] != -1 && kind.as_ref().is_some_and(|kind| kind.loose_on_charge) {
                    events.push(SimEvent::knocked_loose(
                        tick,
                        seat,
                        self.hands[s],
                        charged_by[s],
                    ));
                    self.let_go(seat, tick, events);
                }

                if open_to[s] != -1 {
                    let more = self.rules_by_seat[open_to[s] as usize].knocks_loose;
                    self.knock_loose(seat, open_to[s], more, knock[s], tick, events);
                }
                if self.state.seats[s].is_hanging() {
                    // Knocked off what it hangs by, pulling up or not (ADR 0106).
                    Movement::let_go(&mut self.state.seats[s]);
                } else if self.state.seats[s].is_climbing() {
                    self.knock_back_in(seat, tick, events);
                }

                if staggers[s] > 0 {
                    let player = &mut self.state.seats[s];
                    player.stagger_ticks = self.stagger_ticks + staggers[s] - 1;
                    player.staggered_at = tick;
                    player.bracing = false;
                    Self::enter(player, PlayerAction::Idle);
                }
            } else {
                planar = planar + rock[s];
            }

            self.state.seats[s].freeze(Vec3::new(planar.x, moving.y, planar.y), stops[s]);
        }
    }

    fn guarded(&self, target: &PlayerState, tick: i32) -> bool {
        if target.is_staggered() || target.staggered_at < 0 {
            return false;
        }

        tick - target.staggered_at < self.stagger_guard_ticks
    }

    fn knockback(&self, shover: &PlayerState) -> f64 {
        if !shover.is_charged() {
            return self.rules.knockback;
        }

        SimMath::lerp(
            self.rules.knockback,
            self.rules.charged_knockback,
            self.charge_weight(shover),
        )
    }

    fn hitstop_of(&self, shover: &PlayerState) -> i32 {
        if !shover.is_charged() {
            return self.hitstop_ticks;
        }

        SimMath::round_to_int(SimMath::lerp(
            self.hitstop_ticks as f64,
            self.hitstop_charged_ticks as f64,
            self.charge_weight(shover),
        ))
    }

    /// A room giving way this tick throws who and what stands before it (ADR 0311).
    fn burst(
        &mut self,
        piece: i32,
        live: &[i32],
        here: &Arc<ShipPose>,
        tick: i32,
        events: &mut Vec<SimEvent>,
    ) {
        let schedule = Arc::clone(&self.schedule);
        for burst in schedule.bursts() {
            if burst.at != tick || burst.piece != piece {
                continue;
            }

            let structure = schedule.structure_of(piece);
            let up = self.state.up[piece as usize];
            for &seat in live {
                let player = &self.state.seats[seat as usize];
                if player.is_climbing() {
                    continue;
                }

                let height = self.movement.borrow().height_of(player);
                let feet = Faces::to_ship(up) * player.pos;
                let Some(sent) = burst.throws(&self.rules, &structure, here, feet, height) else {
                    continue;
                };
                let sent = Faces::to_frame(up) * sent;
                if self.thrown_by(seat, sent, tick) {
                    events.push(SimEvent::knocked_down(tick, seat, burst.cell()));
                }
            }

            if up == Up::Deck as i32 {
                self.hazards
                    .borrow()
                    .burst(&mut self.state, burst, &structure, here, tick);
            }
        }
    }

    /// Whether it lost its feet: a brace that faces it keeps them.
    fn thrown_by(&mut self, seat: i32, sent: Vec3, tick: i32) -> bool {
        let away = Vec2::new(sent.x, sent.z);
        let player = &mut self.state.seats[seat as usize];
        if player.is_hanging() {
            Movement::let_go(player);
        }

        let braced =
            player.bracing && player.braced_against(away.normalized(), self.rules.brace_arc_deg);
        let away = if braced {
            away * (1.0 - self.rules.brace_reduction)
        } else {
            player.stagger_ticks = SimMath::max_i32(
                player.stagger_ticks,
                Ticks::from_seconds(self.rules.burst_stagger),
            );
            player.staggered_at = tick;
            player.bracing = false;
            Self::enter(player, PlayerAction::Idle);
            away
        };
        let rise = player.vel.y;
        player.freeze(Vec3::new(away.x, rise, away.y), self.hitstop_ticks);
        !braced
    }

    fn charge_weight(&self, shover: &PlayerState) -> f64 {
        (shover.charge - self.charge_threshold_ticks) as f64
            / (self.charge_full_ticks - self.charge_threshold_ticks) as f64
    }

    fn braced_against(&self, target: &PlayerState, shover: &PlayerState, direction: Vec2) -> bool {
        if shover.charge >= self.charge_full_ticks {
            return false;
        }

        target.braced_against(direction, self.rules.brace_arc_deg)
    }

    fn water(
        &mut self,
        live: &[i32],
        pose_now: &Arc<ShipPose>,
        tick: i32,
        events: &mut Vec<SimEvent>,
        feet_before: &[f64],
        held_under: bool,
    ) -> Vec<i32> {
        let dt = Ticks::SECONDS_PER_TICK;
        let movement = self.movement.clone();
        let here = self.here();
        let mut exits = Vec::new();
        for &seat in live {
            let s = seat as usize;
            if self.state.seats[s].body == PlayerBody::Swimming {
                self.state.seats[s].wet_ticks += 1;
            }

            if self.state.seats[s].is_frozen() {
                continue;
            }

            let height = movement.borrow().height_of(&self.state.seats[s]);
            SwimMeters::soak(
                &mut self.state.seats[s],
                height,
                &here.borrow(),
                &self.rules,
                pose_now,
            );
            SwimMeters::breathe(
                &mut self.state.seats[s],
                height,
                &here.borrow(),
                &self.rules,
                pose_now,
            );
            if self.state.seats[s].body != PlayerBody::Swimming {
                let in_the_sea = movement.borrow().in_the_sea(&self.state.seats[s], pose_now);
                if !in_the_sea && !self.swept(seat, pose_now) {
                    // Under the sea in a piece gone, its air is no shelter from the cold (ADR 0288).
                    if held_under {
                        let mine = Arc::clone(&self.rules_by_seat[s]);
                        SwimMeters::chill(
                            &mut self.state.seats[s],
                            height,
                            &mine,
                            &self.rules,
                            pose_now,
                        );
                        if self.spent(seat, tick, events) {
                            exits.push(seat);
                        }
                        continue;
                    }

                    let player = &mut self.state.seats[s];
                    player.cold = SimMath::min(
                        player.cold
                            + (self.rules.cold_regen
                                * (1.0 - self.rules.soak_chill * player.soak)
                                * dt),
                        self.rules.cold_meter,
                    );
                    continue;
                }

                self.fall_in(seat, tick, events);
            }

            if self.state.seats[s].is_climbing() {
                movement
                    .borrow()
                    .climb(&mut self.state.seats[s], tick, events);
                continue;
            }

            movement
                .borrow()
                .come_to_rest(&mut self.state.seats[s], feet_before[s], pose_now);
            let left = movement.borrow().leaves_water(
                &mut self.state.seats[s],
                feet_before[s],
                pose_now,
                tick,
                events,
            );
            if left {
                continue;
            }

            let pos = self.state.seats[s].pos;
            let ground = here
                .borrow()
                .under(pos, self.rules.step_height, Surfaces::NONE);
            let mut depth = 0.0;
            if ground != Surfaces::NONE {
                depth = movement.borrow().sea_over(ground, pos, pose_now);
            }

            if ground != Surfaces::NONE
                && here.borrow().wet(pos, pose_now)
                && depth < self.rules.stand_depth
                && !movement.borrow().swept(&self.state.seats[s], depth)
            {
                movement
                    .borrow()
                    .stand(&mut self.state.seats[s], ground, tick, events);
                continue;
            }

            let mine = Arc::clone(&self.rules_by_seat[s]);
            movement
                .borrow()
                .start_climb(&mut self.state.seats[s], pose_now, &mine);
            if self.state.seats[s].is_climbing() {
                continue;
            }

            let height = movement.borrow().height_of(&self.state.seats[s]);
            SwimMeters::chill(
                &mut self.state.seats[s],
                height,
                &mine,
                &self.rules,
                pose_now,
            );
            if self.spent(seat, tick, events) {
                exits.push(seat);
            }
        }

        exits
    }

    /// Out once its cold or its breath is gone, unless a spare life fills them again.
    fn spent(&mut self, seat: i32, tick: i32, events: &mut Vec<SimEvent>) -> bool {
        let s = seat as usize;
        if self.state.seats[s].cold > 0.0 && self.state.seats[s].breath > 0.0 {
            return false;
        }

        let spare = self.spares_of(seat);
        if !spare.is_empty() {
            SwimMeters::refill(&mut self.state.seats[s], &self.rules);
            events.push(SimEvent::double_life_spent(tick, seat, spare[0]));
            self.state.seats[s].spend_bonus(spare[0]);
            self.rerule(seat);
            return false;
        }

        let cause = SwimMeters::cause(&self.state.seats[s]);
        self.out(seat, tick, events, cause);
        true
    }

    fn spares_of(&self, seat: i32) -> Vec<i32> {
        let mut found = Vec::new();
        if let Some(bonus_rules) = &self.config.bonus_rules {
            for &kind in &self.state.seats[seat as usize].bonuses {
                if bonus_rules.kinds[kind as usize].spare_meter {
                    found.push(kind);
                }
            }
        }

        found
    }

    /// Seconds of cold their spare meters add, by seat; empty without bonuses.
    fn spares(&self, seats: &[i32]) -> Vec<f64> {
        if self.config.bonus_rules.is_none() {
            return Vec::new();
        }

        let mut spares = vec![0.0; self.state.seats.len()];
        for &seat in seats {
            spares[seat as usize] = self.rules.cold_meter * self.spares_of(seat).len() as f64;
        }

        spares
    }

    fn swept(&self, seat: i32, pose_now: &Arc<ShipPose>) -> bool {
        let player = &self.state.seats[seat as usize];
        let here = self.here();
        if player.body != PlayerBody::Grounded || !here.borrow().wet(player.pos, pose_now) {
            return false;
        }

        let movement = self.movement.borrow();
        let depth = movement.sea_over(player.surface, player.pos, pose_now);
        movement.swept(player, depth)
    }

    fn fall_in(&mut self, seat: i32, tick: i32, events: &mut Vec<SimEvent>) {
        let player = &mut self.state.seats[seat as usize];
        player.body = PlayerBody::Swimming;
        player.surface = Surfaces::NONE;
        player.jumped = false;
        player.bracing = false;
        if player.is_hanging() {
            player.hang = 0;
            player.climb_left = 0;
        }

        Self::enter(player, PlayerAction::Idle);
        if tick - player.last_hit_at >= self.credit_window_ticks {
            player.forget_hit();
        }

        events.push(SimEvent::entered_water(tick, player.seat));
    }

    fn knock_back_in(&mut self, seat: i32, tick: i32, events: &mut Vec<SimEvent>) {
        let player = &mut self.state.seats[seat as usize];
        player.climb_left = 0;
        player.cold = SimMath::max(player.cold - self.rules.climb_penalty, 0.0);
        events.push(SimEvent::knocked_back_in(
            tick,
            player.seat,
            player.last_hit_by,
        ));
    }

    fn out(&mut self, seat: i32, tick: i32, events: &mut Vec<SimEvent>, cause: Cause) {
        let held = self.hands[seat as usize];
        if held != -1 {
            Self::lose_prop(&mut self.state.props[held as usize], tick, events);
            self.hold(seat, -1);
        }

        self.drop_all(seat, tick, events);
        self.rerule(seat);
        let player = &mut self.state.seats[seat as usize];
        player.body = PlayerBody::Out;
        player.out_tick = tick;
        player.out_cause = cause;
        player.vel = Vec3::ZERO;
        player.stagger_ticks = 0;
        player.hitstop = 0;
        player.held_vel = Vec3::ZERO;
        player.bracing = false;
        player.climb_left = 0;
        player.hang = 0;
        Self::enter(player, PlayerAction::Idle);
    }

    fn candidates(&self, live: &[i32], origins: &[Vec2]) -> Vec<shove_resolver::Candidate> {
        let around =
            self.movement
                .borrow_mut()
                .around(&self.state, live, origins, self.rules.shove_reach);
        around.iter().map(|&seat| self.candidate(seat)).collect()
    }

    fn candidate(&self, seat: i32) -> shove_resolver::Candidate {
        let player = &self.state.seats[seat as usize];
        shove_resolver::Candidate::new(
            player.seat,
            player.pos,
            self.rules.body_radius,
            self.movement.borrow().height_of(player),
        )
    }
}
