//! The match drawn between its ticks, from what the ticks showed, nothing live.

use crate::match_loop::{self, Seen};
use drawing::MeshBuilder;
use glam::{DMat3, DQuat, DVec3, Mat4, Quat, Vec3, Vec4};
use shoal_render::{Camera, DrawItem, MaterialDesc, MaterialHandle, MeshHandle, Renderer, Vertex};
use sim::player_state::PlayerBody;
use sim::transform3d::Transform3D;
use sim::{Basis, Faces};
use std::ops::{Add, Mul, Sub};

/// MatchView.EyeHeight: the sim's, which the soak and the headroom test hold her to (ADR 0054).
pub const EYE_HEIGHT: f64 = sim::eye_clearance::EYE_HEIGHT;

pub fn parts(t: &Transform3D) -> (DVec3, DQuat) {
    (
        dvec(t.origin),
        DQuat::from_mat3(&dmat(&t.basis)).normalize(),
    )
}

pub fn dvec(v: sim::Vec3) -> DVec3 {
    DVec3::new(v.x, v.y, v.z)
}

fn dmat(b: &Basis) -> DMat3 {
    DMat3::from_cols(dvec(b.x()), dvec(b.y()), dvec(b.z()))
}

/// MatchView.Place.
pub fn place(then: &Seen, now: &Seen, piece: i32, alpha: f64) -> (DVec3, DQuat) {
    let (a_at, a_turn) = parts(&then.pose.of_piece(piece).transform);
    let (b_at, b_turn) = parts(&now.pose.of_piece(piece).transform);
    (a_at.lerp(b_at, alpha), a_turn.slerp(b_turn, alpha))
}

pub fn matrix(at: DVec3, turn: DQuat) -> Mat4 {
    Mat4::from_rotation_translation(turn.as_quat(), at.as_vec3())
}

/// The world up of a seat's floor: her deck's, or its frame's where it stands on what was a wall.
pub fn deck_up(then: &Seen, now: &Seen, seat: usize, alpha: f64) -> Vec3 {
    let shown = &now.seats[seat];
    let (_, turn) = place(then, now, shown.piece, alpha);
    (turn * dvec(Faces::to_ship(shown.up) * sim::Vec3::new(0.0, 1.0, 0.0))).as_vec3()
}

/// In its piece's ship space; where it is now alone once it changed piece or frame.
pub fn seat_between(then: &Seen, now: &Seen, seat: usize, alpha: f64) -> (DVec3, f64) {
    let (a, b) = (&then.seats[seat], &now.seats[seat]);
    if a.piece != b.piece || a.up != b.up {
        return (dvec(b.feet), b.facing);
    }
    let feet = dvec(a.feet).lerp(dvec(b.feet), alpha);
    let turn = sim::sim_math::SimMath::angle_difference(a.facing, b.facing);
    (feet, a.facing + turn * alpha)
}

/// The eye's ease down and back up: time constants in seconds (ADR 0079).
pub const DUCK_TIME: f64 = 0.07;
pub const RISE_TIME: f64 = 0.15;

/// The room and the wish between two ticks: the lower room, as the eye check tests the way.
pub fn eye_heights(then: &Seen, now: &Seen, seat: usize) -> (f64, f64) {
    if now.eyes != seat as i32 {
        return (EYE_HEIGHT, EYE_HEIGHT);
    }
    let (a, b) = (&then.seats[seat], &now.seats[seat]);
    let followed = then.eyes == now.eyes && a.piece == b.piece && a.up == b.up;
    let room = if followed {
        now.eye_room.min(then.eye_room)
    } else {
        now.eye_room
    };
    (room, now.eye_wanted.min(room))
}

/// Eased toward its wish but never over its room, so it reaches a deck's edge ducked (ADR 0079).
#[derive(Clone, Copy, Debug, Default)]
pub struct EyeDuck {
    /// None before the first frame, or flying.
    drawn: Option<(usize, f64)>,
}

impl EyeDuck {
    /// A seat's first frame stands where it wants at once.
    pub fn step(&mut self, seat: usize, room: f64, wanted: f64, dt: f64) -> f64 {
        let goal = wanted.min(room);
        let height = match self.drawn {
            Some((last, height)) if last == seat => {
                let time = if goal < height { DUCK_TIME } else { RISE_TIME };
                goal + (height - goal) * (-dt.max(0.0) / time).exp()
            }
            _ => goal,
        };
        let height = height.min(room);
        self.drawn = Some((seat, height));
        height
    }
}

