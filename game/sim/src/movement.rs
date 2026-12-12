//! How bodies move, one tick's steps as MatchSim calls them: walking, friction and gravity,
//! the move met by blockers, railings and other bodies, what each stands on, and swimming.
//! A tick moves bodies in the frame of whichever of her faces are floors (Faces), per piece.

use crate::body_headroom::BodyHeadroom;
use crate::body_hold::BodyHold;
use crate::body_water::BodyWater;
use crate::brawl_rules::BrawlRules;
use crate::currents::Currents;
use crate::faces::Faces;
use crate::faces::Up;
use crate::falls::Falls;
use crate::falls::Hit;
use crate::hang_holds::HangHolds;
use crate::hazards::{Blow, Hazards};
use crate::index_rules::IndexRules;
use crate::input_frame::InputFrame;
use crate::match_state::MatchState;
use crate::player_state::PlayerAction;
use crate::player_state::PlayerBody;
use crate::player_state::PlayerState;
use crate::rect2::Rect2;
use crate::seat_rules::SeatRules;
use crate::shared::Shared;
use crate::ship_pose::ShipPose;
use crate::sim_event::SimEvent;
use crate::sim_math::SimMath;
use crate::spatial_index::SpatialIndex;
use crate::surfaces::Contact;
use crate::surfaces::RailBody;
use crate::surfaces::Surfaces;
use crate::ticks::Ticks;
use crate::vec2::Vec2;
use crate::vec2i::Vec2i;
use crate::vec3::Vec3;
use std::sync::Arc;

/// The bodies one step of a move moves, by seat index into the match's, and where each (by
/// seat) had its feet and stood in the deck plane before the tick's move.
#[derive(Clone, Copy)]
struct Moving<'a> {
    live: &'a [usize],
    feet_before: &'a [f64],
    came_from: &'a [Vec2],
}

/// How bodies move, one tick's steps as MatchSim calls them: walking, friction and gravity,
/// the move met by blockers, railings and other bodies, what each stands on, and swimming.
/// A tick moves bodies in the frame of whichever of her faces are floors (Faces), per piece.
pub struct Movement {
    rules: Arc<BrawlRules>,
    hazards: Option<Shared<Hazards>>,
    faces: Shared<Faces>,
    grid: Arc<IndexRules>,
    /// The piece of her whose bodies it moves: 0, the whole ship, until she breaks.
    piece: i32,
    /// The Surfaces of the frame the tick stands in.
    surfaces: Shared<Surfaces>,
    /// The bodies of the piece on a grid of the frame the tick stands in (SpatialIndex), each numbered by its place in the list last put on it; and that frame.
    crowd: SpatialIndex,
    crowd_up: i32,
    climb_ticks: i32,
    stagger_ticks: i32,
    credit_window_ticks: i32,
    /// The currents of the piece (Currents), or null for none; the piece's own pose the tick stands under, and the frame it stands in (Face).
    currents: Option<Shared<Currents>>,
    piece_pose: Option<Arc<ShipPose>>,
    up: i32,
    /// Per seat, the current forces found where it was this tick, x/z in the tick's frame: none for a body out of the water, in the air, climbing or frozen.
    flowing: Vec<Vec2>,
    /// The pours and blasts of the piece (Falls), or null for none; the tick it stands at; and per seat, 1 where a pour knocked it off its feet this tick.
    falls: Option<Shared<Falls>>,
    tick: i32,
    knocked: Vec<u8>,
    /// Per seat, its rules as the tick's forces read them (SeatRules): what its pace adds to the
    /// speed that vaults it over a railing, and its slide tackle.
    seat_rules: Vec<Arc<SeatRules>>,
    /// Whether the bodies it moves are a ghost's (GhostWalk): set once, as it is made.
    pub ghost: bool,
}

impl Movement {
    /// How many times a tick's contacts are resolved, at most: one pass can leave a body pushed two
    /// ways inside a wall or through a gap narrower than itself; four settle a body wedged between
    /// two walls and another body. They stop as soon as nothing moves.
    pub const CONTACT_PASSES: i32 = 4;

    /// How far one pass of Bodies may push a body before the pairs taken from the grid at its start
    /// may miss one; past it the pass scans every pair left instead.
    pub const CROWD_DRIFT: f64 = 0.1;

    /// How far over its feet a body in the air steps (Blockers): nothing but a hair, so a deck it stood on — its height a 64-bit float, its feet a 32-bit one in the Godot game — is under it.
    pub const AIR_STEP: f64 = 0.001;

    /// A little more than a float32's relative step (2^-23): taken off a value, at least one float32 step down from it (Ceilings).
    pub const FLOAT32STEP: f64 = 1.2e-7;

    /// How many body radii the fastest body crosses in a tick before the tick is cut finer
    /// (ADR 0110): more than nothing in the brawl rules alone sends a body.
    pub const FAST_RADII: f64 = 2.0;

    /// How much of a body's radius one step of a fast tick moves it at most: under its radius
    /// less `body_give`, so a body pressed into the thinnest wall never passes its middle.
    pub const FINE_STEP: f64 = 0.25;

    /// C# defaults: piece = 0, currents = null, falls = null.
    pub fn new(
        rules: Arc<BrawlRules>,
        faces: Shared<Faces>,
        hazards: Option<Shared<Hazards>>,
        grid: Arc<IndexRules>,
        piece: i32,
        currents: Option<Shared<Currents>>,
        falls: Option<Shared<Falls>>,
    ) -> Self {
        let surfaces = faces.borrow_mut().surfaces(Up::Deck as i32, None);
        let crowd = Self::crowd_in(&faces, &grid, Up::Deck as i32);
        let climb_ticks = Ticks::from_seconds(rules.climb_time);
        let stagger_ticks = Ticks::from_seconds(rules.stagger);
        let credit_window_ticks = Ticks::from_seconds(rules.credit_window);
        Movement {
            rules,
            hazards,
            faces,
            grid,
            piece,
            surfaces,
            crowd,
            crowd_up: Up::Deck as i32,
            climb_ticks,
            stagger_ticks,
            credit_window_ticks,
            currents,
            piece_pose: None,
            up: Up::Deck as i32,
            flowing: Vec::new(),
            falls,
            tick: 0,
            knocked: Vec::new(),
            seat_rules: Vec::new(),
            ghost: false,
        }
    }

    /// Stands a state's match on the faces of its piece that are floors under a pose for a tick,
    /// every seat's points turned into the frame Faces finds up (a body standing as it turns loses
    /// its footing). Returns the pose as that frame reads it.
    pub fn face(
        &mut self,
        state: &mut MatchState,
        pose: &Arc<ShipPose>,
        tick: i32,
        events: &mut Vec<SimEvent>,
    ) -> Arc<ShipPose> {
        let was = state.up[self.piece as usize];
        let (up, framed, surfaces) = {
            let mut faces = self.faces.borrow_mut();
            let up = faces.up_at(pose, was);
            let framed = faces.framed(pose, up);
            let surfaces = faces.surfaces(up, Some(&framed));
            (up, framed, surfaces)
        };
        self.surfaces = surfaces;
        if up != Up::Deck as i32 {
            self.surfaces
                .borrow_mut()
                .honour(&framed, None, None, false);
        }

        if up != self.crowd_up {
            self.crowd = Self::crowd_in(&self.faces, &self.grid, up);
            self.crowd_up = up;
        }

        let turned = up != was;
        let middle = Faces::axis(was) * self.rules.body_height * 0.5;
        for player in state.seats.iter_mut() {
            if player.piece != self.piece {
                continue;
            }

            let reseated = turned && !player.is_out();
            if reseated {
                player.pos = player.pos + middle;
            }

            if up != Up::Deck as i32 {
                Faces::into(player, up);
            }

            if reseated {
                self.reseat(player, tick, events);
            }
        }

        state.up[self.piece as usize] = up;
        self.piece_pose = Some(pose.clone());
        self.up = up;
        self.tick = tick;
        framed
    }

    /// The points of every seat on its piece back from the tick's frame into the piece's space, as a snapshot keeps them.
    pub fn unface(&self, state: &mut MatchState) {
        let up = state.up[self.piece as usize];
        if up == Up::Deck as i32 {
            return;
        }

        for player in state.seats.iter_mut() {
            if player.piece == self.piece {
                Faces::out_of(player, up);
            }
        }
    }

    /// The Surfaces of the frame the tick stands in: what every rule of the tick asks.
    pub fn surfaces(&self) -> Shared<Surfaces> {
        self.surfaces.clone()
    }

    /// How tall a player is where it is now, in the frame the tick stands in (BrawlRules.HeightAt): crawl_height in a crawl space, body_height anywhere else.
    pub fn height_of(&self, player: &PlayerState) -> f64 {
        self.rules.height_at(&self.surfaces.borrow(), player.pos)
    }

