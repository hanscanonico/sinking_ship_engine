//! Where a script puts the free eye, and the ways a seat is turned.

use crate::match_loop::{SeatSeen, Shown};
use sim::player_state::PlayerBody;

/// Radians either side of the way `face` looks: about what the eye shows across.
pub(super) const FACE_CONE: f64 = 0.45;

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

/// The yaw to seat `to`, or the way most others near stand; `None` with nobody on this piece.
pub(super) fn way_to(game: &Shown, me: &SeatSeen, to: Option<i32>) -> Option<f64> {
    let seats = (0..).zip(&game.now.seats);
    let others: Vec<sim::Vec3> = seats
        .filter(|(i, s)| {
            *i != game.local_seat
                && s.body != PlayerBody::Out
                && s.piece == me.piece
                && to.is_none_or(|to| *i == to)
        })
        .map(|(_, s)| sim::Faces::to_frame(me.up) * (s.feet - me.feet))
        .collect();
    if to.is_some() {
        return others.first().map(|o| o.z.atan2(o.x));
    }
    let range = game.now.bonuses.as_ref().map_or_else(
        || sim::bonus_rules::BonusRules::default().finder_seat_range,
        |rules| rules.finder_seat_range,
    );
    facing_most(&others, range)
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Place {
    /// Off her quarter, the whole of her in view (`--outside`'s).
    Outside,
    /// Eye and target in her space (metres; y up from her keel's line).
    At([f32; 3], [f32; 3]),
}

/// A seat not out, and the points in the world so far over its feet and ahead of it.
fn by_seat(game: &Shown, seat: i32) -> Option<(&SeatSeen, impl Fn(f64, f64) -> [f32; 3])> {
    let s = game.now.seats.get(usize::try_from(seat).ok()?)?;
    if s.body == PlayerBody::Out {
        return None;
    }
    let to_ship = sim::Faces::to_ship(s.up);
    let ahead = to_ship * sim::Vec3::new(s.facing.cos(), 0.0, s.facing.sin());
    let up = to_ship * sim::Vec3::new(0.0, 1.0, 0.0);
    let (at, turn) = crate::view::place(&game.now, &game.now, s.piece, 1.0);
    let feet = s.feet;
    let point = move |lift: f64, out: f64| {
        let p = feet + up * lift + ahead * out;
        (at + turn * crate::view::dvec(p)).as_vec3().to_array()
    };
    Some((s, point))
}

/// `metres` before its chest, looking at it.
pub(super) fn near_seat(game: &Shown, seat: i32, metres: f64) -> Option<Place> {
    let (s, point) = by_seat(game, seat)?;
    let chest = if s.body == PlayerBody::Swimming {
        0.4
    } else {
        1.25
    };
    Some(Place::At(point(chest + 0.15, metres), point(chest, 0.0)))
}

/// A `back` below 0 is before it, looking back at it.
pub(super) fn behind_seat(game: &Shown, seat: i32, back: f64, up: f64) -> Option<Place> {
    let (_, point) = by_seat(game, seat)?;
    let ahead = if back < 0.0 { 0.0 } else { 2.0 };
    Some(Place::At(point(1.25 + up, -back), point(1.0, ahead)))
}

/// Moved by her first piece's place across the sea only, not her height, heading or heel.
pub(super) fn afloat(game: Option<&Shown>, p: [f32; 3]) -> [f32; 3] {
    let Some(game) = game else {
        return p;
    };
    let (at, _) = crate::view::place(&game.now, &game.now, 0, 1.0);
    [p[0] + at.x as f32, p[1], p[2] + at.z as f32]
}

pub(super) fn wrap(a: f64) -> f64 {
    let tau = std::f64::consts::TAU;
    (a + std::f64::consts::PI).rem_euclid(tau) - std::f64::consts::PI
}