/// The eye's ease over a step taken in a tick: its time constant in seconds (ADR 0269).
pub const STEP_TIME: f64 = 0.15;
/// Metres under which a rise in a tick is no step.
const STEP_LEAST: f64 = 0.005;

/// Metres a walking seat's feet rose in the tick by a step: nought on a ramp, in a fall, at a cut.
pub fn step_rise(then: &Seen, now: &Seen, seat: usize) -> f64 {
    let (a, b) = (&then.seats[seat], &now.seats[seat]);
    let walking = a.body == PlayerBody::Grounded && b.body == PlayerBody::Grounded;
    if !walking || a.sloped || b.sloped || a.piece != b.piece || a.up != b.up {
        return 0.0;
    }
    let rise = (Faces::to_frame(b.up) * (b.feet - a.feet)).y;
    let most = now.rules.step_height + STEP_LEAST;
    if (STEP_LEAST..=most).contains(&rise.abs()) {
        rise
    } else {
        0.0
    }
}

/// Metres a tick moved a seat across its floor beyond its speed from which it is a throw.
const THROW_LEAST: f64 = 0.1;
/// Metres over which it is a seat put elsewhere: a cut.
const THROW_MOST: f64 = 1.5;
/// Metres a second at most by which what is drawn nears its seat: what the sim puts a body out by.
const THROW_SPEED: f64 = sim::movement::Movement::PART_STEP / sim::ticks::Ticks::SECONDS_PER_TICK;

/// A tick's move of a seat beyond its speed, in her piece's space (ADR 0279).
pub fn throw(then: &Seen, now: &Seen, seat: usize) -> DVec3 {
    let (a, b) = (&then.seats[seat], &now.seats[seat]);
    let out = a.body == PlayerBody::Out || b.body == PlayerBody::Out;
    if out || b.carried || a.piece != b.piece || a.up != b.up {
        return DVec3::ZERO;
    }
    let moved = b.feet - a.feet;
    // Afloat over a rail or a deck's edge it is set on top at once, up to a metre higher (ADR 0375).
    let swims = a.body == PlayerBody::Swimming || b.body == PlayerBody::Swimming;
    // Beyond the speed it had or the speed it has: a shove gives its own after the tick's move.
    let beyond = |speed: sim::Vec3| {
        let off = Faces::to_frame(b.up) * (moved - speed * sim::ticks::Ticks::SECONDS_PER_TICK);
        sim::Vec3::new(off.x, if swims { off.y } else { 0.0 }, off.z)
    };
    let (had, has) = (beyond(a.vel), beyond(b.vel));
    let off = if had.length() < has.length() {
        had
    } else {
        has
    };
    if (THROW_LEAST..=THROW_MOST).contains(&off.length()) {
        dvec(Faces::to_ship(b.up) * off)
    } else {
        DVec3::ZERO
    }
}

/// What is drawn keeps its place as a tick moves its seat at once, then eases after it.
#[derive(Clone, Copy, Debug, Default)]
struct Ride<T> {
    /// The seat and tick followed, the share of the tick already drawn, and the tick's move.
    at: Option<(usize, i32, f64, T)>,
    /// What it is drawn from its place by.
    off: T,
}

impl<T> Ride<T>
where
    T: Copy + Default + Add<Output = T> + Sub<Output = T> + Mul<f64, Output = T>,
{
    /// What it is off by with this frame's share of the move, before and after its ease.
    fn step(&mut self, at: (usize, i32), moved: T, alpha: f64, dt: f64) -> (T, T) {
        let (seat, tick) = at;
        let taken = match self.at {
            Some((last, then, drawn, _)) if last == seat && then == tick => {
                moved * (alpha - drawn).max(0.0)
            }
            // The tick before's left over, then this one's so far.
            Some((last, then, drawn, before)) if last == seat && then + 1 == tick => {
                before * (1.0 - drawn) + moved * alpha
            }
            // A cut: where it stands, with nothing owed.
            _ => {
                self.off = T::default();
                T::default()
            }
        };
        self.at = Some((seat, tick, alpha, moved));
        // The move taken evenly over the frame, easing as it is taken: alike at any frame rate.
        let owed = self.off - taken;
        self.off = if dt > 0.0 {
            let kept = (-dt / STEP_TIME).exp();
            self.off * kept - taken * ((STEP_TIME / dt) * (1.0 - kept))
        } else {
            owed
        };
        (owed, self.off)
    }
}