    /// A grid for bodies over the layout of a frame, of the data's cells.
    fn crowd_in(faces: &Shared<Faces>, grid: &IndexRules, up: i32) -> SpatialIndex {
        let layout = faces.borrow_mut().layout(up);
        let bounds = SpatialIndex::bounds_of(&layout);
        SpatialIndex::new(
            bounds,
            grid.body_cell,
            Vec2::ZERO,
            f64::INFINITY,
            f64::INFINITY,
        )
    }

    /// The seats of `live` (indices into `state.seats`) whose circles a body at any of the points
    /// could reach across `reach`, in seat order, some a little farther: who a shove could land on.
    pub fn around(
        &mut self,
        state: &MatchState,
        live: &[i32],
        points: &[Vec2],
        reach: f64,
    ) -> Vec<i32> {
        self.gather(live.iter().map(|&seat| &state.seats[seat as usize]));
        let mut marked = vec![0u8; live.len()];
        let grow = Vec2::ONE * (self.rules.body_radius + reach + Self::CROWD_DRIFT);
        for &point in points {
            let near = self.crowd.near_shared(
                Rect2::new(point - grow, grow * 2.0),
                f64::NEG_INFINITY,
                f64::INFINITY,
            );
            for &index in near.iter() {
                marked[index as usize] = 1;
            }
        }

        let mut found = Vec::new();
        for (index, &seat) in live.iter().enumerate() {
            if marked[index] == 1 {
                found.push(seat);
            }
        }

        found
    }

