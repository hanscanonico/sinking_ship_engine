//! Her halves swung apart where she broke, wider than the match ever has them (ADR 0399).

use serde::Deserialize;
use sim::basis::Basis;
use sim::ship_pose::ShipPose;
use sim::transform3d::Transform3D;
use sim::vec3::Vec3;
use std::sync::Arc;

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Gape {
    /// Along her, and up from her main deck.
    pub hinge: [f64; 2],
    /// By time: the degrees her stern has fallen back, and her bow gone down.
    pub by: Vec<[f64; 3]>,
}

impl Gape {
    /// Her pose with its halves as far apart as they are at `seconds`; as it is while she is whole.
    pub fn swung(&self, pose: &Arc<ShipPose>, seconds: f64) -> Arc<ShipPose> {
        if pose.pieces.len() < 2 {
            return Arc::clone(pose);
        }
        let [stern, bow] = self.degrees(seconds);
        if stern == 0.0 && bow == 0.0 {
            return Arc::clone(pose);
        }
        let mut swung = ShipPose::clone(pose);
        // Parted before the match has her so: from here on she is drawn as her halves.
        swung.standing = vec![1, 2];
        for (piece, degrees) in swung.pieces.iter_mut().zip([stern, -bow]) {
            let mut half = ShipPose::clone(piece);
            half.transform = self.turned(half.transform, degrees);
            half.standing.clone_from(&swung.standing);
            *piece = Arc::new(half);
        }
        Arc::new(swung)
    }

    fn turned(&self, half: Transform3D, degrees: f64) -> Transform3D {
        let hinge = Vec3::new(self.hinge[0], self.hinge[1], 0.0);
        let turn = Basis::from_axis_angle(Vec3::new(0.0, 0.0, 1.0), degrees.to_radians());
        half * Transform3D::new(turn, hinge - turn * hinge)
    }

    /// Smooth through its points, held before the first and after the last.
    fn degrees(&self, seconds: f64) -> [f64; 2] {
        let last = self.by.len().saturating_sub(1);
        let after = self.by.iter().position(|point| point[0] > seconds);
        let Some(to) = after.filter(|&to| to > 0) else {
            let held = after.map_or(last, |_| 0);
            return self
                .by
                .get(held)
                .map_or([0.0; 2], |point| [point[1], point[2]]);
        };
        let from = to - 1;
        let (a, b) = (self.by[from], self.by[to]);
        let long = (b[0] - a[0]).max(1e-6);
        let t = (seconds - a[0]) / long;
        let slope = |at: usize, which: usize| {
            if at == 0 || at == last {
                return 0.0;
            }
            let (before, next) = (self.by[at - 1], self.by[at + 1]);
            (next[which] - before[which]) / (next[0] - before[0]).max(1e-6)
        };
        [1, 2].map(|which| {
            let (out, into) = (slope(from, which) * long, slope(to, which) * long);
            let (t2, t3) = (t * t, t * t * t);
            a[which] * (2.0 * t3 - 3.0 * t2 + 1.0)
                + out * (t3 - 2.0 * t2 + t)
                + b[which] * (3.0 * t2 - 2.0 * t3)
                + into * (t3 - t2)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn gape() -> Gape {
        Gape {
            hinge: [-7.5, -20.0],
            by: vec![[1.0, 0.0, 0.0], [2.0, 4.0, 1.0], [3.0, 8.0, 2.0]],
        }
    }

    fn broken() -> Arc<ShipPose> {
        let level = || ShipPose::new(0.0, 0.0, 0.0, Transform3D::IDENTITY);
        let mut pose = level();
        pose.pieces = vec![Arc::new(level()), Arc::new(level())];
        Arc::new(pose)
    }

    #[test]
    fn her_stern_falls_back_her_bow_goes_down_and_her_keel_holds() {
        let swung = gape().swung(&broken(), 3.0);
        let [stern, bow] = [0, 1].map(|half| swung.pieces[half].transform);
        let keel = Vec3::new(-7.5, -20.0, 0.0);
        for half in [stern, bow] {
            assert!((half * keel - keel).length() < 1e-9);
        }
        assert!((stern * Vec3::new(-139.0, 0.0, 0.0)).y < -15.0);
        assert!((bow * Vec3::new(130.0, 0.0, 0.0)).y < -4.0);
        let deck = Vec3::new(-7.5, 10.0, 0.0);
        assert!((bow * deck).x - (stern * deck).x > 5.0, "her decks part");
        assert_eq!(swung.standing, [1, 2], "she is her halves");
    }

    #[test]
    fn she_is_whole_till_it_opens() {
        let before = broken();
        assert!(Arc::ptr_eq(&before, &gape().swung(&before, 0.5)));
    }

    #[test]
    fn it_is_held_before_its_first_point_and_after_its_last() {
        assert_eq!(gape().degrees(0.0), [0.0, 0.0]);
        assert_eq!(gape().degrees(9.0), [8.0, 2.0]);
        assert_eq!(gape().degrees(2.0), [4.0, 1.0]);
    }

    #[test]
    fn a_whole_ship_has_nothing_to_part() {
        let whole = Arc::new(ShipPose::new(0.0, 0.0, 0.0, Transform3D::IDENTITY));
        assert!(Arc::ptr_eq(&whole, &gape().swung(&whole, 3.0)));
    }
}