/// The eye rides a step: it keeps its place as the feet take it, then eases after them.
#[derive(Clone, Copy, Debug, Default)]
pub struct StepEase {
    /// Metres the eye is drawn over its place; under it, negative.
    ride: Ride<f64>,
}

impl StepEase {
    /// Metres to add to the eye's height: `rise` the tick's step, `room` the most over and under.
    pub fn step(
        &mut self,
        at: (usize, i32),
        rise: f64,
        alpha: f64,
        dt: f64,
        room: (f64, f64),
    ) -> f64 {
        let (over, under) = room;
        let (_, eased) = self.ride.step(at, rise, alpha, dt);
        self.ride.off = eased.clamp(-under.max(0.0), over.max(0.0));
        self.ride.off
    }
}

/// What is drawn of a seat rides a throw (`throw`) as the eye a step: kept, then eased after.
#[derive(Clone, Copy, Debug, Default)]
pub struct ThrowEase {
    /// Metres it is drawn from its place, in her piece's space.
    ride: Ride<DVec3>,
}

impl ThrowEase {
    pub fn step(&mut self, at: (usize, i32), throw: DVec3, alpha: f64, dt: f64) -> DVec3 {
        let (owed, eased) = self.ride.step(at, throw, alpha, dt);
        let nearer = (eased - owed).clamp_length_max(THROW_SPEED * dt.max(0.0));
        self.ride.off = (owed + nearer).clamp_length_max(THROW_MOST);
        self.ride.off
    }
}

/// MatchView.Look.
pub fn eye(
    then: &Seen,
    now: &Seen,
    seat: usize,
    yaw: f64,
    pitch: f64,
    height: f64,
    alpha: f64,
) -> Camera {
    let up = now.seats[seat].up;
    let piece = now.seats[seat].piece;
    let (feet, _) = seat_between(then, now, seat, alpha);
    let hold = match seat as i32 {
        eyes if eyes != now.eyes => 1.0,
        eyes if eyes != then.eyes => now.eye_hold,
        _ => then.eye_hold + ((now.eye_hold - then.eye_hold) * alpha),
    };
    looking_from(
        place(then, now, piece, alpha),
        feet,
        up,
        (yaw, pitch),
        height,
        hold,
    )
}

/// The eye moved by metres of her piece's space, as a throw moved its seat (`ThrowEase`).
pub fn shifted(
    mut camera: Camera,
    then: &Seen,
    now: &Seen,
    seat: usize,
    by: (DVec3, f64),
) -> Camera {
    let (metres, alpha) = by;
    let (_, turn) = place(then, now, now.seats[seat].piece, alpha);
    camera.position += (turn * metres).as_vec3();
    camera
}

/// The eye moved along its body's upright, as a step moves its feet (`StepEase`).
pub fn raised(mut camera: Camera, then: &Seen, now: &Seen, seat: usize, by: (f64, f64)) -> Camera {
    let (metres, alpha) = by;
    let (_, turn) = place(then, now, now.seats[seat].piece, alpha);
    let upright = turn * dvec(Faces::to_ship(now.seats[seat].up) * sim::Vec3::UP);
    camera.position += (upright * metres).as_vec3();
    camera
}

/// MatchView.Look over GhostWalk.Feet, held this side of a wall by its own surfaces.
pub fn ghost_eye(
    then: &Seen,
    now: &Seen,
    walk: &mut drawing::ghost_walk::GhostWalk,
    (yaw, pitch): (f64, f64),
    alpha: f64,
) -> Camera {
    let (piece, up, feet) = (walk.piece(), walk.up().max(0), walk.feet());
    let pose = now.pose.of_piece(piece);
    // The world's up, so high, in her piece's ship space; then all in its frame (`eye_hold`).
    let world_up = pose.transform.basis.transposed() * sim::Vec3::UP;
    let to_frame = Faces::to_frame(up);
    let rise = world_up * sim::eye_clearance::reach((to_frame * world_up).y, EYE_HEIGHT);
    let framed = to_frame * feet;
    let wanted = to_frame * (feet + rise);
    let upright = sim::Vec3::new(framed.x, wanted.y, framed.z);
    let lean = upright.distance_to(wanted);
    let hold = if lean < 1e-3 {
        1.0
    } else {
        let here = walk.here();
        let held = drawing::eye_hold::held(&here.borrow(), &pose, framed, wanted);
        (upright.distance_to(held) / lean).clamp(0.0, 1.0)
    };
    let placed = place(then, now, piece, alpha);
    looking_from(placed, dvec(feet), up, (yaw, pitch), EYE_HEIGHT, hold)
}

