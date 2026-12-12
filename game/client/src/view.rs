//! The match drawn between its ticks: her body placed as her pose lies between the last two
//! ticks' poses, and the eye the local seat looks from. It reads what the ticks showed, nothing
//! live.

use crate::match_loop::{self, Seen};
use drawing::MeshBuilder;
use glam::{DMat3, DQuat, DVec3, Mat4, Quat, Vec3, Vec4};
use shoal_render::{Camera, DrawItem, MaterialDesc, MaterialHandle, MeshHandle, Renderer, Vertex};
use sim::player_state::PlayerBody;
use sim::transform3d::Transform3D;
use sim::{Basis, Faces};

/// How high a seat's eyes are over its feet where they have the room (MatchView.EyeHeight):
/// the sim's, which the soak's eye check and the layout's headroom test hold her to (ADR 0054).
pub const EYE_HEIGHT: f64 = sim::eye_clearance::EYE_HEIGHT;

/// A transform of hers (ship space to the world) as glam's double-precision parts.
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

/// A piece of her placed between two ticks (MatchView.Place): where it is and how it is turned.
pub fn place(then: &Seen, now: &Seen, piece: i32, alpha: f64) -> (DVec3, DQuat) {
    let (a_at, a_turn) = parts(&then.pose.of_piece(piece).transform);
    let (b_at, b_turn) = parts(&now.pose.of_piece(piece).transform);
    (a_at.lerp(b_at, alpha), a_turn.slerp(b_turn, alpha))
}

pub fn matrix(at: DVec3, turn: DQuat) -> Mat4 {
    Mat4::from_rotation_translation(turn.as_quat(), at.as_vec3())
}

/// The up of the floors a seat stands on, in the world between two ticks: her deck's as she
/// heels and trims, or its frame's where it stands on what was a wall.
pub fn deck_up(then: &Seen, now: &Seen, seat: usize, alpha: f64) -> Vec3 {
    let shown = &now.seats[seat];
    let (_, turn) = place(then, now, shown.piece, alpha);
    (turn * dvec(Faces::to_ship(shown.up) * sim::Vec3::new(0.0, 1.0, 0.0))).as_vec3()
}

/// A seat's feet and facing between two ticks, in its piece's ship space: drawn where it
/// was and is, unless it changed piece or frame, when it is drawn where it is now.
pub fn seat_between(then: &Seen, now: &Seen, seat: usize, alpha: f64) -> (DVec3, f64) {
    let (a, b) = (&then.seats[seat], &now.seats[seat]);
    if a.piece != b.piece || a.up != b.up {
        return (dvec(b.feet), b.facing);
    }
    let feet = dvec(a.feet).lerp(dvec(b.feet), alpha);
    let turn = sim::sim_math::SimMath::angle_difference(a.facing, b.facing);
    (feet, a.facing + turn * alpha)
}

/// How long the eye takes to go most of the way down to where it ducks, and most of the way
/// back up, in seconds: its ease's time constants (ADR 0079).
pub const DUCK_TIME: f64 = 0.07;
pub const RISE_TIME: f64 = 0.15;

/// How high over its feet the eye of a seat may stand between two ticks, and how high it
/// wants to (`Seen::eye_room`, `Seen::eye_wanted`). The lower of the two ticks' rooms: the way
/// between them is ducked for whichever end is lower, as the eye check tests it.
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

/// The height of the eye over its feet as it is drawn (ADR 0079): eased in time toward where
/// it wants to stand, and never over what it may: it goes under a deck's edge ducked already.
#[derive(Clone, Copy, Debug, Default)]
pub struct EyeDuck {
    /// The seat it was last drawn for, and how high: none before the first frame, or flying.
    drawn: Option<(usize, f64)>,
}

impl EyeDuck {
    /// The height to draw a seat's eye at, `dt` seconds after the last frame: where it wants
    /// to stand at once in a seat's first frame, else eased there, and at most `room`.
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

/// The eye of the local seat (MatchView.Look): `height` over its feet (`EYE_HEIGHT`, or ducked:
/// `EyeDuck`) as the world's up carries it, looking the way its wish turns it, across the
/// frame it stands in.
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
    let hold = if seat as i32 == now.eyes {
        now.eye_hold
    } else {
        1.0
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

/// The ghost's eye (MatchView.Look over GhostWalk.Feet): `EYE_HEIGHT` over its feet on its
/// piece as drawn now, held this side of a wall by its own surfaces, looking along its own look.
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

/// An eye `height` over feet in the frame `up` of a piece placed at `(at, turn)`, as the world's
/// up carries it, `hold` of its lean off the body's upright kept (`Seen::eye_hold`).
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
        // Held this side of a wall: back toward its body's upright.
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

/// Whether Tab may take the eye out of a seat's eyes to fly free: not while the player has a dry
/// seat here, which would be left standing still till it drowned. A watcher or a seat out may,
/// and a free eye may always come back. `local` is the body of the seat played here, if any.
pub fn may_fly_free(free: bool, local: Option<PlayerBody>) -> bool {
    free || local.is_none_or(|body| body == PlayerBody::Out)
}

/// The stand-in figures: a body and a nose to show which way it faces, a paint for each
/// seat.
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

    /// Every seat still in the match but `hidden` (the one whose eyes the view looks from).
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
mod tests {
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

    /// A duck stepped `frames` times over `seconds` toward a height it wants, with room to stand.
    fn stepped(mut duck: EyeDuck, wanted: f64, seconds: f64, frames: usize) -> f64 {
        let mut height = 0.0;
        for _ in 0..frames {
            height = duck.step(0, EYE_HEIGHT, wanted, seconds / frames as f64);
        }
        height
    }

    /// A duck standing at a height.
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

    /// A tick's view of one seat on a piece of her as she floats level, the eyes in a seat,
    /// with so much room for its eye.
    fn seen(eyes: i32, piece: i32, room: f64, wanted: f64) -> Seen {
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
        // Heeled 30 degrees, the world's up carries it less up its own upright: standing it
        // is 1.39 up it already, and ducks only for less room than that.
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
