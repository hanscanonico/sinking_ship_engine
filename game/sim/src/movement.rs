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
use crate::surfaces::Surfaces;
use crate::ticks::Ticks;
use crate::vec2::Vec2;
use crate::vec2i::Vec2i;
use crate::vec3::Vec3;
use std::cell::RefCell;
use std::sync::Arc;

/// Indices into the match's seats; `feet_before` and `came_from` by seat, before the tick's move.
#[derive(Clone, Copy)]
struct Moving<'a> {
    live: &'a [usize],
    feet_before: &'a [f64],
    came_from: &'a [Vec2],
    /// By seat, the normals of what held it this tick; None while no corner rests a body.
    held: Option<&'a RefCell<Vec<Vec<Vec2>>>>,
    /// By seat, the most m/s her walls and railings took of it this tick.
    taken: &'a RefCell<Vec<f64>>,
}

/// By seat, metres parted from other bodies this tick beyond what their speeds closed.
struct Eased {
    by_seat: Vec<f64>,
    dt: f64,
}

impl Moving<'_> {
    fn took(&self, seat: usize, into: f64) {
        let mut taken = self.taken.borrow_mut();
        taken[seat] = SimMath::max(taken[seat], into);
    }
}

pub struct Movement {
    rules: Arc<BrawlRules>,
    hazards: Option<Shared<Hazards>>,
    faces: Shared<Faces>,
    grid: Arc<IndexRules>,
    /// 0, the whole ship, until she breaks.
    piece: i32,
    surfaces: Shared<Surfaces>,
    /// Numbered by place in the list last put on it, in frame `crowd_up`.
    crowd: SpatialIndex,
    crowd_up: i32,
    climb_ticks: i32,
    stagger_ticks: i32,
    credit_window_ticks: i32,
    currents: Option<Shared<Currents>>,
    piece_pose: Option<Arc<ShipPose>>,
    up: i32,
    /// Per seat, x/z in the tick's frame: none out of the water, in the air, climbing or frozen.
    flowing: Vec<Vec2>,
    /// Per seat, how high its water stood as the tick began: minus infinity out of the water.
    swam_in: Vec<f64>,
    falls: Option<Shared<Falls>>,
    tick: i32,
    /// Per seat, 1 where a pour knocked it off its feet this tick.
    knocked: Vec<u8>,
    seat_rules: Vec<Arc<SeatRules>>,
    /// A ghost's bodies (GhostWalk): set once, as it is made.
    pub ghost: bool,
}

impl Movement {
    /// Four settle a body wedged between two walls and another body; one can leave it in a wall.
    pub const CONTACT_PASSES: i32 = 4;
    /// The sine of the angle within which a slide counts as into a wall, or a wish as square on it.
    const CORNER_SLACK: f64 = 0.02;

    /// Past this push in one pass, the grid's pairs may miss one: the pass scans every pair left.
    pub const CROWD_DRIFT: f64 = 0.1;
    /// Ours: metres a tick two bodies part beyond what their own speeds closed (ADR 0329).
    pub const PART_STEP: f64 = 0.1;
    /// Ours: metres under a rail's top a climber's feet go over it, its legs drawn up.
    const KNEES_UP: f64 = 0.35;

    /// A hair, so a deck stood on (64-bit height, 32-bit feet in Godot) is under an airborne body.
    pub const AIR_STEP: f64 = 0.001;
    /// Metres: a top this far over what a swimmer swims over holds it whole, under it by a share.
    pub const AWASH: f64 = 0.3;
    const FELT_OVER: f64 = 0.3;

    /// Metres over where its feet were that a falling body still lands on (ADR 0287).
    const LAND_HAIR: f64 = 1e-6;

