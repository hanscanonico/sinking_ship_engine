//! Which way a loose thing is drawn turning as it slides: by where it was struck (ADR 0383).

use glam::Vec3;
use sim::snapshot_field::{field, SnapValue, Snapshot};
use sim::vec3::Vec3 as SimVec3;
use std::sync::Arc;

/// Metres from its place within which it is seen starting; past it, it was moved unseen.
const STARTING: f32 = 0.3;
/// Metres from its middle within which a body is what struck it, and over or under its foot.
const STRUCK_WITHIN: f32 = 1.6;
const STRUCK_HEIGHT: f32 = 1.5;
/// Metres off its middle under which a blow is straight and turns it neither way.
const STRAIGHT: f32 = 0.04;

/// 1 about up by the right hand, -1 the other way.
#[derive(Default)]
pub struct Hands {
    hands: Vec<Option<f64>>,
}

/// Where nobody struck it: neighbours turn apart.
pub fn by_index(index: usize) -> f64 {
    if index.is_multiple_of(2) {
        1.0
    } else {
        -1.0
    }
}

pub fn seats(snapshot: &Snapshot) -> &[Arc<Snapshot>] {
    match snapshot.get("seats") {
        Some(SnapValue::Records(seats)) => seats,
        _ => &[],
    }
}

fn place(entry: &Snapshot) -> Vec3 {
    crate::axes::point(field(entry, "pos").as_vec3())
}

fn level(v: Vec3) -> Vec3 {
    Vec3::new(v.x, 0.0, v.z)
}

impl Hands {
    /// Kept from its first move off its place until it stands there again; `else_hand` if unseen.
    pub fn of(
        &mut self,
        index: usize,
        home: SimVec3,
        (was, is): (&Snapshot, &Snapshot),
        seats: &[Arc<Snapshot>],
        else_hand: f64,
    ) -> f64 {
        if self.hands.len() <= index {
            self.hands.resize(index + 1, None);
        }
        let home = crate::axes::point(home);
        let (from, to) = (place(was), place(is));
        let off = |at: Vec3| level(at - home).length();
        if off(from) < 1e-4 && off(to) < 1e-4 {
            self.hands[index] = None;
            return else_hand;
        }
        *self.hands[index].get_or_insert_with(|| {
            let seen = off(from) < STARTING;
            let blow = || blow(from, to, seats);
            seen.then(blow).flatten().unwrap_or(else_hand)
        })
    }
}

/// From the body nearest behind it: the side of its middle it was struck on.
fn blow(from: Vec3, to: Vec3, seats: &[Arc<Snapshot>]) -> Option<f64> {
    let sent = level(to - from).try_normalize()?;
    let struck = seats
        .iter()
        .map(|seat| place(seat) - from)
        .filter(|off| off.y.abs() < STRUCK_HEIGHT && off.dot(sent) < 0.0)
        .map(level)
        .filter(|off| off.length() < STRUCK_WITHIN)
        .min_by(|a, b| a.length_squared().total_cmp(&b.length_squared()))?;
    let round = struck.cross(sent).y;
    (round.abs() > STRAIGHT).then(|| f64::from(round.signum()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(x: f64, y: f64, z: f64) -> Arc<Snapshot> {
        let mut entry = Snapshot::new();
        entry.insert("pos".into(), SnapValue::Vec3(SimVec3::new(x, y, z)));
        Arc::new(entry)
    }

    #[test]
    fn it_turns_away_from_the_side_it_was_struck_on_and_keeps_to_it() {
        let stood = SimVec3::new(12.0, 4.0, -2.0);
        let near = |x: f64, y: f64, z: f64| at(stood.x + x, stood.y + y, stood.z + z);
        let (home, sent) = (near(0.0, 0.0, 0.0), near(0.1, 0.0, 0.0));
        let turned =
            |seat: Arc<Snapshot>| Hands::default().of(0, stood, (&home, &sent), &[seat], 0.0);
        let (left, right) = (turned(near(-0.7, 0.0, -0.2)), turned(near(-0.7, 0.0, 0.2)));
        assert_eq!(left, -right);
        // Pushed along +X at a side, its near edge goes with the push.
        let side = crate::axes::point(SimVec3::new(0.0, 0.0, 0.2));
        let carried = glam::Quat::from_rotation_y(0.1 * right as f32) * side - side;
        assert!(carried.x > 0.0, "{carried}");

        assert_eq!(turned(near(-0.7, 0.0, 0.01)), 0.0, "struck straight");
        assert_eq!(turned(near(0.7, 0.0, 0.2)), 0.0, "a body ahead of it");
        assert_eq!(turned(near(-0.7, 3.0, 0.2)), 0.0, "on the deck above");
        assert_eq!(turned(near(-2.5, 0.0, 0.2)), 0.0, "too far to strike");

        let mut hands = Hands::default();
        let far = near(2.0, 0.0, 0.0);
        let by_left = [near(-0.7, 0.0, -0.2)];
        let by_right = [near(-0.7, 0.0, 0.2)];
        assert_eq!(hands.of(3, stood, (&home, &sent), &by_left, 0.0), left);
        assert_eq!(
            hands.of(3, stood, (&sent, &far), &by_right, 0.0),
            left,
            "kept"
        );
        assert_eq!(
            hands.of(3, stood, (&home, &home), &by_right, 0.0),
            0.0,
            "put back"
        );
        assert_eq!(hands.of(3, stood, (&home, &sent), &by_right, 0.0), right);
        let beside = [near(1.3, 0.0, 0.2)];
        assert_eq!(
            hands.of(4, stood, (&far, &near(2.1, 0.0, 0.0)), &beside, 0.0),
            0.0,
            "unseen"
        );
    }
}