/// Raised along the world's up; `hold` of its lean off the body's upright kept (`Seen::eye_hold`).
fn looking_from(
    (at, turn): (DVec3, DQuat),
    feet: DVec3,
    up: i32,
    (yaw, pitch): (f64, f64),
    height: f64,
    hold: f64,
) -> Camera {
    let ahead = turn * dvec(match_loop::ahead(up, yaw));
    let body_up = turn * dvec(Faces::to_ship(up) * sim::Vec3::new(0.0, 1.0, 0.0));
    let reach = sim::eye_clearance::reach(body_up.y, height);
    let mut eye = at + turn * feet + DVec3::Y * reach;
    if hold < 1.0 {
        let rise = (eye - (at + turn * feet)).dot(body_up);
        let upright = at + turn * feet + body_up * rise;
        eye = upright + (eye - upright) * hold;
    }
    let flat = DVec3::new(ahead.x, 0.0, ahead.z).normalize_or(DVec3::X);
    let look = flat * pitch.cos() + DVec3::Y * pitch.sin();
    let mut camera = Camera::look_at(eye.as_vec3(), (eye + look).as_vec3());
    camera.near = drawing::eye::NEAR;
    camera
}

/// Never off a dry seat of one's own, which would stand still till it drowned.
pub fn may_fly_free(free: bool, local: Option<PlayerBody>) -> bool {
    free || local.is_none_or(|body| body == PlayerBody::Out)
}

/// Stand-ins: a body and a nose to show which way it faces.
pub struct Figures {
    body: MeshHandle,
    nose: MeshHandle,
    paints: Vec<MaterialHandle>,
    dark: MaterialHandle,
}

impl Figures {
    pub fn new(r: &mut Renderer, seats: usize) -> Self {
        let mut b = MeshBuilder::new(2);
        b.cylinder(0, Vec3::ZERO, 0.28, 1.75, 16, false);
        b.cuboid(1, Vec3::new(0.18, 1.45, -0.08), Vec3::new(0.36, 1.6, 0.08));
        let (vertices, triangles) = b.to_mesh();
        let vertices: &[Vertex] = bytemuck::cast_slice(&vertices);
        let parts: Vec<&[u32]> = triangles.iter().map(|t| t.as_slice()).collect();
        let meshes = r.add_mesh_parts(vertices, &parts);
        let paints = (0..seats)
            .map(|seat| {
                let hue = seat as f32 / seats.max(1) as f32;
                let rgb = hue_rgb(hue);
                r.add_material(&MaterialDesc {
                    base_color: Vec4::new(rgb.x, rgb.y, rgb.z, 1.0),
                    roughness: 0.7,
                    ..Default::default()
                })
            })
            .collect();
        let dark = r.add_material(&MaterialDesc {
            base_color: Vec4::new(0.05, 0.05, 0.05, 1.0),
            roughness: 0.5,
            ..Default::default()
        });
        Self {
            body: meshes[0],
            nose: meshes[1],
            paints,
            dark,
        }
    }

    /// `hidden`: the seat whose eyes the view looks from.
    pub fn items(
        &self,
        then: &Seen,
        now: &Seen,
        alpha: f64,
        hidden: Option<usize>,
    ) -> Vec<DrawItem> {
        let mut items = Vec::new();
        for seat in 0..now.seats.len().min(then.seats.len()) {
            let shown = &now.seats[seat];
            if Some(seat) == hidden || shown.body == PlayerBody::Out {
                continue;
            }
            let (at, turn) = place(then, now, shown.piece, alpha);
            let (feet, facing) = seat_between(then, now, seat, alpha);
            let frame = Quat::from_mat3(&dmat(&Faces::to_ship(shown.up)).as_mat3());
            let placed = matrix(at, turn)
                * Mat4::from_translation(feet.as_vec3())
                * Mat4::from_quat(frame)
                * Mat4::from_rotation_y(-facing as f32);
            let paint = self.paints[seat % self.paints.len()];
            items.push(DrawItem::new(self.body, paint, placed));
            items.push(DrawItem::new(self.nose, self.dark, placed));
        }
        items
    }
}