    /// A little more than a float32's relative step (2^-23) (Ceilings).
    pub const FLOAT32STEP: f64 = 1.2e-7;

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
            swam_in: Vec::new(),
            falls,
            tick: 0,
            knocked: Vec::new(),
            seat_rules: Vec::new(),
            ghost: false,
        }
    }

    /// Seats turned into the frame Faces finds up lose their footing; returns the pose so framed.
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

    /// Back into the piece's space, as a snapshot keeps them.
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

    pub fn surfaces(&self) -> Shared<Surfaces> {
        self.surfaces.clone()
    }

    pub fn height_of(&self, player: &PlayerState) -> f64 {
        self.rules.height_at(&self.surfaces.borrow(), player.pos)
    }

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

    /// Who a shove from the points could land on, in seat order, some a little farther.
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

    /// Upright about its middle, on the face within half its height under; a climber lets go.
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

    /// A body in a hit-stop feels none of it.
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
                self.swam_in.push(f64::NEG_INFINITY);
                self.knocked.push(0);
            }

            self.flowing[seat] = Vec2::ZERO;
            self.swam_in[seat] = f64::NEG_INFINITY;
            self.knocked[seat] = 0;
            player.scrambling = false;
            if player.is_frozen() || player.is_hanging() {
                continue;
            }

            // Wet clothes weigh, and wet soles slip (ADR 0160).
            let dry_pace = rules_by_seat[seat].pace;
            let pace = dry_pace * (1.0 - self.rules.soak_slow * player.soak);
            let stops = 1.0 - self.rules.soak_slide * player.soak;
            if player.body == PlayerBody::Airborne {
                // Held as Godot holds a falling body's speed: see Move.
                player.vel =
                    (player.vel + (gravity.held() * SimMath::round_to_single(dt)).held()).held();
                self.steer_in_air(player, pace);
                continue;
            }

            if player.body == PlayerBody::Swimming {
                self.swim(player, pose_now, rules_by_seat[seat].swim_pace);
                continue;
            }

            let poured = self.pour(player.pos);
            if let Some(hit) = &poured {
                if hit.force >= self.rules.pour_topple {
                    let down = Ticks::from_seconds(hit.drop * self.rules.fall_stagger_per_m);
                    player.stagger_ticks = SimMath::max_i32(player.stagger_ticks, down);
                    self.knocked[seat] = 1;
                }

                if self.rules.soak_dries > 0.0 {
                    player.soak = 1.0;
                }
            }

            let mine = &rules_by_seat[seat];
            let mut planar = Vec2::new(player.vel.x, player.vel.z);
            // At its pace (Sprint).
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
                wish = wish.limit_length(self.wade_speed(depth) * dry_pace);
                let flowing = self.current(player.pos);
                if depth > 0.0 && flowing != Vec2::ZERO {
                    self.flowing[seat] = flowing;
                    push = flowing
                        * SimMath::min(depth / self.rules.wade_depth, 1.0)
                        * self.rules.current_wade_share;
                }
            }

            let jet = self.jet(player);
            if jet.length() > push.length() {
                push = jet;
                if self.rules.soak_dries > 0.0 {
                    player.soak = 1.0;
                }
            }

            if self.height_of(player) < self.rules.body_height {
                wish = wish.limit_length(self.rules.crawl_speed * pace);
            }

            wish = wish.limit_length(mine.walk_cap * pace);
            // A brace is rooted; a ghost walks any slope as a level deck.
            let grip = self.rules.wet_angle(mine.grip_angle_deg, depth);
            let pulled = !self.ghost && slope > grip && !(player.bracing && holds);
            if player.is_staggered() {
                // Knocked down by a pour, it is washed out, never left lying in the cascade.
                let mut washed = jet;
                if self.knocked[seat] == 1 {
                    let poured = poured
                        .as_ref()
                        .expect("a body knocked down has a pour on it");
                    washed = poured.out * poured.speed * self.rules.current_wade_share;
                }

                planar = (planar + downhill)
                    .move_toward(washed, self.rules.stagger_friction * stops * dt);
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
                    self.rules.ground_friction * stops
                };
                planar = planar.move_toward(wish + push, rate * dt);
                // Until it moves as its input says, a slide outlasting the stagger is the shover's.
                if planar == wish + push {
                    player.forget_hit();
                }
            }

            player.vel = Vec3::new(planar.x, player.vel.y, planar.y);
        }
    }

    /// ADR 0106: none past the brace's hold, nor with no stamina.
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

    /// It walks along the corner it slides into, never up away from it.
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

    /// The apex stepped tick by tick is `height`: v² − g·dt·v − 2·g·h = 0.
    pub fn take_off(fall: f64, height: f64) -> f64 {
        let drop = fall * Ticks::SECONDS_PER_TICK;
        (drop + SimMath::sqrt((drop * drop) + (8.0 * fall * height))) * 0.5
    }

    /// A crawler never jumps.
    pub fn can_leap(&self, player: &PlayerState, pose_now: &Arc<ShipPose>) -> bool {
        player.body == PlayerBody::Grounded
            && pose_now.ship_gravity(self.rules.gravity).y < 0.0
            && self.height_of(player) >= self.rules.body_height
    }

    /// Along the world's up, gravity's way back, with the share across the face that goes with it.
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

    /// Only a jumper steers: a fall, a vault or a staggered jumper flies where it was sent.
    fn steer_in_air(&self, player: &mut PlayerState, pace: f64) {
        if !player.jumped || player.is_staggered() || player.last_move == Vec2i::ZERO {
            return;
        }

        let wish =
            player.last_move.to_vec2() / InputFrame::AXIS_MAX as f64 * self.rules.walk_speed * pace;
        let control = if self.mounts(player) {
            self.rules.mount_control
        } else {
            self.rules.air_control
        };
        let rate = self.rules.ground_accel * pace * control * Ticks::SECONDS_PER_TICK;
        let planar = Vec2::new(player.vel.x, player.vel.z).move_toward(wish, rate);
        player.vel = Vec3::new(planar.x, player.vel.y, planar.y);
    }

    /// No floor a step under it, one a body's radius the way its stick goes (ADR 0300).
    fn mounts(&self, player: &PlayerState) -> bool {
        if self.rules.mount_control <= self.rules.air_control {
            return false;
        }

        let surfaces = self.surfaces.borrow();
        let step = self.rules.step_height;
        let way = player.last_move.to_vec2().normalized() * self.rules.body_radius;
        let ahead = player.pos + Vec3::new(way.x, 0.0, way.y);
        surfaces.under(player.pos, step, Surfaces::NONE) == Surfaces::NONE
            && surfaces.under(ahead, step, Surfaces::NONE) != Surfaces::NONE
    }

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

    /// Returns feet heights before the move (a fast tick's last step: ADR 0110); never in a wall.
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
        let resting = self.rules.corner_rest > 0.0;
        let mut began = vec![(Vec3::ZERO, Vec2::ZERO); if resting { count } else { 0 }];
        let held = RefCell::new(vec![Vec::new(); began.len()]);
        let taken = RefCell::new(vec![0.0; state.seats.len()]);
        // Steps of at most a radius, or a body could pass a thin wall's middle and out its far side.
        let mut steps = 1;
        let mut fastest: f64 = 0.0;
        for &index in &live {
            let player = &state.seats[index];
            feet_before[player.seat as usize] = player.pos.y;
            came_from[player.seat as usize] = Vec2::new(player.pos.x, player.pos.z);
            if resting {
                began[index] = (player.pos, Vec2::new(player.vel.x, player.vel.z));
            }

            let reach = Vec2::new(player.vel.x, player.vel.z).length() * Ticks::SECONDS_PER_TICK;
            steps = SimMath::max_i32(steps, SimMath::ceil_to_int(reach / self.rules.body_radius));
            fastest = SimMath::max(fastest, player.vel.length() * Ticks::SECONDS_PER_TICK);
        }

        // Fast, falls too, it could cross a wall's top or a deck's edge in a tick (ADR 0110).
        let radius = self.rules.body_radius;
        let fine = fastest > radius * self.rules.fast_radii;
        if fine {
            steps = SimMath::ceil_to_int(fastest / (radius * self.rules.fine_step));
        }

        let live_seats: Vec<i32> = if fine {
            live.iter().map(|&seat| seat as i32).collect()
        } else {
            Vec::new()
        };
        let dt = Ticks::SECONDS_PER_TICK / steps as f64;
        let mut eased = Eased {
            by_seat: vec![0.0; state.seats.len()],
            dt,
        };
        // Walls hold still and railings only break: a body still where it met none is not asked.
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
                    // Godot's 32-bit vectors: a fall lands on the tick the floats say (goldens).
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
                    held: resting.then_some(&held),
                    taken: &taken,
                };
                let mut met = self.blockers(state, &moving, pose_now, tick, &mut clear_of_blockers);
                met = self.railings(
                    state,
                    &moving,
                    pose_now,
                    tick,
                    events,
                    &mut clear_of_railings,
                ) || met;
                if contact_pass == Self::CONTACT_PASSES - 1 {
                    break;
                }

                if !self.bodies(&mut state.seats, &live, tick, events, &mut eased) && !met {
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

        if self.rules.slam_speed > 0.0 && !self.ghost {
            let taken = taken.borrow();
            for &seat in &live {
                let player = &state.seats[seat];
                if taken[seat] >= self.rules.slam_speed && player.sent() {
                    let (on, left) = (player.surface, player.stagger_ticks);
                    events.push(SimEvent::slammed(tick, player.seat, on, left));
                }
            }
        }

        let mut put = vec![0.0; count];
        for &seat in &live {
            let Some(&(from, wish)) = began.get(seat) else {
                break;
            };
            let player = &mut state.seats[seat];
            let gone = Vec2::new(player.pos.x - from.x, player.pos.z - from.z);
            if player.body == PlayerBody::Grounded
                && gone.length() < self.rules.corner_rest
                && gone.dot(wish) <= 0.0
                && Self::cornered(wish, &held.borrow()[seat])
            {
                player.pos = from;
                player.vel = Vec3::new(0.0, player.vel.y, 0.0);
            } else if self.rules.foot_round > 0.0 {
                let back = player.body == PlayerBody::Swimming
                    && gone.dot(wish) < 0.0
                    && !held.borrow()[seat].is_empty();
                // Held where it stood free, a swimmer stays there: put past it, it swims in again.
                if back && self.held_by(player, from, pose_now).is_empty() {
                    player.pos = Vec3::new(from.x, player.pos.y, from.z);
                }
                (player.pos, put[seat]) = Self::put_a_step(player.pos, from, wish);
            }
        }
        if let (Some(hazards), false) = (&self.hazards, self.ghost) {
            hazards.borrow_mut().eased = put;
        }

        self.ceilings(&mut state.seats, &live, &feet_before);
        feet_before
    }

    /// Ours: no more than `PART_STEP` beyond its own way, cut short or turned: the rest next tick.
    fn put_a_step(at: Vec3, from: Vec3, vel: Vec2) -> (Vec3, f64) {
        // Every way a wall could cut or turn its own lies in the disc across it.
        let middle = vel * (Ticks::SECONDS_PER_TICK * 0.5);
        let off = Vec2::new(at.x - from.x, at.z - from.z) - middle;
        let most = middle.length() + Self::PART_STEP;
        if off.length() <= most {
            return (at, SimMath::max(off.length() - middle.length(), 0.0));
        }

        let kept = middle + (off.normalized() * most);
        let put = Vec3::new(from.x + kept.x, at.y, from.z + kept.y);
        (put, Self::PART_STEP)
    }

    /// Held, with no way along what held it: every slide along one is into another (ADR 0264).
    fn cornered(wish: Vec2, held: &[Vec2]) -> bool {
        let mut into_any = false;
        for &normal in held {
            let into = -wish.dot(normal);
            if into <= 0.0 {
                continue;
            }

            into_any = true;
            let along = wish + (normal * into);
            let slack = -along.length() * Self::CORNER_SLACK;
            let head_on = along.length() <= wish.length() * Self::CORNER_SLACK;
            if !head_on && held.iter().all(|&other| along.dot(other) >= slack) {
                return false;
            }
        }

        into_any
    }

    fn still_at(clear: &[Option<Vec3>], player: &PlayerState) -> bool {
        clear[player.seat as usize] == Some(player.pos)
    }

    /// Squeezed past `body_give`: back to its step's start and stopped, unless squeezed there too.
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

    /// Railings it vaults are no squeeze.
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

    /// Feet rounding up into the underside, as float32 can, step down till clear (MatchSimGoldens).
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
            let surfaces = self.surfaces.borrow();
            let tall = self.height_of(player);
            let highest = if self.rules.foot_round > 0.0 {
                // Under a deck too low for it standing, it rises no further and is not put down.
                let planked = surfaces.planked_ceiling(feet, self.rules.step_height);
                SimMath::max(
                    planked - tall,
                    SimMath::min(
                        feet.y,
                        surfaces.ceiling(feet, self.rules.step_height) - tall,
                    ),
                )
            } else {
                surfaces.ceiling(feet, self.rules.step_height) - tall
            };
            drop(surfaces);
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

    /// Met at the feet's height before this tick's move. True when it moved anyone.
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
                    let into = Self::hold(&mut state.seats[seat], contact);
                    moving.took(seat, into);
                    if let Some(held) = moving.held {
                        held.borrow_mut()[seat].push(contact.normal);
                    }
                }

                moved = true;
            }
        }

        moved
    }

    fn slams(&self, state: &mut MatchState, seat: usize, contact: &Contact, tick: i32) -> bool {
        self.hazards
            .as_ref()
            .expect("a match's Movement has hazards")
            .borrow()
            .slams(state, seat as i32, contact, tick)
    }

    fn gives(&self, state: &mut MatchState, seat: usize, contact: &Contact) -> bool {
        self.hazards
            .as_ref()
            .expect("a match's Movement has hazards")
            .borrow()
            .gives(state, seat as i32, contact)
    }

    fn held_by(&self, player: &PlayerState, feet: Vec3, pose_now: &Arc<ShipPose>) -> Vec<Contact> {
        let swim_step = match player.body == PlayerBody::Swimming {
            true => self.swum_from(feet, pose_now, self.came_in(player)),
            false => 0.0,
        };
        let surfaces = self.surfaces.borrow();
        BodyHold::contacts(&surfaces, &self.rules, player, feet, swim_step)
    }

    /// Ours: what bore a swimmer up to an edge bears it over, whatever lies in the room past it.
    fn came_in(&self, player: &PlayerState) -> f64 {
        let came = self.swam_in.get(player.seat as usize);
        came.copied().unwrap_or(f64::NEG_INFINITY)
    }

    pub fn swum_over(&self, feet: Vec3, pose_now: &Arc<ShipPose>) -> f64 {
        self.swum_from(feet, pose_now, f64::NEG_INFINITY)
    }

    fn swum_from(&self, feet: Vec3, pose_now: &Arc<ShipPose>, came: f64) -> f64 {
        let mut surfaces = self.surfaces.borrow_mut();
        let sea = BodyWater::height(&surfaces, &self.rules, pose_now, feet);
        if self.rules.foot_round <= 0.0 {
            return self.swim_step(&mut surfaces, feet, sea);
        }

        // Ours: a deck or a panel by its body is over its head, not only one over its middle.
        let height = self.rules.height_at(&surfaces, feet);
        let clearance = height - self.rules.step_height;
        let overhead = surfaces.ceiling_by(feet, clearance, self.rules.body_radius) - height;
        let step_in = |sea: f64| {
            SimMath::max(
                self.rules.step_height,
                SimMath::min(sea - self.rules.stand_depth, overhead) - feet.y,
            )
        };
        let mut step = step_in(sea);
        if came > sea {
            // Only in over what it bears it onto: short of that it is in the lower water.
            let borne = step_in(came);
            let on = surfaces.landing(feet.with_y(feet.y + borne), Surfaces::NONE);
            if on != Surfaces::NONE && surfaces.height_at(on, feet) > feet.y + step {
                step = borne;
            }
        }
        step
    }

    /// A vaulter is never pulled back. True when it moved anyone.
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
                    // In the air it meets other railings than on its feet.
                    clear[by as usize] = None;
                    break;
                }

                let into = Self::hold(player, contact);
                moving.took(seat, into);
                if let Some(held) = moving.held {
                    held.borrow_mut()[seat].push(contact.normal);
                }

                moved = true;
            }
        }

        moved
    }

    /// Raised by its pace (SeatRules.vault_speed), so its own run never vaults it.
    fn vault_of(&self, seat: i32) -> f64 {
        self.seat_rules
            .get(seat as usize)
            .map_or(self.rules.vault_speed, |mine| mine.vault_speed)
    }

    /// None for a swimmer.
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
            let surfaces = self.surfaces.borrow();
            return BodyHold::railed(&surfaces, &self.rules, player, at, came_from);
        }

        Vec::new()
    }

    /// In seat order; every pair left once a body is pushed CROWD_DRIFT. True when it moved anyone.
    fn bodies(
        &mut self,
        seats: &mut [PlayerState],
        live: &[usize],
        tick: i32,
        events: &mut Vec<SimEvent>,
        eased: &mut Eased,
    ) -> bool {
        let mut moved = false;
        let pairs = self.pairs(seats, live);
        let mut pushed = vec![0.0; live.len()];
        for at in (0..pairs.len()).step_by(2) {
            let first = pairs[at];
            let second = pairs[at + 1];
            let push = self.push_apart(seats, (live[first], live[second]), tick, events, eased);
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
                        self.push_apart(seats, (live[a], live[b]), tick, events, eased);
                    }
                }

                return true;
            }
        }

        moved
    }

    /// Flat (first, second) places in `live`, first before second; squares grown by four drifts.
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

    /// How far each moved, or 0; a crawler's head is as low as it is.
    fn push_apart(
        &self,
        seats: &mut [PlayerState],
        (a, b): (usize, usize),
        tick: i32,
        events: &mut Vec<SimEvent>,
        eased: &mut Eased,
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
        let mut each = (reach - distance) * 0.5;
        if self.rules.foot_round > 0.0 {
            // Ours: what their speeds closed parts at once, the rest of an overlap a step a tick.
            let nearing = seats[a].vel - seats[b].vel;
            let closed = Vec2::new(nearing.x, nearing.z).dot(normal) * eased.dt * 0.5;
            let own = SimMath::max(closed, 0.0);
            let parted = SimMath::max(eased.by_seat[a], eased.by_seat[b]);
            each = SimMath::min(each, own + SimMath::max(Self::PART_STEP - parted, 0.0));
            if each <= 0.0 {
                return 0.0;
            }

            let beyond = SimMath::max(each - own, 0.0);
            eased.by_seat[a] += beyond;
            eased.by_seat[b] += beyond;
        }

        let push = normal * each;
        let (first, second) = Self::pair_mut(seats, a, b);
        first.pos = first.pos - Vec3::new(push.x, 0.0, push.y);
        second.pos = second.pos + Vec3::new(push.x, 0.0, push.y);
        self.part(first, second, normal, tick, events);
        each
    }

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

    /// As of one mass; a body in a hit-stop parts with nobody until the stop ends.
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

    /// Slide tackle (ADR 0109): never from the water, nor on one braced against it.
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

    /// Credited to what sent the body, within credit_window, never the pin's own shove.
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

    /// The m/s into it that it took.
    fn hold(player: &mut PlayerState, contact: &Contact) -> f64 {
        // Held as Godot's Vector3: on a deck's seam, the last digit says which deck is under it.
        player.pos = (player.pos
            + (Vec3::new(contact.normal.x, 0.0, contact.normal.y) * contact.depth))
            .held();
        let mut planar = Vec2::new(player.vel.x, player.vel.z);
        let into = -planar.dot(contact.normal);
        if into > 0.0 {
            planar = planar + (contact.normal * into);
            player.vel = Vec3::new(planar.x, player.vel.y, planar.y);
        }

        into
    }

    /// A falling body lands staggered by the drop; a swimmer's height is the water's.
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

                // Held as Godot's Vector3, so standing never moves it (test_surfaces).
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

            // Ours with the round foot: a fall's sums end a rounding under a top the feet reached.
            let hair = match self.rules.foot_round > 0.0 {
                true => Self::LAND_HAIR,
                false => 0.0,
            };
            let was = feet_before[player.seat as usize] + hair;
            let mut below =
                surfaces.landing(Vec3::new(player.pos.x, was, player.pos.z), Surfaces::NONE);
            if hair > 0.0 {
                // A stair that rose over where the feet were as the body came on up it (ADR 0289).
                let gone = Vec2::new(player.vel.x, player.vel.z) * Ticks::SECONDS_PER_TICK;
                let risen = Vec3::new(player.pos.x, was + gone.length(), player.pos.z);
                let stair = surfaces.landing(risen, Surfaces::NONE);
                let from = Vec3::new(player.pos.x - gone.x, was, player.pos.z - gone.y);
                if stair != below
                    && surfaces.is_ramp(stair)
                    && surfaces.height_at(stair, from) <= was
                {
                    below = stair;
                }

                // Come into a deck or stair under a step from its top, it stands on it: a step up.
                let step = self.rules.step_height;
                let into = surfaces.under(player.pos, step, Surfaces::NONE);
                let floor =
                    into != Surfaces::NONE && (into < surfaces.first_top || surfaces.is_car(into));
                if floor && surfaces.height_at(into, player.pos) > player.pos.y {
                    below = into;
                }
            }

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

    /// Relative to the water; a body falling in is slowed within `dunk_depth`, then floats up.
    fn swim(&mut self, player: &mut PlayerState, pose_now: &Arc<ShipPose>, pace: f64) {
        if player.is_climbing() {
            return;
        }

        let dt = Ticks::SECONDS_PER_TICK;
        let mut planar = Vec2::new(player.vel.x, player.vel.z);
        let wet = BodyWater::wet(&self.surfaces.borrow(), &self.rules, pose_now, player.pos);
        let mut flowing = match (wet, self.rules.foot_round > 0.0) {
            (true, true) => self.current_over(player.pos),
            (true, false) => self.current(player.pos),
            _ => Vec2::ZERO,
        };
        self.flowing[player.seat as usize] = flowing;
        if wet && self.rules.foot_round > 0.0 {
            let sea = BodyWater::height(&self.surfaces.borrow(), &self.rules, pose_now, player.pos);
            self.swam_in[player.seat as usize] = sea;
        }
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

    /// Under its own cell's water, so it surfaces in a pocket; or on the bottom when higher.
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
        let sea = (sea, BodyHeadroom::sea_slope(&self.rules, pose_now));
        SimMath::min(
            rest,
            BodyHeadroom::swimming(surfaces, &self.rules, from, heading, sea, bottom, height),
        )
    }

    fn heading(player: &PlayerState) -> Vec2 {
        if player.is_staggered() {
            return Vec2::ZERO;
        }

        player.last_move.to_vec2().normalized()
    }

    /// Minus infinity where what it would come down on is not under the sea.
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

    /// Up to `stand_depth` under the sea, its head clear of the deck over it; `step_height` at least.
    fn swim_step(&self, surfaces: &mut Surfaces, feet: Vec3, sea: f64) -> f64 {
        let height = self.rules.height_at(surfaces, feet);
        let clearance = height - self.rules.step_height;
        let overhead = surfaces.ceiling(feet, clearance) - height;
        SimMath::max(
            self.rules.step_height,
            SimMath::min(sea - self.rules.stand_depth, overhead) - feet.y,
        )
    }

    /// In the air over a bottom shallower than wade_depth, it lands instead.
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

    pub fn sea_over(&self, surface: i32, feet: Vec3, pose_now: &Arc<ShipPose>) -> f64 {
        pose_now.water_height(feet) - self.surfaces.borrow().height_at(surface, feet)
    }

    fn wade_speed(&self, depth: f64) -> f64 {
        let deep = SimMath::clamp(depth / self.rules.wade_depth, 0.0, 1.0);
        SimMath::lerp(self.rules.wade_speed, self.rules.wade_speed_deep, deep)
    }

    /// Ours: over a swimmer's width, so a current's edge is not all of it at one step and none before.
    fn current_over(&self, pos: Vec3) -> Vec2 {
        // Turned by the golden angle, no two points cross a straight edge together.
        const POINTS: usize = 12;
        const TURN: f64 = 2.399_963_229_728_653;
        let mut sum = Vec2::ZERO;
        for point in 0..POINTS {
            let angle = TURN * point as f64;
            let out = SimMath::sqrt((point as f64 + 0.5) / POINTS as f64) * Self::FELT_OVER;
            let off = Vec3::new(SimMath::cos(angle), 0.0, SimMath::sin(angle));
            sum = sum + self.current(pos + (off * out));
        }

        sum * (1.0 / POINTS as f64)
    }

    /// x/z in the tick's frame.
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

    /// What a side stove in throws at a body on its feet; none on her walls, a brace takes most of it.
    fn jet(&self, player: &PlayerState) -> Vec2 {
        let (Some(currents), Some(piece_pose)) = (&self.currents, &self.piece_pose) else {
            return Vec2::ZERO;
        };
        if self.ghost || self.up != Up::Deck as i32 {
            return Vec2::ZERO;
        }

        let height = self.height_of(player);
        let sent = currents.borrow_mut().jet_on(piece_pose, player.pos, height)
            * self.rules.current_wade_share;
        if sent != Vec2::ZERO && player.braced_against(sent.normalized(), self.rules.brace_arc_deg)
        {
            sent * (1.0 - self.rules.brace_reduction)
        } else {
            sent
        }
    }

    /// Depth times current reaches `topple_hv`, or a pour knocked it down in `stand_depth` or more.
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

    /// Its way out turned into the tick's frame.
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

    /// In the tick's frame.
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

    /// In its own water (BodyWater); rising past where it floats, its head stops under the deck.
    pub fn come_to_rest(
        &self,
        player: &mut PlayerState,
        feet_before: f64,
        pose_now: &Arc<ShipPose>,
    ) {
        let mut surfaces = self.surfaces.borrow_mut();
        let over = BodyWater::over_floor(&surfaces, player.pos, feet_before);
        let sea = BodyWater::height(&surfaces, &self.rules, pose_now, over);
        let bore = SimMath::max(sea, self.came_in(player));
        let bottom = self.bottom(&mut surfaces, player.pos, feet_before, bore);
        let height = self.rules.height_at(&surfaces, player.pos);
        let from = Vec3::new(player.pos.x, feet_before, player.pos.z);
        let heading = Self::heading(player);
        let afloat = SimMath::max(sea - self.rules.swim_depth_of_height(height), bottom);
        let sea = (sea, BodyHeadroom::sea_slope(&self.rules, pose_now));
        let headroom =
            BodyHeadroom::swimming(&surfaces, &self.rules, from, heading, sea, bottom, height);
        let rest = SimMath::min(afloat, headroom);
        let mut rise = player.vel.y;
        if player.pos.y < bottom {
            // Held, or feet at a floor's double height read the cell under's water (swimming tests).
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
            // Held: the next tick's rise is measured from here to the last digit.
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

    /// Out of the water over her floor: stands within a step of it, falls to it from higher.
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

    /// climb_time, or longer up a ladder at its seat's ladder speed.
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

    /// The height a climber's feet go to next and the ticks they take: ours, over what is on the edge.
    fn climbs_by(&self, player: &PlayerState) -> (f64, i32) {
        let straight = (player.climb_to.y, player.climb_left);
        if self.rules.foot_round <= 0.0 {
            return straight;
        }
        let left = Vec2::new(
            player.climb_to.x - player.pos.x,
            player.climb_to.z - player.pos.z,
        );
        let inboard = self.rules.body_radius * 2.0;
        let stride = self.rules.walk_speed * Ticks::SECONDS_PER_TICK;
        let last = SimMath::min(left.length(), inboard) / stride;
        let rising = player.climb_left - SimMath::ceil_to_int(last);
        if rising <= 0 {
            return straight;
        }
        let over = (self.surfaces.borrow()).stands_over(player.pos, player.climb_to, &self.rules);
        let legs = SimMath::max(over - Self::KNEES_UP, 0.0);
        (player.climb_to.y + legs, rising)
    }

    /// Outside her shell; where the deck is gone the climber lets go, back into the sea.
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
        let (to, ticks) = self.climbs_by(player);
        player.pos = player
            .pos
            .with_y(player.pos.y + ((to - player.pos.y) / ticks as f64));
        if self.rules.foot_round > 0.0 {
            let surfaces = self.surfaces.borrow();
            if let Some(ladder) = surfaces.ladder_to(player.climb_to, &self.rules) {
                let along = (ladder.to - ladder.from).normalized();
                let off = player.climb_to - player.pos;
                let aside = Vec2::new(off.x, off.z).dot(along);
                let slid = along * SimMath::clamp(aside, -Self::PART_STEP, Self::PART_STEP);
                player.pos = player.pos + Vec3::new(slid.x, 0.0, slid.y);
            }
        }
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
                let clear = structure.off_hull(before, player.pos, self.rules.body_radius);
                let out = clear.z - player.pos.z;
                // Ours: it takes hold with its body in her side, and comes out of it bit by bit.
                let eased = self.rules.foot_round > 0.0 && SimMath::abs(out) > Self::PART_STEP;
                player.pos = match eased {
                    true => player
                        .pos
                        .with_z(player.pos.z + Self::PART_STEP.copysign(out)),
                    false => clear,
                };
            }
        }

        player.climb_left -= 1;
        if player.climb_left == 0 {
            self.stand(player, ground, tick, events);
        }
    }

    /// ADR 0106: in the air but for a jump still rising, or sliding unbraced past its stand limit.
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

    /// In the air it hangs off the hold; on its feet it holds on from where it stands.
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
        if aloft && self.rules.foot_round <= 0.0 {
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

    pub fn let_go(player: &mut PlayerState) {
        player.hang = 0;
        player.climb_left = 0;
        if player.body == PlayerBody::Airborne {
            player.jumped = false;
            player.fall_from = player.pos.y;
        }
    }

    /// Where a swimmer's climb could stand it past the hold (Surfaces::standing).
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

    /// ADR 0106: hand over hand as its walk runs along the hold, or up as it presses onto it.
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

            // Worn off as on her deck: left as caught, it could neither let go nor jump up.
            player.stagger_ticks = SimMath::max_i32(player.stagger_ticks - 1, 0);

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
                && pressed.length() >= self.rules.pull_up_press
                && pressed.normalized().dot(hold.onto) >= self.rules.pull_up_onto
                && self.pull_up(player, pose_now)
            {
                continue;
            }

            let point = Vec2::new(player.pos.x, player.pos.z);
            let by = pressed.dot(hold.along()) * self.rules.hang_speed * dt;
            let mut at = HangHolds::moved_along(&hold, point, by);
            if aloft && !HangHolds::clear(&self.surfaces.borrow(), &self.rules, &hold, at) {
                at = hold.nearest(point);
            }

            // Off her it hangs beside its hands; on her deck it stands where it is, its arm reaching.
            let spot = if aloft {
                HangHolds::beside(&hold, at, -1.0, self.rules.body_radius)
            } else {
                point + (at - hold.nearest(point))
            };
            let mut next = Vec3::new(spot.x, hold.hands - self.rules.body_height, spot.y);
            let stood_on = player.surface;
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

            if !aloft && self.walled(player, next, pose_now) {
                (next, player.surface) = (player.pos, stood_on);
            }

            let reach = next - player.pos;
            if aloft && self.rules.foot_round > 0.0 && reach.length() > Self::REACH_STEP {
                // Its speed is its hands' along the hold: let go of, it is not flung by the reach.
                let along = hold.along() * (by / dt);
                player.vel = Vec3::new(along.x, 0.0, along.y);
                player.pos = player.pos + reach.normalized() * Self::REACH_STEP;
                continue;
            }

            let moved = next - player.pos;
            player.vel = Vec3::new(moved.x / dt, 0.0, moved.z / dt);
            player.pos = next;
        }
    }

    /// Ours: metres a tick a body that caught a hold is drawn to where it hangs (ADR 0366).
    pub const REACH_STEP: f64 = 0.15;

    /// Metres into her a hand-over-hand step may leave a body: what a body at rest by her is.
    const HUNG_INTO: f64 = 0.05;

    /// Its body, not only its middle: hand over hand it went into her wall to its face (ADR 0308).
    fn walled(&self, player: &PlayerState, next: Vec3, pose_now: &Arc<ShipPose>) -> bool {
        let way = Vec2::new(next.x - player.pos.x, next.z - player.pos.z);
        if way == Vec2::ZERO {
            return false;
        }

        let mut there = player.clone();
        there.pos = next;
        self.held_by(&there, next, pose_now).iter().any(|contact| {
            contact.prop == -1 && contact.depth > Self::HUNG_INTO && way.dot(contact.normal) < 0.0
        })
    }

    /// As a climb out of the sea does; lets go where the deck is gone.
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

    /// The shove or crate that put it in the sea no longer counts.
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