    /// Puts bodies on the grid, each the square its circle fits in, numbered by its place in the list.
    fn gather<'a>(&mut self, bodies: impl Iterator<Item = &'a PlayerState>) {
        self.crowd.clear();
        let half = Vec2::ONE * self.rules.body_radius;
        for (index, body) in bodies.enumerate() {
            let at = Vec2::new(body.pos.x, body.pos.z);
            self.crowd.insert(
                index as i32,
                Rect2::new(at - half, half * 2.0),
                f64::NEG_INFINITY,
                f64::INFINITY,
            );
        }
    }

    /// A player in a frame new to it, its Pos the middle of its body: upright again about that middle, its feet on the highest face within half its height under it, or hanging that far under it. What it stood on is gone from under it, so a body standing comes down from there, and a climber lets go.
    fn reseat(&self, player: &mut PlayerState, tick: i32, events: &mut Vec<SimEvent>) {
        let middle = player.pos;
        player.pos = player
            .pos
            .with_y(player.pos.y - (self.rules.body_height * 0.5));
        {
            let surfaces = self.surfaces.borrow();
            let under = surfaces.landing(middle, Surfaces::NONE);
            if under != Surfaces::NONE {
                player.pos = player.pos.with_y(SimMath::max(
                    player.pos.y,
                    surfaces.height_at(under, middle),
                ));
            }
        }

        player.surface = Surfaces::NONE;
        player.climb_left = 0;
        player.hang = 0;
        if player.body == PlayerBody::Grounded {
            player.body = PlayerBody::Airborne;
            player.jumped = false;
            events.push(SimEvent::fell(tick, player.seat));
        }

        if player.body == PlayerBody::Airborne {
            player.fall_from = player.pos.y;
        }
    }

    /// Walking, friction and gravity as velocity, each body by its seat's rules: slopes past a
    /// stand limit, wading, currents and pours. A body in a hit-stop feels none of it. `live` are
    /// seats: indices into `state.seats`.
    pub fn forces(
        &mut self,
        state: &mut MatchState,
        live: &[i32],
        pose_now: &Arc<ShipPose>,
        rules_by_seat: &[Arc<SeatRules>],
    ) {
        let dt = Ticks::SECONDS_PER_TICK;
        let gravity = pose_now.ship_gravity(self.rules.gravity);
        let downhill = Vec2::new(gravity.x, gravity.z) * dt;
        let slope = pose_now.slope_deg();
        let holds = slope <= self.rules.brace_holds_to;
        self.seat_rules.clear();
        self.seat_rules.extend(rules_by_seat.iter().cloned());
        for &index in live {
            let player = &mut state.seats[index as usize];
            let seat = player.seat as usize;
            while seat >= self.flowing.len() {
                self.flowing.push(Vec2::ZERO);
                self.knocked.push(0);
            }

            self.flowing[seat] = Vec2::ZERO;
            self.knocked[seat] = 0;
            player.scrambling = false;
            if player.is_frozen() || player.is_hanging() {
                continue;
            }

            let pace = rules_by_seat[seat].pace;
            if player.body == PlayerBody::Airborne {
                // Held as Godot holds a falling body's speed: see Move.
                player.vel =
                    (player.vel + (gravity.held() * SimMath::round_to_single(dt)).held()).held();
                self.steer_in_air(player, pace);
                continue;
            }

            if player.body == PlayerBody::Swimming {
                self.swim(player, pose_now, pace);
                continue;
            }

            let poured = self.pour(player.pos);
            if let Some(hit) = &poured {
                if hit.force >= self.rules.pour_topple {
                    let down = Ticks::from_seconds(hit.drop * self.rules.fall_stagger_per_m);
                    player.stagger_ticks = SimMath::max_i32(player.stagger_ticks, down);
                    self.knocked[seat] = 1;
                }
            }

            let mine = &rules_by_seat[seat];
            let mut planar = Vec2::new(player.vel.x, player.vel.z);
            // Every pace of its own, and how fast it reaches and turns it, at its pace (Sprint).
            let mut wish = player.last_move.to_vec2() / InputFrame::AXIS_MAX as f64
                * self.rules.walk_speed
                * pace;
            if player.action == PlayerAction::Charge {
                wish = wish.limit_length(self.rules.charge_walk);
            } else if player.bracing {
                wish = Vec2::ZERO;
            }

            let mut push = Vec2::ZERO;
            let mut depth = 0.0;
            let wet = !self.ghost && self.surfaces.borrow().wet(player.pos, pose_now);
            if wet {
                depth = self.sea_over(player.surface, player.pos, pose_now);
                wish = wish.limit_length(self.wade_speed(depth) * pace);
                let flowing = self.current(player.pos);
                if depth > 0.0 && flowing != Vec2::ZERO {
                    self.flowing[seat] = flowing;
                    push = flowing
                        * SimMath::min(depth / self.rules.wade_depth, 1.0)
                        * self.rules.current_wade_share;
                }
            }

            if self.height_of(player) < self.rules.body_height {
                wish = wish.limit_length(self.rules.crawl_speed * pace);
            }

            wish = wish.limit_length(mine.walk_cap * pace);
            // A brace is rooted: the deck past the grip angle does not pull it. Standing in
            // water, a body grips less (BrawlRules.WetAngle). A ghost is never pulled: it
            // stands and walks on any slope as on a level deck.
            let grip = self.rules.wet_angle(mine.grip_angle_deg, depth);
            let pulled = !self.ghost && slope > grip && !(player.bracing && holds);
            if player.is_staggered() {
                // Knocked down under a pour, the water washes it out from under it, as it throws
                // a swimmer (Swim): never left lying in the cascade for as long as it falls.
                let mut washed = Vec2::ZERO;
                if self.knocked[seat] == 1 {
                    let poured = poured
                        .as_ref()
                        .expect("a body knocked down has a pour on it");
                    washed = poured.out * poured.speed * self.rules.current_wade_share;
                }

                planar = (planar + downhill).move_toward(washed, self.rules.stagger_friction * dt);
                player.stagger_ticks -= 1;
            } else if wish == Vec2::ZERO && pulled {
                planar =
                    (planar + downhill).move_toward(Vec2::ZERO, self.rules.slide_friction * dt);
            } else if slope > self.rules.wet_angle(mine.stand_limit_deg, depth) && pulled {
                let stand = self.rules.wet_angle(mine.stand_limit_deg, depth);
                match self.scramble_pace(player, slope, stand, depth) {
                    Some(climb) => {
                        let pressed = player.last_move.to_vec2() / InputFrame::AXIS_MAX as f64;
                        let toward =
                            wish.normalized() * (climb * SimMath::min(pressed.length(), 1.0));
                        planar = planar.move_toward(toward, self.rules.ground_accel * dt);
                        player.scrambling = true;
                    }
                    None => planar = self.slid(planar, wish, downhill, pace),
                }
            } else {
                if pulled {
                    planar = planar + downhill;
                }

                let rate = if wish != Vec2::ZERO {
                    self.rules.ground_accel * pace
                } else {
                    self.rules.ground_friction
                };
                planar = planar.move_toward(wish + push, rate * dt);
                // The shove is spent once the body moves as its own input says; until then
                // a slide that outlasts the stagger is still the shover's.
                if planar == wish + push {
                    player.forget_hit();
                }
            }

            player.vel = Vec3::new(planar.x, player.vel.y, planar.y);
        }
    }

    /// The pace a player holding Grab scrambles at on a face tilted `slope` past its stand limit
    /// `stand` (ADR 0106): scramble_pace_low there to scramble_pace_high at the brace's hold, both
    /// as wet as the floor; none past the hold, nor with no stamina.
    fn scramble_pace(
        &self,
        player: &PlayerState,
        slope: f64,
        stand: f64,
        depth: f64,
    ) -> Option<f64> {
        let hold = self.rules.wet_angle(self.rules.brace_holds_to, depth);
        if !self.rules.scramble_and_hang
            || (player.last_buttons & InputFrame::GRAB) == 0
            || player.exhausted
            || player.stamina <= 0.0
            || slope > hold
        {
            return None;
        }

        let steep = if hold > stand {
            SimMath::clamp((slope - stand) / (hold - stand), 0.0, 1.0)
        } else {
            1.0
        };
        Some(SimMath::lerp(
            self.rules.scramble_pace_low,
            self.rules.scramble_pace_high,
            steep,
        ))
    }

    /// A body's velocity on a floor in the band, slid on down downhill — this tick's pull — against slide_friction, and turned across the slope toward the share of wish that runs along it: it walks along the corner it slides into, never up away from it.
    fn slid(&self, planar: Vec2, wish: Vec2, downhill: Vec2, pace: f64) -> Vec2 {
        let dt = Ticks::SECONDS_PER_TICK;
        let down = downhill.normalized();
        let mut sliding = planar.dot(down);
        let mut across = planar - (down * sliding);
        let along = wish - (down * wish.dot(down));
        sliding = SimMath::move_toward(
            sliding + downhill.length(),
            0.0,
            self.rules.slide_friction * dt,
        );
        across = across.move_toward(along, self.rules.ground_accel * pace * dt);
        across + (down * sliding)
    }

    /// The speed a jump so high leaves the ground at, gravity pulling fall down the frame it rises in: the take-off whose apex, stepped tick by tick as Forces and Move step it, is that height — v² − g·dt·v − 2·g·h = 0.
    pub fn take_off(fall: f64, height: f64) -> f64 {
        let drop = fall * Ticks::SECONDS_PER_TICK;
        (drop + SimMath::sqrt((drop * drop) + (8.0 * fall * height))) * 0.5
    }

    /// Whether a player may leave the ground in a jump under a pose: on its feet, gravity pulling down the frame, and standing — a crawler never jumps.
    pub fn can_leap(&self, player: &PlayerState, pose_now: &Arc<ShipPose>) -> bool {
        player.body == PlayerBody::Grounded
            && pose_now.ship_gravity(self.rules.gravity).y < 0.0
            && self.height_of(player) >= self.rules.body_height
    }

    /// A player leaves the ground in a jump so high under a pose: the take-off speed up the frame whose apex is that height (TakeOff); along the world's up, gravity's own way back, it carries the share across the face that goes with it.
    pub fn leap(&self, player: &mut PlayerState, pose_now: &Arc<ShipPose>, height: f64) {
        let gravity = pose_now.ship_gravity(self.rules.gravity);
        let rise = Self::take_off(-gravity.y, height);
        player.vel = player.vel
            + Vec3::new(
                gravity.x * rise / gravity.y,
                0.0,
                gravity.z * rise / gravity.y,
            );
        player.vel = player.vel.with_y(rise);
        player.body = PlayerBody::Airborne;
        player.surface = Surfaces::NONE;
        player.fall_from = player.pos.y;
        player.jumped = true;
    }

    /// A jumper steers toward its input at air_control of ground_accel, and keeps its speed when it gives none; a fall, a vault or a jumper staggered by a shove flies where it was sent. Both at its pace.
    fn steer_in_air(&self, player: &mut PlayerState, pace: f64) {
        if !player.jumped || player.is_staggered() || player.last_move == Vec2i::ZERO {
            return;
        }

        let wish =
            player.last_move.to_vec2() / InputFrame::AXIS_MAX as f64 * self.rules.walk_speed * pace;
        let rate =
            self.rules.ground_accel * pace * self.rules.air_control * Ticks::SECONDS_PER_TICK;
        let planar = Vec2::new(player.vel.x, player.vel.z).move_toward(wish, rate);
        player.vel = Vec3::new(planar.x, player.vel.y, planar.y);
    }

    /// The seats of live that move as bodies do: all but the climbers and those hanging by a hold
    /// (indices into the state's seats).
    fn moving_seats(state: &MatchState, live: &[i32]) -> Vec<usize> {
        let mut moving = Vec::new();
        for &seat in live {
            let player = &state.seats[seat as usize];
            if !player.is_climbing() && !player.is_hanging() {
                moving.push(seat as usize);
            }
        }

        moving
    }

    /// Integration, then contacts (blockers, railings, bodies), pass after pass until nothing moves:
    /// a crowd may end pressed together, never inside a wall. Returns each seat's feet height
    /// before it moved (in a fast tick, before its last step: ADR 0110); `live_seats` are seats.
    pub fn move_(
        &mut self,
        state: &mut MatchState,
        live_seats: &[i32],
        pose_now: &Arc<ShipPose>,
        tick: i32,
        events: &mut Vec<SimEvent>,
    ) -> Vec<f64> {
        let live = Self::moving_seats(state, live_seats);
        let count = state.seats.len();
        let mut feet_before = vec![0.0; count];
        let mut came_from = vec![Vec2::ZERO; count];
        // A body crossing more than its radius in one move could pass a thin wall's middle and be
        // pushed out of its far side, so the move is cut into equal steps of at most the fastest
        // body's radius; at walking and single-shove speeds it is one step.
        let mut steps = 1;
        let mut fastest: f64 = 0.0;
        for &index in &live {
            let player = &state.seats[index];
            feet_before[player.seat as usize] = player.pos.y;
            came_from[player.seat as usize] = Vec2::new(player.pos.x, player.pos.z);
            let reach = Vec2::new(player.vel.x, player.vel.z).length() * Ticks::SECONDS_PER_TICK;
            steps = SimMath::max_i32(steps, SimMath::ceil_to_int(reach / self.rules.body_radius));
            let rising = SimMath::max(player.vel.y, 0.0) * Ticks::SECONDS_PER_TICK;
            fastest = SimMath::max(fastest, SimMath::max(reach, rising));
        }

        // Past FastRadii a tick along the deck or up, faster than the brawl rules alone send
        // anyone, a step is FineStep of a radius: it meets walls at its own feet, stops a head and
        // lands as a tick does. A fall of any speed lands from where it was (Ground).
        let radius = self.rules.body_radius;
        let fine = fastest > radius * Self::FAST_RADII;
        if fine {
            steps = SimMath::ceil_to_int(fastest / (radius * Self::FINE_STEP));
        }

        let live_seats: Vec<i32> = if fine {
            live.iter().map(|&seat| seat as i32).collect()
        } else {
            Vec::new()
        };
        let dt = Ticks::SECONDS_PER_TICK / steps as f64;
        // Where each body last met no blocker, and no railing: nothing that holds a body
        // moves while bodies do, and a railing only breaks, so a body still there meets
        // nothing again and is not asked. By seat: C#'s dictionaries keyed by seat.
        let mut clear_of_blockers: Vec<Option<Vec3>> = vec![None; count];
        let mut clear_of_railings: Vec<Option<Vec3>> = vec![None; count];
        let mut stepped_from = vec![Vec3::ZERO; live.len()];
        for _ in 0..steps {
            for (index, &seat) in live.iter().enumerate() {
                let player = &mut state.seats[seat];
                stepped_from[index] = player.pos;
                if fine {
                    feet_before[player.seat as usize] = player.pos.y;
                }

                if player.body == PlayerBody::Airborne || player.body == PlayerBody::Swimming {
                    // A body in the air, or swimming, moves in Godot's 32-bit vectors (`held`): a fall ending
                    // level with a deck lands on the tick the floats say (MatchSimGoldens, the swimming tests).
                    player.pos =
                        (player.pos + (player.vel * SimMath::round_to_single(dt)).held()).held();
                } else {
                    player.pos = player.pos + (player.vel * dt);
                }
            }

            for contact_pass in 0..Self::CONTACT_PASSES {
                let moving = Moving {
                    live: &live,
                    feet_before: &feet_before,
                    came_from: &came_from,
                };
                let mut held =
                    self.blockers(state, &moving, pose_now, tick, &mut clear_of_blockers);
                held = self.railings(
                    state,
                    &moving,
                    pose_now,
                    tick,
                    events,
                    &mut clear_of_railings,
                ) || held;
                if contact_pass == Self::CONTACT_PASSES - 1 {
                    break;
                }

                if !self.bodies(&mut state.seats, &live, tick, events) && !held {
                    break;
                }
            }

            for (index, &seat) in live.iter().enumerate() {
                let player = &mut state.seats[seat];
                if !Self::still_at(&clear_of_blockers, player)
                    || !Self::still_at(&clear_of_railings, player)
                {
                    self.unsqueeze(
                        player,
                        stepped_from[index],
                        &feet_before,
                        pose_now,
                        &came_from,
                    );
                }
            }

            if fine {
                self.ceilings(&mut state.seats, &live, &feet_before);
                self.ground(state, &live_seats, tick, events, &feet_before);
            }
        }

        self.ceilings(&mut state.seats, &live, &feet_before);
        feet_before
    }

    /// Whether a player still stands where clear last found it held by nothing.
    fn still_at(clear: &[Option<Vec3>], player: &PlayerState) -> bool {
        clear[player.seat as usize] == Some(player.pos)
    }

    /// A player squeezed where its step's contacts left it (into less room than its width by more
    /// than `body_give`) goes back to where its step began and stops; unless it began squeezed too.
    fn unsqueeze(
        &self,
        player: &mut PlayerState,
        from: Vec3,
        feet_before: &[f64],
        pose_now: &Arc<ShipPose>,
        came_from: &[Vec2],
    ) {
        if !self.squeezed(player, player.pos, feet_before, pose_now, came_from) {
            return;
        }

        if self.squeezed(player, from, feet_before, pose_now, came_from) {
            return;
        }

        player.pos = Vec3::new(from.x, player.pos.y, from.z);
        player.vel = Vec3::new(0.0, player.vel.y, 0.0);
    }

    /// Whether a player with its centre at a point is squeezed: blockers and railings (but one it
    /// vaults) leave it less room than its width by more than `body_give`.
    fn squeezed(
        &self,
        player: &PlayerState,
        at: Vec3,
        feet_before: &[f64],
        pose_now: &Arc<ShipPose>,
        came_from: &[Vec2],
    ) -> bool {
        let feet = Vec3::new(at.x, feet_before[player.seat as usize], at.z);
        let mut pressing = self.held_by(player, feet, pose_now);
        let planar = Vec2::new(player.vel.x, player.vel.z);
        let vault = self.vault_of(player.seat);
        for contact in self.railed_by(player, at, came_from[player.seat as usize]) {
            if -planar.dot(contact.normal) < vault {
                pressing.push(contact);
            }
        }

        for first in 0..pressing.len() {
            let depth = pressing[first].depth;
            if depth > self.rules.body_give {
                return true;
            }

            for other in &pressing[first + 1..] {
                if other.normal.dot(pressing[first].normal) < 0.0
                    && depth + other.depth > self.rules.body_give
                {
                    return true;
                }
            }
        }

        false
    }

    /// A rising body stops with its head against the lowest underside over it, looked for from
    /// where its feet stood before the move. Feet that round up into the underside, as Godot's
    /// float32 can, go down a float32 step until the head is clear (MatchSimGoldens).
    fn ceilings(&self, seats: &mut [PlayerState], live: &[usize], feet_before: &[f64]) {
        for &seat in live {
            let player = &mut seats[seat];
            if player.body != PlayerBody::Airborne || player.vel.y <= 0.0 {
                continue;
            }

            let feet = Vec3::new(
                player.pos.x,
                feet_before[player.seat as usize],
                player.pos.z,
            );
            let ceiling = self.surfaces.borrow().ceiling(feet, self.rules.step_height);
            let highest = ceiling - self.height_of(player);
            if player.pos.y > highest {
                player.pos = player.pos.with_y(highest).held();
                while player.pos.y > highest {
                    player.pos = player
                        .pos
                        .with_y(
                            player.pos.y
                                - (SimMath::max(SimMath::abs(highest), 1.0) * Self::FLOAT32STEP),
                        )
                        .held();
                }

                player.vel = player.vel.with_y(0.0);
            }
        }
    }

    /// Whatever stops a body (blocker, wall, deck edge too high to step onto) pushes it back out in
    /// the deck plane, met at the feet's height before this tick's move. Crates hold like walls
    /// unless slammed into or giving way. True when it moved anyone.
    fn blockers(
        &self,
        state: &mut MatchState,
        moving: &Moving<'_>,
        pose_now: &Arc<ShipPose>,
        tick: i32,
        clear: &mut [Option<Vec3>],
    ) -> bool {
        let Moving {
            live, feet_before, ..
        } = *moving;
        let mut moved = false;
        for &seat in live {
            if Self::still_at(clear, &state.seats[seat]) {
                continue;
            }

            let contacts = {
                let player = &state.seats[seat];
                let feet = Vec3::new(
                    player.pos.x,
                    feet_before[player.seat as usize],
                    player.pos.z,
                );
                let contacts = self.held_by(player, feet, pose_now);
                if contacts.is_empty() {
                    clear[player.seat as usize] = Some(player.pos);
                }

                contacts
            };
            for contact in &contacts {
                if contact.prop != -1 && !self.ghost && self.slams(state, seat, contact, tick) {
                    let player = &mut state.seats[seat];
                    player.pos = player.pos
                        + (Vec3::new(contact.normal.x, 0.0, contact.normal.y) * contact.depth);
                } else if contact.prop == -1 || self.ghost || !self.gives(state, seat, contact) {
                    Self::hold(&mut state.seats[seat], contact);
                }

                moved = true;
            }
        }

        moved
    }

    /// Hazards.Slams for the player at a seat of the state.
    fn slams(&self, state: &mut MatchState, seat: usize, contact: &Contact, tick: i32) -> bool {
        self.hazards
            .as_ref()
            .expect("a match's Movement has hazards")
            .borrow()
            .slams(state, seat as i32, contact, tick)
    }

    /// Hazards.Gives for the player at a seat of the state.
    fn gives(&self, state: &mut MatchState, seat: usize, contact: &Contact) -> bool {
        self.hazards
            .as_ref()
            .expect("a match's Movement has hazards")
            .borrow()
            .gives(state, seat as i32, contact)
    }

    /// What holds back a player with its feet at a point — its height before this tick's move — as Blockers meets it.
    fn held_by(&self, player: &PlayerState, feet: Vec3, pose_now: &Arc<ShipPose>) -> Vec<Contact> {
        let mut surfaces = self.surfaces.borrow_mut();
        let mut swim_step = 0.0;
        if player.body == PlayerBody::Swimming {
            let sea = BodyWater::height(&surfaces, &self.rules, pose_now, feet);
            swim_step = self.swim_step(&mut surfaces, feet, sea);
        }

        BodyHold::contacts(&surfaces, &self.rules, player, feet, swim_step)
    }

    /// A railing stops a grounded body crossing it slower than `vault_speed` and tips one at or over
    /// it into the air, damaging the span; it holds a body on the side it came from. A vaulter is
    /// never pulled back. True when it moved anyone.
    fn railings(
        &self,
        state: &mut MatchState,
        moving: &Moving<'_>,
        pose_now: &Arc<ShipPose>,
        tick: i32,
        events: &mut Vec<SimEvent>,
        clear: &mut [Option<Vec3>],
    ) -> bool {
        let Moving {
            live, came_from, ..
        } = *moving;
        let mut moved = false;
        for &seat in live {
            if Self::still_at(clear, &state.seats[seat]) {
                continue;
            }

            let (airborne, contacts) = {
                let player = &state.seats[seat];
                let airborne = player.body == PlayerBody::Airborne;
                let contacts = self.railed_by(player, player.pos, came_from[player.seat as usize]);
                if contacts.is_empty() {
                    clear[player.seat as usize] = Some(player.pos);
                }

                (airborne, contacts)
            };
            let vault = self.vault_of(state.seats[seat].seat);
            for contact in &contacts {
                let player = &mut state.seats[seat];
                let planar = Vec2::new(player.vel.x, player.vel.z);
                let into = -planar.dot(contact.normal);
                if into >= vault && !self.ghost {
                    if airborne {
                        continue;
                    }

                    player.body = PlayerBody::Airborne;
                    player.surface = Surfaces::NONE;
                    player.fall_from = player.pos.y;
                    player.vel = player.vel.with_y(self.rules.vault_lift);
                    events.push(SimEvent::vaulted(tick, player.seat));
                    let by = player.seat;
                    {
                        let mut hazards = self
                            .hazards
                            .as_ref()
                            .expect("a match's Movement has hazards")
                            .borrow_mut();
                        let rail = hazards.rail(contact.railing);
                        let blow = Blow {
                            railing: rail,
                            amount: self.rules.vault_damage,
                            by,
                            by_crate: -1,
                        };
                        hazards.damage(state, blow, pose_now, tick, events);
                    }
                    // In the air it meets other railings than on its feet: where it stood clear
                    // before is no answer for it now.
                    clear[by as usize] = None;
                    break;
                }

                Self::hold(player, contact);
                moved = true;
            }
        }

        moved
    }

    /// The speed into a railing that tips a seat over it: the brawl rules' vault_speed raised by
    /// what its pace adds to a walk (SeatRules.vault_speed), so its own run never vaults it.
    fn vault_of(&self, seat: i32) -> f64 {
        self.seat_rules
            .get(seat as usize)
            .map_or(self.rules.vault_speed, |mine| mine.vault_speed)
    }

    /// The railings that hold back a player with its centre at a point, come from cameFrom (x/z) this tick, as Railings meets them: none for a swimmer.
    fn railed_by(&self, player: &PlayerState, at: Vec3, came_from: Vec2) -> Vec<Contact> {
        if player.body == PlayerBody::Airborne {
            let height = self.height_of(player);
            return self.surfaces.borrow().airborne_rail_contacts(
                at,
                came_from,
                self.rules.body_radius,
                height,
                self.rules.railing_height,
                None,
            );
        }

        if player.body == PlayerBody::Grounded {
            return self.surfaces.borrow().rail_contacts(
                &RailBody {
                    ship_point: at,
                    radius: self.rules.body_radius,
                    surface: player.surface,
                    step: self.rules.step_height,
                    railing_height: self.rules.railing_height,
                },
                Some(came_from),
                None,
            );
        }

        Vec::new()
    }

    /// Bodies whose heights overlap push each other apart, pair by pair in seat order, each moving half the overlap, and part as they meet (Part): the pairs the grid finds near enough (Pairs), and every pair left once a body has been pushed CrowdDrift. True when it moved anyone.
    fn bodies(
        &mut self,
        seats: &mut [PlayerState],
        live: &[usize],
        tick: i32,
        events: &mut Vec<SimEvent>,
    ) -> bool {
        let mut moved = false;
        let pairs = self.pairs(seats, live);
        let mut pushed = vec![0.0; live.len()];
        for at in (0..pairs.len()).step_by(2) {
            let first = pairs[at];
            let second = pairs[at + 1];
            let push = self.push_apart(seats, live[first], live[second], tick, events);
            if push == 0.0 {
                continue;
            }

            moved = true;
            pushed[first] += push;
            pushed[second] += push;
            if pushed[first] >= Self::CROWD_DRIFT || pushed[second] >= Self::CROWD_DRIFT {
                for a in first..live.len() {
                    let start = if a == first { second + 1 } else { a + 1 };
                    for b in start..live.len() {
                        self.push_apart(seats, live[a], live[b], tick, events);
                    }
                }

                return true;
            }
        }

        moved
    }

    /// Every pair of live whose squares, one grown by four drifts, share a cell of the grid, as (first, second) by place in the list, first before second, in seat order.
    fn pairs(&mut self, seats: &[PlayerState], live: &[usize]) -> Vec<usize> {
        self.gather(live.iter().map(|&seat| &seats[seat]));
        let mut pairs = Vec::new();
        let grow = Vec2::ONE * (self.rules.body_radius + (Self::CROWD_DRIFT * 4.0));
        for (first, &seat) in live.iter().enumerate() {
            let at = Vec2::new(seats[seat].pos.x, seats[seat].pos.z);
            let near = self.crowd.near_shared(
                Rect2::new(at - grow, grow * 2.0),
                f64::NEG_INFINITY,
                f64::INFINITY,
            );
            for &second in near.iter() {
                if second as usize > first {
                    pairs.push(first);
                    pairs.push(second as usize);
                }
            }
        }

        pairs
    }

    /// Pushes two bodies apart, each half the overlap, when their heights overlap — the higher one's feet under the lower one's head, a crawler's as low as it is — and their circles do, and parts them (Part); how far each moved, or 0.
    fn push_apart(
        &self,
        seats: &mut [PlayerState],
        a: usize,
        b: usize,
        tick: i32,
        events: &mut Vec<SimEvent>,
    ) -> f64 {
        let reach = self.rules.body_radius * 2.0;
        let a_pos = seats[a].pos;
        let b_pos = seats[b].pos;
        let apart = SimMath::abs(a_pos.y - b_pos.y);
        if apart >= self.rules.body_height {
            return 0.0;
        }

        let offset = Vec2::new(b_pos.x - a_pos.x, b_pos.z - a_pos.z);
        let distance = offset.length();
        if distance >= reach {
            return 0.0;
        }

        if apart > 0.0
            && apart
                >= self.height_of(if a_pos.y <= b_pos.y {
                    &seats[a]
                } else {
                    &seats[b]
                })
        {
            return 0.0;
        }

        let normal = if distance > 0.0 {
            offset / distance
        } else {
            Vec2::RIGHT
        };
        let push = normal * ((reach - distance) * 0.5);
        let (first, second) = Self::pair_mut(seats, a, b);
        first.pos = first.pos - Vec3::new(push.x, 0.0, push.y);
        second.pos = second.pos + Vec3::new(push.x, 0.0, push.y);
        self.part(first, second, normal, tick, events);
        (reach - distance) * 0.5
    }

    /// Two distinct seats of a list, both to change.
    fn pair_mut(
        seats: &mut [PlayerState],
        a: usize,
        b: usize,
    ) -> (&mut PlayerState, &mut PlayerState) {
        assert!(a != b, "a body is never pushed apart from itself");
        if a < b {
            let (low, high) = seats.split_at_mut(b);
            (&mut low[a], &mut high[0])
        } else {
            let (low, high) = seats.split_at_mut(a);
            (&mut high[0], &mut low[b])
        }
    }

    /// Two bodies touching along a normal part as bodies of one mass do, with `body_restitution`.
    /// A staggered one meeting a standing one at `body_impact_speed` or more bowls it over; a body
    /// in a hit-stop parts with nobody until the stop ends.
    fn part(
        &self,
        a: &mut PlayerState,
        b: &mut PlayerState,
        normal: Vec2,
        tick: i32,
        events: &mut Vec<SimEvent>,
    ) {
        if a.is_frozen() || b.is_frozen() {
            return;
        }

        let toward = Vec2::new(a.vel.x, a.vel.z).dot(normal);
        let back = -Vec2::new(b.vel.x, b.vel.z).dot(normal);
        let meeting = toward + back;
        if meeting <= 0.0 {
            return;
        }

        let handed = normal * (meeting * (1.0 + self.rules.body_restitution) * 0.5);
        a.vel = a.vel - Vec3::new(handed.x, 0.0, handed.y);
        b.vel = b.vel + Vec3::new(handed.x, 0.0, handed.y);
        if self.tackle(a, b, normal, toward, tick, events)
            || self.tackle(b, a, -normal, back, tick, events)
        {
            return;
        }

        if meeting < self.rules.body_impact_speed || a.is_staggered() == b.is_staggered() {
            return;
        }

        if a.is_staggered() && toward >= self.rules.body_impact_speed {
            self.bowl(b, a, normal, tick, events);
        } else if b.is_staggered() && back >= self.rules.body_impact_speed {
            self.bowl(a, b, -normal, tick, events);
        }
    }

    /// A seat off the water running or sliding into another at its tackle speed or more (Slide
    /// tackle, ADR 0109): the other, unless braced against it, knocked over and sent on along it at
    /// the tackler's share of that speed, the tackler's credit. True when so.
    fn tackle(
        &self,
        by: &PlayerState,
        pin: &mut PlayerState,
        along: Vec2,
        speed: f64,
        tick: i32,
        events: &mut Vec<SimEvent>,
    ) -> bool {
        let Some(mine) = self.seat_rules.get(by.seat as usize) else {
            return false;
        };
        if !mine.tackles()
            || speed < mine.tackle_from
            || by.is_staggered()
            || by.body == PlayerBody::Swimming
            || pin.braced_against(along, self.rules.brace_arc_deg)
        {
            return false;
        }

        let sent = along * (speed * mine.tackle_share);
        pin.vel = pin.vel + Vec3::new(sent.x, 0.0, sent.y);
        pin.stagger_ticks = SimMath::max_i32(pin.stagger_ticks, self.stagger_ticks);
        pin.bracing = false;
        pin.last_hit_by = by.seat;
        pin.last_hit_crate = -1;
        pin.last_hit_at = tick;
        events.push(SimEvent::tackled(tick, pin.seat, by.seat));
        true
    }

    /// A pin bowled over by a body, which ran into it along a direction: staggered as by a shove — unless it braces against it, a front brace rooting it — and the shove or the crate that sent that body, within credit_window, is what put it there — never the pin's own.
    fn bowl(
        &self,
        pin: &mut PlayerState,
        by: &PlayerState,
        along: Vec2,
        tick: i32,
        events: &mut Vec<SimEvent>,
    ) {
        if pin.braced_against(along, self.rules.brace_arc_deg) {
            return;
        }

        pin.stagger_ticks = SimMath::max_i32(pin.stagger_ticks, self.stagger_ticks);
        pin.bracing = false;
        events.push(SimEvent::bowled(tick, pin.seat, by.seat));
        if tick - by.last_hit_at >= self.credit_window_ticks || by.last_hit_by == pin.seat {
            return;
        }

        if by.last_hit_by == -1 && by.last_hit_crate == -1 {
            return;
        }

        pin.last_hit_by = by.last_hit_by;
        pin.last_hit_crate = by.last_hit_crate;
        pin.last_hit_at = tick;
    }

    /// Moves a player out of a contact in the deck plane and takes the velocity into it.
    fn hold(player: &mut PlayerState, contact: &Contact) {
        // Held as Godot's Vector3 holds it: the point moved out of a wall stands just touching
        // it, and where that is a deck's seam the float's last digit says which deck is under it.
        player.pos = (player.pos
            + (Vec3::new(contact.normal.x, 0.0, contact.normal.y) * contact.depth))
            .held();
        let mut planar = Vec2::new(player.vel.x, player.vel.z);
        let into = -planar.dot(contact.normal);
        if into > 0.0 {
            planar = planar + (contact.normal * into);
            player.vel = Vec3::new(planar.x, player.vel.y, planar.y);
        }
    }

    /// What each body stands on: a grounded body follows its surface within `step_height`, a
    /// falling one lands staggered by the drop. A swimmer's height is the water's. `live` are seats.
    pub fn ground(
        &self,
        state: &mut MatchState,
        live: &[i32],
        tick: i32,
        events: &mut Vec<SimEvent>,
        feet_before: &[f64],
    ) {
        let surfaces = self.surfaces.borrow();
        for &index in live {
            let player = &mut state.seats[index as usize];
            if player.body == PlayerBody::Swimming || player.is_hanging() {
                continue;
            }

            if player.body == PlayerBody::Grounded {
                let surface = surfaces.under(player.pos, self.rules.step_height, Surfaces::NONE);
                player.surface = surface;
                if surface == Surfaces::NONE {
                    player.body = PlayerBody::Airborne;
                    player.fall_from = player.pos.y;
                    events.push(SimEvent::fell(tick, player.seat));
                    continue;
                }

                // Held as a Godot Vector3 holds it: a body standing on a deck 2.6 m down
                // stands at the 32-bit float nearest it, as where it was put, and never
                // moves by standing (test_surfaces: three bodies one over another).
                player.pos = player
                    .pos
                    .with_y(surfaces.height_at(surface, player.pos))
                    .held();
                continue;
            }

            if !player.jumped {
                player.fall_from = SimMath::max(player.fall_from, player.pos.y);
            }

            if player.vel.y > 0.0 {
                continue;
            }

            let below = surfaces.landing(
                Vec3::new(
                    player.pos.x,
                    feet_before[player.seat as usize],
                    player.pos.z,
                ),
                Surfaces::NONE,
            );
            if below == Surfaces::NONE {
                continue;
            }

            let ground = surfaces.height_at(below, player.pos);
            if player.pos.y > ground {
                continue;
            }

            let drop = SimMath::max(player.fall_from - ground, 0.0);
            let stagger = Ticks::from_seconds(drop * self.rules.fall_stagger_per_m);
            player.body = PlayerBody::Grounded;
            player.jumped = false;
            player.surface = below;
            player.pos = player.pos.with_y(ground);
            player.vel = player.vel.with_y(0.0);
            player.stagger_ticks = SimMath::max_i32(player.stagger_ticks, stagger);
            events.push(SimEvent::landed(tick, player.seat, below, stagger));
        }
    }

    /// A swimmer moves at `swim_speed` relative to the water, carried by currents, pours and air
    /// going free, and drifts while staggered. A body falling in is slowed within `dunk_depth` and
    /// floats back to rest; a climber hangs where its climb has it.
    fn swim(&mut self, player: &mut PlayerState, pose_now: &Arc<ShipPose>, pace: f64) {
        if player.is_climbing() {
            return;
        }

        let dt = Ticks::SECONDS_PER_TICK;
        let mut planar = Vec2::new(player.vel.x, player.vel.z);
        let wet = BodyWater::wet(&self.surfaces.borrow(), &self.rules, pose_now, player.pos);
        let mut flowing = if wet {
            self.current(player.pos)
        } else {
            Vec2::ZERO
        };
        self.flowing[player.seat as usize] = flowing;
        let mut dive = 0.0;
        let mut blast = Vec3::ZERO;
        if wet && self.falls.is_some() {
            if let Some(poured) = self.pour(player.pos) {
                flowing = flowing + (poured.out * poured.speed * self.rules.current_wade_share);
                dive = SimMath::sqrt(2.0 * self.rules.gravity * poured.drop);
            }

            blast = self.blast(player.pos);
            flowing = flowing + Vec2::new(blast.x, blast.z);
        }

        if player.is_staggered() {
            planar = planar.move_toward(flowing, self.rules.stagger_friction * dt);
            player.stagger_ticks -= 1;
        } else {
            let wish = player.last_move.to_vec2() / InputFrame::AXIS_MAX as f64
                * self.rules.swim_speed
                * pace;
            planar = planar.move_toward(wish + flowing, self.rules.ground_accel * pace * dt);
        }

        let mut rise = if dive <= 0.0 {
            player.vel.y
        } else {
            SimMath::min(player.vel.y, -dive)
        };
        if wet {
            let heading = Self::heading(player);
            let rest = self.rest_at(
                &mut self.surfaces.borrow_mut(),
                player.pos,
                player.pos.y,
                pose_now,
                heading,
            );
            let toward = SimMath::sign(rest - player.pos.y);
            rise = SimMath::max(
                rise,
                -SimMath::sqrt(2.0 * self.rules.dunk_drag * self.rules.dunk_depth),
            );
            rise = SimMath::move_toward(
                rise,
                toward * self.rules.float_speed,
                self.rules.dunk_drag * dt,
            );
            if blast.y > 0.0 {
                rise = SimMath::max(rise, blast.y);
            }
        } else {
            rise -= self.rules.gravity * dt;
        }

        // Held as Godot holds a swimmer's speed: see Move.
        player.vel = Vec3::new(planar.x, rise, planar.y).held();
    }

    /// Where a swimmer's feet rest at a point's x/z, coming from feetBefore's height and swimming a heading: swim_depth under the water it is in — its cell's, so it surfaces in a pocket — or a crawler's, in a crawl space (BrawlRules.SwimDepthOf); or on the bottom there when that is higher.
    fn rest_at(
        &self,
        surfaces: &mut Surfaces,
        feet: Vec3,
        feet_before: f64,
        pose_now: &Arc<ShipPose>,
        heading: Vec2,
    ) -> f64 {
        let sea = BodyWater::height(surfaces, &self.rules, pose_now, feet);
        let bottom = self.bottom(surfaces, feet, feet_before, sea);
        let height = self.rules.height_at(surfaces, feet);
        let rest = SimMath::max(sea - self.rules.swim_depth_of_height(height), bottom);
        let from = Vec3::new(feet.x, feet_before, feet.z);
        SimMath::min(
            rest,
            BodyHeadroom::swimming(surfaces, &self.rules, from, heading, sea, bottom, height),
        )
    }

    /// The way a swimmer presses, x/z, a unit vector — none while it presses none or is staggered.
    fn heading(player: &PlayerState) -> Vec2 {
        if player.is_staggered() {
            return Vec2::ZERO;
        }

        player.last_move.to_vec2().normalized()
    }

    /// The height of the sea's bottom under a swimmer: the surface it would come down on, within a
    /// swimmer's step, when that is under the sea; minus infinity otherwise.
    fn bottom(&self, surfaces: &mut Surfaces, feet: Vec3, feet_before: f64, sea: f64) -> f64 {
        let mut from = Vec3::new(feet.x, SimMath::max(feet.y, feet_before), feet.z);
        from = from.with_y(from.y + self.swim_step(surfaces, from, sea));
        let bottom = surfaces.landing(from, Surfaces::NONE);
        if bottom == Surfaces::NONE {
            return f64::NEG_INFINITY;
        }

        let height = surfaces.height_at(bottom, feet);
        if height < sea {
            height
        } else {
            f64::NEG_INFINITY
        }
    }

    /// How far up a swimmer steps: as high as `stand_depth` under the sea, never so high its head
    /// meets a deck over it, and `step_height` at the least.
    fn swim_step(&self, surfaces: &mut Surfaces, feet: Vec3, sea: f64) -> f64 {
        let height = self.rules.height_at(surfaces, feet);
        let clearance = height - self.rules.step_height;
        let overhead = surfaces.ceiling(feet, clearance) - height;
        SimMath::max(
            self.rules.step_height,
            SimMath::min(sea - self.rules.stand_depth, overhead) - feet.y,
        )
    }

    /// Whether a player, not swimming, is in the sea: in the air, its feet under it over a bottom wade_depth deep or more — it lands on a shallower one; on a surface, wade_depth under it or more.
    pub fn in_the_sea(&self, player: &PlayerState, pose_now: &Arc<ShipPose>) -> bool {
        if player.body == PlayerBody::Airborne {
            let mut surfaces = self.surfaces.borrow_mut();
            let sea = BodyWater::height(&surfaces, &self.rules, pose_now, player.pos);
            let depth = sea - self.bottom(&mut surfaces, player.pos, player.pos.y, sea);
            return BodyWater::wet(&surfaces, &self.rules, pose_now, player.pos)
                && depth >= self.rules.wade_depth;
        }

        self.sea_over(player.surface, player.pos, pose_now) >= self.rules.wade_depth
    }

    /// How deep the sea stands over a surface under a point's x/z.
    pub fn sea_over(&self, surface: i32, feet: Vec3, pose_now: &Arc<ShipPose>) -> f64 {
        pose_now.water_height(feet) - self.surfaces.borrow().height_at(surface, feet)
    }

    /// The fastest a body wades in water so deep over its surface: wade_speed in a film of water, easing to wade_speed_deep as the water deepens to wade_depth.
    fn wade_speed(&self, depth: f64) -> f64 {
        let deep = SimMath::clamp(depth / self.rules.wade_depth, 0.0, 1.0);
        SimMath::lerp(self.rules.wade_speed, self.rules.wade_speed_deep, deep)
    }

    /// The current at a player's point under the piece's pose (Currents), x/z in the tick's frame: none without currents.
    fn current(&self, pos: Vec3) -> Vec2 {
        let (Some(currents), Some(piece_pose)) = (&self.currents, &self.piece_pose) else {
            return Vec2::ZERO;
        };
        let mut currents = currents.borrow_mut();
        if self.up == Up::Deck as i32 {
            return currents.at(piece_pose, pos);
        }

        let flowing = currents.at(piece_pose, Faces::to_ship(self.up) * pos);
        let turned = Faces::to_frame(self.up) * Vec3::new(flowing.x, 0.0, flowing.y);
        Vec2::new(turned.x, turned.z)
    }

    /// Whether a player in water so deep is swept off its feet: depth times the current's speed
    /// reaches `topple_hv`, or a pour knocked it down in `stand_depth` or more.
    pub fn swept(&self, player: &PlayerState, depth: f64) -> bool {
        let seat = player.seat as usize;
        if depth <= 0.0 || seat >= self.flowing.len() {
            return false;
        }

        if self.knocked[seat] == 1 && depth >= self.rules.stand_depth {
            return true;
        }

        depth * self.flowing[seat].length() >= self.rules.topple_hv
    }

    /// The pour landing on a player's point under the piece's pose (Falls.PourOn), its way out of the footprint in the tick's frame; null for none.
    fn pour(&self, pos: Vec3) -> Option<Hit> {
        let (Some(falls), Some(piece_pose)) = (&self.falls, &self.piece_pose) else {
            return None;
        };
        let mut falls = falls.borrow_mut();
        if self.up == Up::Deck as i32 {
            return falls.pour_on(piece_pose, pos);
        }

        let mut hit = falls.pour_on(piece_pose, Faces::to_ship(self.up) * pos);
        if let Some(hit) = hit.as_mut() {
            let turned = Faces::to_frame(self.up) * Vec3::new(hit.out.x, 0.0, hit.out.y);
            hit.out = Vec2::new(turned.x, turned.z);
        }

        hit
    }

    /// The air going free's push on a player's point under the piece's pose (Falls.BlastOn), in the tick's frame.
    fn blast(&self, pos: Vec3) -> Vec3 {
        let (Some(falls), Some(piece_pose)) = (&self.falls, &self.piece_pose) else {
            return Vec3::ZERO;
        };
        let mut falls = falls.borrow_mut();
        if self.up == Up::Deck as i32 {
            return falls.blast_on(piece_pose, self.tick, pos);
        }

        let push = falls.blast_on(piece_pose, self.tick, Faces::to_ship(self.up) * pos);
        Faces::to_frame(self.up) * push
    }

    /// After the move: on the bottom if it went under it, at rest if it rose or sank gently to it,
    /// in its own water (BodyWater). Over water far under it, it falls; rising past where it floats,
    /// it stops with its head under the deck over it.
    pub fn come_to_rest(
        &self,
        player: &mut PlayerState,
        feet_before: f64,
        pose_now: &Arc<ShipPose>,
    ) {
        let mut surfaces = self.surfaces.borrow_mut();
        let over = BodyWater::over_floor(&surfaces, player.pos, feet_before);
        let sea = BodyWater::height(&surfaces, &self.rules, pose_now, over);
        let bottom = self.bottom(&mut surfaces, player.pos, feet_before, sea);
        let height = self.rules.height_at(&surfaces, player.pos);
        let from = Vec3::new(player.pos.x, feet_before, player.pos.z);
        let heading = Self::heading(player);
        let headroom =
            BodyHeadroom::swimming(&surfaces, &self.rules, from, heading, sea, bottom, height);
        let afloat = SimMath::max(sea - self.rules.swim_depth_of_height(height), bottom);
        let rest = SimMath::min(afloat, headroom);
        let mut rise = player.vel.y;
        if player.pos.y < bottom {
            // Held as a Godot Vector3: feet at the double's height of a room's floor lay a hair lower,
            // in the cell under it, and read that cell's water (the swimming tests).
            player.pos = player.pos.with_y(bottom).held();
            rise = SimMath::max(rise, 0.0);
        }

        let speed = self.rules.float_speed;
        let dt = Ticks::SECONDS_PER_TICK;
        let mut risen = rise > 0.0 && player.pos.y >= rest;
        risen = risen && player.pos.y <= afloat + (SimMath::max(rise, speed) * dt);
        let settled = rise <= 0.0
            && rise >= -speed
            && player.pos.y <= rest
            && player.pos.y >= rest - (speed * dt);
        if risen || settled {
            // Held, as its bottom above and its move (Move): where it rests is a height
            // its next tick's rise is measured from to the last digit.
            player.pos = player.pos.with_y(rest).held();
            rise = 0.0;
        } else if rise > 0.0 {
            let under = BodyHeadroom::swimming(
                &surfaces,
                &self.rules,
                from,
                Vec2::ZERO,
                sea,
                bottom,
                height,
            );
            if player.pos.y > under {
                player.pos = player.pos.with_y(under).held();
                rise = 0.0;
            }
        }

        player.vel = player.vel.with_y(rise).held();
    }

    /// A swimmer whose feet, come from feetBefore's height, are out of the water over a floor of hers (BodyWater.DryFloor) is in the sea no more: it stands on that floor within a step of it, and falls to it from higher, as any body in the air. True when so.
    pub fn leaves_water(
        &self,
        player: &mut PlayerState,
        feet_before: f64,
        pose_now: &Arc<ShipPose>,
        tick: i32,
        events: &mut Vec<SimEvent>,
    ) -> bool {
        let (dry, floor_height) = {
            let surfaces = self.surfaces.borrow();
            let dry =
                BodyWater::dry_floor(&surfaces, &self.rules, pose_now, player.pos, feet_before);
            if dry == Surfaces::NONE {
                return false;
            }

            (dry, surfaces.height_at(dry, player.pos))
        };
        if player.pos.y - floor_height <= self.rules.step_height {
            self.stand(player, dry, tick, events);
            return true;
        }

        player.body = PlayerBody::Airborne;
        player.jumped = false;
        player.fall_from = player.pos.y;
        true
    }

    /// A swimmer pressing toward a way out that Surfaces finds (ClimbOut) within its climb reach starts up it: climb_time, or longer up a ladder at its ladder speed — both its rules', mine (SeatRules).
    pub fn start_climb(
        &self,
        player: &mut PlayerState,
        pose_now: &Arc<ShipPose>,
        mine: &Arc<SeatRules>,
    ) {
        if player.is_staggered() || player.last_move == Vec2i::ZERO {
            return;
        }

        let climb = self.surfaces.borrow().climb_out(
            player.pos,
            player.last_move.to_vec2().normalized(),
            pose_now,
            &self.rules,
            mine.climb_reach,
        );
        let Some(climb) = climb else {
            return;
        };

        let rise = climb.stand.y - pose_now.water_height(climb.stand);
        player.climb_left = SimMath::max_i32(
            self.climb_ticks,
            Ticks::from_seconds(rise / mine.ladder_speed),
        );
        player.climb_to = climb.stand;
        player.vel = Vec3::ZERO;
        player.jumped = false;
    }

    /// A climb rises an equal share of the rest of the way each tick, outside her shell, and steps
    /// over at `walk_speed`; where the deck is gone the climber lets go, back into the sea.
    pub fn climb(&self, player: &mut PlayerState, tick: i32, events: &mut Vec<SimEvent>) {
        let ground =
            self.surfaces
                .borrow()
                .under(player.climb_to, self.rules.step_height, Surfaces::NONE);
        if ground == Surfaces::NONE {
            player.climb_left = 0;
            return;
        }

        let before = player.pos;
        player.pos = player
            .pos
            .with_y(player.pos.y + ((player.climb_to.y - player.pos.y) / player.climb_left as f64));
        let across = Vec2::new(
            player.climb_to.x - player.pos.x,
            player.climb_to.z - player.pos.z,
        );
        let later =
            self.rules.walk_speed * Ticks::SECONDS_PER_TICK * (player.climb_left - 1) as f64;
        let stride = across.limit_length(SimMath::max(across.length() - later, 0.0));
        player.pos = player.pos + Vec3::new(stride.x, 0.0, stride.y);
        let structure = self
            .faces
            .borrow_mut()
            .layout(self.crowd_up)
            .structure
            .clone();
        if stride == Vec2::ZERO {
            if let Some(structure) = structure {
                player.pos = structure.off_hull(before, player.pos, self.rules.body_radius);
            }
        }

        player.climb_left -= 1;
        if player.climb_left == 0 {
            self.stand(player, ground, tick, events);
        }
    }

    /// Whether a player slides or falls so that a Grab press catches a hold in reach (ADR 0106): in
    /// the air but for a jump still rising; on its feet, unbraced, past its stand limit, sliding.
    pub fn loose(
        &self,
        player: &PlayerState,
        pose_now: &Arc<ShipPose>,
        mine: &Arc<SeatRules>,
    ) -> bool {
        match player.body {
            PlayerBody::Airborne => !(player.jumped && player.vel.y > 0.0),
            PlayerBody::Grounded if !self.ghost && !player.bracing => {
                if Vec2::new(player.vel.x, player.vel.z).length() < self.rules.hang_slide {
                    return false;
                }

                let mut depth = 0.0;
                if self.surfaces.borrow().wet(player.pos, pose_now) {
                    depth = self.sea_over(player.surface, player.pos, pose_now);
                }

                pose_now.slope_deg() > self.rules.wet_angle(mine.stand_limit_deg, depth)
            }
            _ => false,
        }
    }

    /// A Grab press by a player sliding or falling (Loose) catches the hold nearest in reach
    /// (HangHolds::find): in the air it hangs off it, its hands on it; on its feet it holds on
    /// from where it stands. Whatever it was doing stops. True when it caught one.
    pub fn catch(
        &self,
        player: &mut PlayerState,
        pose_now: &Arc<ShipPose>,
        mine: &Arc<SeatRules>,
    ) -> bool {
        if !self.rules.scramble_and_hang
            || player.is_hanging()
            || player.is_climbing()
            || player.exhausted
            || !self.loose(player, pose_now, mine)
        {
            return false;
        }

        let height = self.height_of(player);
        let aloft = player.body == PlayerBody::Airborne;
        let hold = {
            let surfaces = self.surfaces.borrow();
            let hang = HangHolds::find(&surfaces, &self.rules, player.pos, height, aloft);
            if hang == 0 {
                return false;
            }

            player.hang = hang;
            HangHolds::of(&surfaces, &self.rules, hang).expect("a hold found is one")
        };
        let point = Vec2::new(player.pos.x, player.pos.z);
        if aloft {
            let spot = HangHolds::beside(&hold, hold.nearest(point), -1.0, self.rules.body_radius);
            player.pos = Vec3::new(spot.x, hold.hands - self.rules.body_height, spot.y);
        }
        player.vel = Vec3::ZERO;
        player.climb_left = 0;
        player.bracing = false;
        player.scrambling = false;
        player.action = PlayerAction::Idle;
        player.action_ticks = 0;
        player.charge = 0;
        if aloft {
            player.surface = Surfaces::NONE;
            player.jumped = false;
            player.fall_from = player.pos.y;
        }

        true
    }

    /// A player lets go of what it hangs by: in the air, it falls from where it hung.
    pub fn let_go(player: &mut PlayerState) {
        player.hang = 0;
        player.climb_left = 0;
        if player.body == PlayerBody::Airborne {
            player.jumped = false;
            player.fall_from = player.pos.y;
        }
    }

    /// A player hanging off a hold starts to pull itself up onto its platform, where a swimmer's
    /// climb could stand it past the hold (Surfaces::standing): climb_time. True when it starts.
    pub fn pull_up(&self, player: &mut PlayerState, pose_now: &Arc<ShipPose>) -> bool {
        if !player.is_hanging() || player.is_climbing() || player.body != PlayerBody::Airborne {
            return false;
        }

        let surfaces = self.surfaces.borrow();
        let Some(hold) = HangHolds::of(&surfaces, &self.rules, player.hang) else {
            return false;
        };
        let point = Vec2::new(player.pos.x, player.pos.z);
        let over = hold.nearest(point) + (hold.onto * self.rules.body_radius * 2.0);
        let deck = surfaces.platforms[hold.platform as usize].height;
        let Some(climb) = surfaces.standing(player.pos, over, deck, pose_now, &self.rules) else {
            return false;
        };
        player.climb_left = self.climb_ticks;
        player.climb_to = climb.stand;
        player.vel = Vec3::ZERO;
        true
    }

    /// Every hanger of `live` (seats) by its hold (ADR 0106): letting go where its hold is gone,
    /// pulling itself up while it does or as it presses onto the platform, else hand over hand
    /// along the hold as its walk runs along it, at hang_speed, its feet where they hang.
    pub fn hang(
        &self,
        state: &mut MatchState,
        live: &[i32],
        pose_now: &Arc<ShipPose>,
        tick: i32,
        events: &mut Vec<SimEvent>,
    ) {
        let dt = Ticks::SECONDS_PER_TICK;
        for &index in live {
            let player = &mut state.seats[index as usize];
            if !player.is_hanging() || player.is_frozen() {
                continue;
            }

            let hold = HangHolds::of(&self.surfaces.borrow(), &self.rules, player.hang);
            let Some(hold) = hold else {
                Self::let_go(player);
                continue;
            };
            if player.is_climbing() {
                self.pulled(player, tick, events);
                continue;
            }

            let pressed =
                (player.last_move.to_vec2() / InputFrame::AXIS_MAX as f64).limit_length(1.0);
            let aloft = player.body == PlayerBody::Airborne;
            if aloft
                && pressed.length() >= 0.5
                && pressed.normalized().dot(hold.onto) >= 0.5
                && self.pull_up(player, pose_now)
            {
                continue;
            }

            let point = Vec2::new(player.pos.x, player.pos.z);
            let by = pressed.dot(hold.along()) * self.rules.hang_speed * dt;
            let at = HangHolds::moved_along(&hold, point, by);
            // Off her it hangs beside its hands; on her deck it stands where it is, its arm reaching.
            let spot = if aloft {
                HangHolds::beside(&hold, at, -1.0, self.rules.body_radius)
            } else {
                point + (at - hold.nearest(point))
            };
            let mut next = Vec3::new(spot.x, hold.hands - self.rules.body_height, spot.y);
            if !aloft {
                let surfaces = self.surfaces.borrow();
                let step = self.rules.step_height;
                let height = self.rules.height_at(&surfaces, player.pos);
                let feet = next.with_y(player.pos.y);
                let under = surfaces.under(feet, step, Surfaces::NONE);
                // Its leading foot on her deck too: hand over hand takes it to her edge, not over.
                let lead = hold.along() * (SimMath::sign(by) * self.rules.body_radius);
                let ahead = feet + Vec3::new(lead.x, 0.0, lead.y);
                if under == Surfaces::NONE
                    || surfaces.under(ahead, step, Surfaces::NONE) == Surfaces::NONE
                    || surfaces.blocked(player.pos, next, height, step)
                {
                    next = player.pos;
                    if surfaces.under(next, step, Surfaces::NONE) == Surfaces::NONE {
                        drop(surfaces);
                        Self::let_go(player);
                        continue;
                    }
                } else {
                    next = next.with_y(surfaces.height_at(under, next));
                    player.surface = under;
                }
            }

            let moved = next - player.pos;
            player.vel = Vec3::new(moved.x / dt, 0.0, moved.z / dt);
            player.pos = next;
        }
    }

    /// A pull up a hold rises an equal share of the rest of the way each tick and steps over at
    /// `walk_speed`, as a climb out of the sea does; it lands on the deck where it ends, and lets
    /// go where that deck is gone.
    fn pulled(&self, player: &mut PlayerState, tick: i32, events: &mut Vec<SimEvent>) {
        let ground =
            self.surfaces
                .borrow()
                .under(player.climb_to, self.rules.step_height, Surfaces::NONE);
        if ground == Surfaces::NONE {
            player.climb_left = 0;
            return;
        }

        player.pos = player
            .pos
            .with_y(player.pos.y + ((player.climb_to.y - player.pos.y) / player.climb_left as f64));
        let across = Vec2::new(
            player.climb_to.x - player.pos.x,
            player.climb_to.z - player.pos.z,
        );
        let later =
            self.rules.walk_speed * Ticks::SECONDS_PER_TICK * (player.climb_left - 1) as f64;
        let stride = across.limit_length(SimMath::max(across.length() - later, 0.0));
        player.pos = player.pos + Vec3::new(stride.x, 0.0, stride.y);
        player.climb_left -= 1;
        if player.climb_left > 0 {
            return;
        }

        player.hang = 0;
        player.body = PlayerBody::Grounded;
        player.surface = ground;
        player.pos = player
            .pos
            .with_y(self.surfaces.borrow().height_at(ground, player.pos));
        player.vel = Vec3::ZERO;
        player.jumped = false;
        player.forget_hit();
        events.push(SimEvent::landed(tick, player.seat, ground, 0));
    }

    /// Out of the sea, standing on a surface: the shove or the crate that put it there no longer counts.
    pub fn stand(
        &self,
        player: &mut PlayerState,
        surface: i32,
        tick: i32,
        events: &mut Vec<SimEvent>,
    ) {
        player.body = PlayerBody::Grounded;
        player.surface = surface;
        player.pos = player
            .pos
            .with_y(self.surfaces.borrow().height_at(surface, player.pos));
        player.vel = player.vel.with_y(0.0);
        player.jumped = false;
        player.climb_left = 0;
        player.forget_hit();
        events.push(SimEvent::climbed_out(tick, player.seat, surface));
    }
}