fn hue_rgb(h: f32) -> Vec3 {
    let k = |n: f32| {
        let k = (n + h * 6.0) % 6.0;
        0.75 - 0.6 * (k.min(4.0 - k).clamp(0.0, 1.0))
    };
    Vec3::new(k(5.0), k(3.0), k(1.0))
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use sim::ship_pose::ShipPose;
    use std::sync::Arc;

    #[test]
    fn tab_never_takes_the_eye_from_a_dry_seat_of_ones_own() {
        for body in [
            PlayerBody::Grounded,
            PlayerBody::Airborne,
            PlayerBody::Swimming,
        ] {
            assert!(!may_fly_free(false, Some(body)), "{body:?}");
            // Back into its eyes, if a playtest freed it.
            assert!(may_fly_free(true, Some(body)), "{body:?}");
        }
        assert!(may_fly_free(false, Some(PlayerBody::Out)));
        assert!(may_fly_free(false, None), "a watcher, or a replay");
    }

    fn stepped(mut duck: EyeDuck, wanted: f64, seconds: f64, frames: usize) -> f64 {
        let mut height = 0.0;
        for _ in 0..frames {
            height = duck.step(0, EYE_HEIGHT, wanted, seconds / frames as f64);
        }
        height
    }

    fn standing(height: f64) -> EyeDuck {
        let mut duck = EyeDuck::default();
        duck.step(0, EYE_HEIGHT, height, 0.0);
        duck
    }

    #[test]
    fn the_eye_starts_where_it_wants_to_stand_and_eases_from_there() {
        let mut duck = EyeDuck::default();
        // A seat's first frame, however long it took: no ease from nowhere.
        assert_eq!(duck.step(0, EYE_HEIGHT, 1.4, 0.5), 1.4);
        // Up again: part of the way in a frame, nearly there in a second, never past.
        let frame = duck.step(0, EYE_HEIGHT, EYE_HEIGHT, 1.0 / 60.0);
        assert!(frame > 1.4 && frame < 1.45, "{frame}");
        let later = stepped(duck, EYE_HEIGHT, 1.0, 60);
        assert!(later > EYE_HEIGHT - 1e-3 && later <= EYE_HEIGHT, "{later}");
        // Another seat's eyes: a cut, where that one wants to stand.
        assert_eq!(duck.step(3, EYE_HEIGHT, 0.5, 1.0 / 60.0), 0.5);
    }

    #[test]
    fn the_eye_eases_alike_whatever_the_frame_rate() {
        for (from, to) in [(EYE_HEIGHT, 1.4), (0.5, EYE_HEIGHT)] {
            let slow = stepped(standing(from), to, 0.1, 3);
            let fast = stepped(standing(from), to, 0.1, 24);
            assert!((slow - fast).abs() < 1e-9, "{from} to {to}: {slow} {fast}");
            // Most of the way in its time: down faster than up.
            let time = if to < from { DUCK_TIME } else { RISE_TIME };
            let after = stepped(standing(from), to, time, 7);
            let share = (after - from) / (to - from);
            assert!((share - (1.0 - (-1.0f64).exp())).abs() < 1e-9, "{share}");
        }
        // A frame of no time, or of time gone backwards, moves nothing.
        assert_eq!(standing(1.6).step(0, EYE_HEIGHT, 1.4, 0.0), 1.6);
        assert_eq!(standing(1.6).step(0, EYE_HEIGHT, 1.4, -1.0), 1.6);
    }

    #[test]
    fn the_eye_is_never_drawn_over_the_room_it_has() {
        // Under a deck's edge between two frames, wanting to stand: down at once, no ease.
        let mut duck = standing(EYE_HEIGHT);
        assert_eq!(duck.step(0, 1.45, EYE_HEIGHT, 1.0 / 60.0), 1.45);
        // Out from under it: up eased, frame by frame, with no jump.
        let mut last = 1.45;
        for _ in 0..120 {
            let height = duck.step(0, EYE_HEIGHT, EYE_HEIGHT, 1.0 / 60.0);
            assert!(height >= last && height - last < 0.02, "{last} to {height}");
            last = height;
        }
        assert!(last > EYE_HEIGHT - 1e-3);
        // Wanting lower than it may stand (a crawler): to its room at once, eased down from it.
        assert_eq!(duck.step(0, 1.2, 0.5, 1.0 / 60.0), 1.2);
        let low = duck.step(0, 1.2, 0.5, 1.0 / 60.0);
        assert!(low < 1.2 && low > 0.5, "{low}");
    }

    /// One seat on a piece of her floating level.
    pub(crate) fn seen(eyes: i32, piece: i32, room: f64, wanted: f64) -> Seen {
        Seen {
            tick: 0,
            end_tick: -1,
            pose: Arc::new(ShipPose::new(0.0, 0.0, 0.0, Transform3D::IDENTITY)),
            seats: vec![match_loop::SeatSeen {
                piece,
                up: 0,
                feet: sim::Vec3::new(3.0, 2.0, 1.0),
                facing: 0.0,
                body: PlayerBody::Grounded,
                sloped: false,
                vel: sim::Vec3::ZERO,
                carried: false,
            }],
            snapshot: Arc::default(),
            hud: None,
            feed: Arc::default(),
            prompt: Arc::from(""),
            rules: Arc::default(),
            bonuses: None,
            config: None,
            ending: Default::default(),
            eyes,
            eye_hold: 1.0,
            eye_room: room,
            eye_wanted: wanted,
            events: Arc::from([]),
        }
    }

    /// A seat walked over a step of `rise` in tick 5, drawn at `fps`: the eye's height each frame.
    fn over_a_step(rise: f64, fps: f64, seconds: f64) -> Vec<f64> {
        let mut ease = StepEase::default();
        let room = (f64::INFINITY, f64::INFINITY);
        let frames = (seconds * fps).round() as usize;
        (0..=frames)
            .map(|frame| {
                let ticks = frame as f64 / fps * 30.0;
                let (tick, alpha) = (ticks.floor(), ticks.fract());
                let stepping = if tick == 5.0 { rise } else { 0.0 };
                let feet = if tick > 5.0 { rise } else { stepping * alpha };
                let dt = if frame == 0 { 0.0 } else { 1.0 / fps };
                feet + ease.step((0, tick as i32), stepping, alpha, dt, room)
            })
            .collect()
    }

    #[test]
    fn the_eye_eases_over_a_step_its_feet_take_in_a_tick() {
        for rise in [0.3, -0.3] {
            let eye = over_a_step(rise, 60.0, 1.0);
            let most = eye
                .windows(2)
                .map(|pair| (pair[1] - pair[0]) * rise.signum())
                .fold(0.0, f64::max);
            // The feet take 0.15 m a frame; the eye a fifth of it, and never back.
            assert!(most < 0.031, "{most}");
            assert!(eye
                .windows(2)
                .all(|pair| (pair[1] - pair[0]) * rise >= -1e-12));
            let last = eye[eye.len() - 1];
            assert!((last - rise).abs() < 2e-3, "{last}");
            // The same eye three tenths of a second in, at any frame rate.
            let at = |fps: f64| over_a_step(rise, fps, 0.3)[(0.3 * fps).round() as usize];
            assert!(
                (at(30.0) - at(240.0)).abs() < 2e-3,
                "{} {}",
                at(30.0),
                at(240.0)
            );
        }
    }

    #[test]
    fn the_eye_eases_within_its_room_and_cuts_with_the_eyes() {
        // Stepping down with something low over it: no higher than its room.
        let mut ease = StepEase::default();
        ease.step((0, 4), 0.0, 1.0, 0.0, (0.1, 1.0));
        let held = ease.step((0, 5), -0.3, 1.0, 1.0 / 30.0, (0.1, 1.0));
        assert_eq!(held, 0.1);
        // Another seat's eyes, or a tick far from the last: where it stands.
        assert_eq!(ease.step((1, 5), 0.3, 1.0, 1.0 / 30.0, (1.0, 1.0)), 0.0);
        let mut ease = StepEase::default();
        ease.step((0, 4), 0.0, 1.0, 0.0, (1.0, 1.0));
        assert!(ease.step((0, 5), 0.3, 1.0, 1.0 / 30.0, (1.0, 1.0)) < -0.2);
        assert_eq!(ease.step((0, 900), 0.3, 0.5, 1.0 / 30.0, (1.0, 1.0)), 0.0);
    }

    #[test]
    fn a_step_is_a_rise_in_a_tick_on_no_ramp() {
        let mut low = seen(0, 0, EYE_HEIGHT, EYE_HEIGHT);
        low.rules = Arc::new(sim::brawl_rules::BrawlRules {
            step_height: 0.35,
            ..Default::default()
        });
        let raised = |by: f64| {
            let mut high = low.clone();
            high.seats[0].feet.y += by;
            high
        };
        assert!((step_rise(&low, &raised(0.3), 0) - 0.3).abs() < 1e-9);
        assert!((step_rise(&raised(0.3), &low, 0) + 0.3).abs() < 1e-9);
        assert_eq!(step_rise(&low, &low, 0), 0.0);
        // More than a step: put there, not walked.
        assert_eq!(step_rise(&low, &raised(1.0), 0), 0.0);
        let mut ramp = raised(0.1);
        ramp.seats[0].sloped = true;
        assert_eq!(step_rise(&low, &ramp, 0), 0.0);
        assert_eq!(step_rise(&ramp, &low, 0), 0.0);
        let mut fallen = raised(-0.3);
        fallen.seats[0].body = PlayerBody::Airborne;
        assert_eq!(step_rise(&low, &fallen, 0), 0.0);
        let mut adrift = raised(0.3);
        adrift.seats[0].piece = 1;
        assert_eq!(step_rise(&low, &adrift, 0), 0.0);
    }

    #[test]
    fn a_throw_is_a_move_across_its_floor_beyond_the_speed_it_had_or_has() {
        let stood = seen(0, 0, EYE_HEIGHT, EYE_HEIGHT);
        let moved = |by: sim::Vec3, vel: sim::Vec3| {
            let mut next = stood.clone();
            next.seats[0].feet = next.seats[0].feet + by;
            next.seats[0].vel = vel;
            next
        };
        let side = sim::Vec3::new(0.0, 0.0, 0.3);
        let thrown = throw(&stood, &moved(side, sim::Vec3::ZERO), 0);
        assert!(
            (thrown - DVec3::new(0.0, 0.0, 0.3)).length() < 1e-9,
            "{thrown}"
        );
        // Walked there by its own speed, before the tick or after it: no throw.
        let walked = sim::Vec3::new(0.0, 0.0, 9.0);
        assert_eq!(throw(&stood, &moved(side, walked), 0), DVec3::ZERO);
        let mut walking = stood.clone();
        walking.seats[0].vel = walked;
        let stopped = moved(side, sim::Vec3::ZERO);
        assert_eq!(throw(&walking, &stopped, 0), DVec3::ZERO);
        // Too little to see, a seat put elsewhere, a step up, a scramble, another piece.
        let little = sim::Vec3::new(0.05, 0.0, 0.0);
        assert_eq!(
            throw(&stood, &moved(little, sim::Vec3::ZERO), 0),
            DVec3::ZERO
        );
        let far = sim::Vec3::new(2.0, 0.0, 0.0);
        assert_eq!(throw(&stood, &moved(far, sim::Vec3::ZERO), 0), DVec3::ZERO);
        let up = sim::Vec3::new(0.0, 0.3, 0.0);
        assert_eq!(throw(&stood, &moved(up, sim::Vec3::ZERO), 0), DVec3::ZERO);
        // Afloat, it is set on what it swims over: up and down count, but for its own rise.
        let mut afloat = moved(up, sim::Vec3::ZERO);
        afloat.seats[0].body = PlayerBody::Swimming;
        let lifted = throw(&stood, &afloat, 0);
        assert!(
            (lifted - DVec3::new(0.0, 0.3, 0.0)).length() < 1e-9,
            "{lifted}"
        );
        afloat.seats[0].vel = sim::Vec3::new(0.0, 9.0, 0.0);
        assert_eq!(throw(&stood, &afloat, 0), DVec3::ZERO);
        let mut carried = moved(side, sim::Vec3::ZERO);
        carried.seats[0].carried = true;
        assert_eq!(throw(&stood, &carried, 0), DVec3::ZERO);
        let mut adrift = moved(side, sim::Vec3::ZERO);
        adrift.seats[0].piece = 1;
        assert_eq!(throw(&stood, &adrift, 0), DVec3::ZERO);
    }

    #[test]
    fn what_is_drawn_eases_after_a_throw_and_ends_where_its_seat_is() {
        let throw = DVec3::new(0.3, 0.0, -0.2);
        let drawn = |fps: f64, seconds: f64| drawn_after(throw, fps, seconds);
        let places = drawn(60.0, 1.0);
        let most = farthest(&places);
        // The seat goes 0.18 m a frame; what is drawn a fifth of it.
        assert!(most < 0.037, "{most}");
        let last = places[places.len() - 1];
        assert!((last - throw).length() < 2e-3, "{last}");
        let at = |fps: f64| drawn(fps, 0.3)[(0.3 * fps).round() as usize];
        assert!((at(30.0) - at(240.0)).length() < 2e-3);
    }

    #[test]
    fn a_swimmer_set_a_metre_up_is_drawn_no_faster_than_a_body_is_put() {
        let lift = DVec3::new(0.0, 1.05, 0.0);
        for fps in [30.0, 60.0, 240.0] {
            let places = drawn_after(lift, fps, 1.2);
            let fastest = farthest(&places) * fps;
            assert!(fastest < THROW_SPEED + 1e-6, "{fastest} m/s at {fps}");
            let last = places[places.len() - 1];
            assert!((last - lift).length() < 0.01, "{last} at {fps}");
        }
        let at = |fps: f64| drawn_after(lift, fps, 0.5)[(0.5 * fps).round() as usize];
        assert!((at(30.0) - at(240.0)).length() < 0.02);
    }

    fn farthest(places: &[DVec3]) -> f64 {
        places
            .windows(2)
            .map(|pair| (pair[1] - pair[0]).length())
            .fold(0.0, f64::max)
    }

    /// Where a seat is drawn, frame by frame, that is thrown in the fifth tick.
    fn drawn_after(throw: DVec3, fps: f64, seconds: f64) -> Vec<DVec3> {
        let mut ease = ThrowEase::default();
        let frames = (seconds * fps).round() as usize;
        (0..=frames)
            .map(|frame| {
                let ticks = frame as f64 / fps * 30.0;
                let (tick, alpha) = (ticks.floor(), ticks.fract());
                let thrown = if tick == 5.0 { throw } else { DVec3::ZERO };
                let seat = if tick > 5.0 { throw } else { thrown * alpha };
                let dt = if frame == 0 { 0.0 } else { 1.0 / fps };
                seat + ease.step((0, tick as i32), thrown, alpha, dt)
            })
            .collect()
    }

    #[test]
    fn between_two_ticks_the_eye_has_the_lower_of_their_rooms() {
        let (stood, ducked) = (seen(0, 0, EYE_HEIGHT, EYE_HEIGHT), seen(0, 0, 1.45, 1.45));
        // Going under and coming out alike: the way between is ducked.
        assert_eq!(eye_heights(&stood, &ducked, 0), (1.45, 1.45));
        assert_eq!(eye_heights(&ducked, &stood, 0), (1.45, 1.45));
        assert_eq!(eye_heights(&stood, &stood, 0), (EYE_HEIGHT, EYE_HEIGHT));
        // It wants what the later tick wants, at most its room: a crawler's, or what is ahead.
        let crawling = seen(0, 0, 1.2, 0.5);
        assert_eq!(eye_heights(&stood, &crawling, 0), (1.2, 0.5));
        assert_eq!(eye_heights(&crawling, &ducked, 0), (1.2, 1.2));
        // Another seat's eyes the tick before, or another piece: only this tick's.
        assert_eq!(eye_heights(&seen(-1, 0, 1.0, 1.0), &stood, 0).0, EYE_HEIGHT);
        assert_eq!(eye_heights(&seen(0, 1, 1.0, 1.0), &stood, 0).0, EYE_HEIGHT);
        // Not the seat the eyes are in: it stands.
        let other = seen(1, 0, 1.0, 1.0);
        assert_eq!(eye_heights(&other, &other, 0), (EYE_HEIGHT, EYE_HEIGHT));
    }

    #[test]
    fn the_eye_is_drawn_as_high_over_its_feet_as_it_is_given() {
        let stood = seen(0, 0, EYE_HEIGHT, EYE_HEIGHT);
        let feet = Vec3::new(3.0, 2.0, 1.0);
        for height in [EYE_HEIGHT, 1.45, 0.5] {
            let camera = eye(&stood, &stood, 0, 0.0, 0.0, height, 1.0);
            let over = camera.position - feet;
            assert!((over - Vec3::Y * height as f32).length() < 1e-5, "{over}");
        }
        // Heeled 30 degrees, standing is 1.39 up its upright already: it ducks only below that.
        let mut heeled = stood;
        let heel = Basis::from_axis_angle(sim::Vec3::RIGHT, 30f64.to_radians());
        heeled.pose = Arc::new(ShipPose::new(
            0.0,
            0.0,
            30.0,
            Transform3D::new(heel, sim::Vec3::ZERO),
        ));
        let feet = (parts(&heeled.pose.transform).1 * DVec3::new(3.0, 2.0, 1.0)).as_vec3();
        for (height, along) in [
            (EYE_HEIGHT, 1.6),
            (1.45, 1.6),
            (1.2, 1.2 / 30f32.to_radians().cos()),
        ] {
            let camera = eye(&heeled, &heeled, 0, 0.0, 0.0, height, 1.0);
            let over = camera.position - feet;
            assert!((over - Vec3::Y * along).length() < 1e-4, "{height}: {over}");
        }
    }
}
