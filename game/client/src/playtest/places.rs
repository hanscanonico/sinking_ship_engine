//! Where a script puts the free eye, and the ways a seat is turned.

use crate::match_loop::Shown;
use sim::player_state::PlayerBody;
use std::fmt::Write as _;

/// Radians either side of the way `face` looks: about what the eye shows across.
const FACE_CONE: f64 = 0.45;

/// `others` are offsets in the seat's frame; ties go to the nearer.
pub(super) fn facing_most(others: &[sim::Vec3], range: f64) -> Option<f64> {
    let near: Vec<(f64, f64)> = others
        .iter()
        .map(|o| (o.z.atan2(o.x), (o.x * o.x + o.z * o.z).sqrt()))
        .filter(|(_, d)| *d <= range && *d > 0.01)
        .collect();
    let score = |yaw: f64| {
        let held = near
            .iter()
            .filter(|(at, _)| wrap(at - yaw).abs() <= FACE_CONE);
        let (count, far) = held.fold((0, 0.0), |(n, sum), (_, d)| (n + 1, sum + d));
        (count, -far)
    };
    near.iter()
        .flat_map(|(at, _)| [*at, at - FACE_CONE * 0.9, at + FACE_CONE * 0.9])
        .max_by(|a, b| {
            let (sa, sb) = (score(*a), score(*b));
            sa.0.cmp(&sb.0).then(sa.1.total_cmp(&sb.1))
        })
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Place {
    /// Off her quarter, the whole of her in view (`--outside`'s).
    Outside,
    /// Eye and target in her space (metres; y up from her keel's line).
    At([f32; 3], [f32; 3]),
}

/// In the world.
pub(super) fn near_seat(game: &Shown, seat: i32, metres: f64) -> Option<Place> {
    let s = game.now.seats.get(usize::try_from(seat).ok()?)?;
    if s.body == PlayerBody::Out {
        return None;
    }
    let chest = if s.body == PlayerBody::Swimming {
        0.4
    } else {
        1.25
    };
    let to_ship = sim::Faces::to_ship(s.up);
    let ahead = to_ship * sim::Vec3::new(s.facing.cos(), 0.0, s.facing.sin());
    let up = to_ship * sim::Vec3::new(0.0, 1.0, 0.0);
    let at_chest = |lift: f64, out: f64| {
        sim::Vec3::new(
            s.feet.x + up.x * lift + ahead.x * out,
            s.feet.y + up.y * lift + ahead.y * out,
            s.feet.z + up.z * lift + ahead.z * out,
        )
    };
    let (at, turn) = crate::view::place(&game.now, &game.now, s.piece, 1.0);
    let world = |p: sim::Vec3| (at + turn * crate::view::dvec(p)).as_vec3().to_array();
    Some(Place::At(
        world(at_chest(chest + 0.15, metres)),
        world(at_chest(chest, 0.0)),
    ))
}

/// Moved by her first piece's place across the sea only, not her height, heading or heel.
pub(super) fn afloat(game: Option<&Shown>, p: [f32; 3]) -> [f32; 3] {
    let Some(game) = game else {
        return p;
    };
    let (at, _) = crate::view::place(&game.now, &game.now, 0, 1.0);
    [p[0] + at.x as f32, p[1], p[2] + at.z as f32]
}

pub(super) fn behind_seat(game: &Shown, seat: i32, back: f64, up: f64) -> Option<Place> {
    let s = game.now.seats.get(usize::try_from(seat).ok()?)?;
    if s.body == PlayerBody::Out {
        return None;
    }
    let to_ship = sim::Faces::to_ship(s.up);
    let ahead = to_ship * sim::Vec3::new(s.facing.cos(), 0.0, s.facing.sin());
    let upward = to_ship * sim::Vec3::new(0.0, 1.0, 0.0);
    let point = |lift: f64, out: f64| {
        sim::Vec3::new(
            s.feet.x + upward.x * lift + ahead.x * out,
            s.feet.y + upward.y * lift + ahead.y * out,
            s.feet.z + upward.z * lift + ahead.z * out,
        )
    };
    let (at, turn) = crate::view::place(&game.then, &game.now, s.piece, 1.0);
    let world = |p: sim::Vec3| (at + turn * crate::view::dvec(p)).as_vec3().to_array();
    let look = if back < 0.0 {
        point(1.0, 0.0)
    } else {
        point(1.0, 2.0)
    };
    Some(Place::At(world(point(1.25 + up, -back)), world(look)))
}

pub(super) fn wrap(a: f64) -> f64 {
    let tau = std::f64::consts::TAU;
    (a + std::f64::consts::PI).rem_euclid(tau) - std::f64::consts::PI
}
