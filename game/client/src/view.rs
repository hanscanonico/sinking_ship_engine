//! The match drawn between its ticks (C#'s MatchView, its first part): her body placed as her
//! pose lies, drawn between the last two ticks' poses; each seat a stand-in figure on its
//! feet, turned its way, until C5's figures land; and the eye the local seat looks from. It
//! reads what the loop's ticks showed and nothing live.

use crate::match_loop::{self, Seen};
use drawing::MeshBuilder;
use glam::{DMat3, DQuat, DVec3, Mat4, Quat, Vec3, Vec4};
use shoal_render::{Camera, DrawItem, MaterialDesc, MaterialHandle, MeshHandle, Renderer, Vertex};
use sim::player_state::PlayerBody;
use sim::transform3d::Transform3D;
use sim::{Basis, Faces};

/// How high a seat's eyes are over its feet (MatchView.EyeHeight): the sim's, which the
/// soak's eye check and the layout's headroom test hold her to (ADR 0054).
pub const EYE_HEIGHT: f64 = sim::eye_clearance::EYE_HEIGHT;

/// A transform of hers (ship space to the world) as glam's double-precision parts.
pub fn parts(t: &Transform3D) -> (DVec3, DQuat) {
    (
        dvec(t.origin),
        DQuat::from_mat3(&dmat(&t.basis)).normalize(),
    )
}

fn dvec(v: sim::Vec3) -> DVec3 {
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

/// The eye of the local seat (MatchView.Look): over its feet, looking the way its wish
/// turns it, across the frame it stands in.
pub fn eye(then: &Seen, now: &Seen, seat: usize, yaw: f64, pitch: f64, alpha: f64) -> Camera {
    let up = now.seats[seat].up;
    let piece = now.seats[seat].piece;
    let (at, turn) = place(then, now, piece, alpha);
    let (feet, _) = seat_between(then, now, seat, alpha);
    let ahead = turn * dvec(match_loop::ahead(up, yaw));
    let mut eye = at + turn * feet + DVec3::Y * EYE_HEIGHT;
    if seat as i32 == now.eyes && now.eye_hold < 1.0 {
        // Held this side of a wall (`Seen::eye_hold`): back toward its body's upright.
        let body_up = turn * dvec(Faces::to_ship(up) * sim::Vec3::new(0.0, 1.0, 0.0));
        let rise = (eye - (at + turn * feet)).dot(body_up);
        let upright = at + turn * feet + body_up * rise;
        eye = upright + (eye - upright) * now.eye_hold;
    }
    let flat = DVec3::new(ahead.x, 0.0, ahead.z).normalize_or(DVec3::X);
    let look = flat * pitch.cos() + DVec3::Y * pitch.sin();
    let mut camera = Camera::look_at(eye.as_vec3(), (eye + look).as_vec3());
    camera.near = drawing::eye::NEAR;
    camera
}

/// Whether Tab may take the eye out of a seat's eyes to fly free: not while the player has a
/// dry seat of their own in this match, whose keys and mouse the free eye would take, leaving
/// it standing where it was, still, till it drowned (the replay of 2026-12-09, 04:44 on). A
/// watcher (a replay's too: no seat of its own), a seat out of the match, may; and a free eye
/// may always come back. `local` is the body of the seat played here, if any.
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
}
