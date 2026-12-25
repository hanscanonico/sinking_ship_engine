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
    #[serde(default)]
    pub by: Vec<[f64; 3]>,
    /// By time: the degrees her stern has swung round, about the upright through the hinge.
    #[serde(default)]
    pub swings: Vec<[f64; 2]>,
}

impl Gape {
    /// Her pose with its halves as far apart as they are at `seconds`; as it is while she is whole.
    pub fn swung(&self, pose: &Arc<ShipPose>, seconds: f64) -> Arc<ShipPose> {
        if pose.pieces.len() < 2 {
            return Arc::clone(pose);
        }
        let [stern, bow] = [1, 2].map(|which| through(&self.by, which, seconds));
        let round = through(&self.swings, 1, seconds);
        let opened = stern != 0.0 || bow != 0.0;
        if !opened && round == 0.0 {
            return Arc::clone(pose);
        }
        let mut swung = ShipPose::clone(pose);
        if opened {
            // Parted before the match has her so: from here on she is drawn as her halves.
            swung.standing = vec![1, 2];
        }
        for (piece, (degrees, round)) in swung.pieces.iter_mut().zip([(stern, round), (-bow, 0.0)])
        {
            let mut half = ShipPose::clone(piece);
            half.transform = self.rounded(self.turned(half.transform, degrees), round);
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

    fn rounded(&self, half: Transform3D, degrees: f64) -> Transform3D {
        let stands = half * Vec3::new(self.hinge[0], self.hinge[1], 0.0);
        let turn = Basis::from_axis_angle(Vec3::new(0.0, 1.0, 0.0), degrees.to_radians());
        Transform3D::new(turn, stands - turn * stands) * half
    }
}

/// Smooth through one column of rows told by time, held before the first and after the last.
fn through<const N: usize>(rows: &[[f64; N]], which: usize, seconds: f64) -> f64 {
    let last = rows.len().saturating_sub(1);
    let after = rows.iter().position(|row| row[0] > seconds);
    let Some(to) = after.filter(|&to| to > 0) else {
        let held = after.map_or(last, |_| 0);
        return rows.get(held).map_or(0.0, |row| row[which]);
    };
    let from = to - 1;
    let (a, b) = (rows[from], rows[to]);
    let long = (b[0] - a[0]).max(1e-6);
    let t = (seconds - a[0]) / long;
    let slope = |at: usize| {
        if at == 0 || at == last {
            return 0.0;
        }
        let (before, next) = (rows[at - 1], rows[at + 1]);
        (next[which] - before[which]) / (next[0] - before[0]).max(1e-6)
    };
    let (out, into) = (slope(from) * long, slope(to) * long);
    let (t2, t3) = (t * t, t * t * t);
    a[which] * (2.0 * t3 - 3.0 * t2 + 1.0)
        + out * (t3 - 2.0 * t2 + t)
        + b[which] * (3.0 * t2 - 2.0 * t3)
        + into * (t3 - t2)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn gape() -> Gape {
        Gape {
            hinge: [-7.5, -20.0],
            by: vec![[1.0, 0.0, 0.0], [2.0, 4.0, 1.0], [3.0, 8.0, 2.0]],
            swings: Vec::new(),
        }
    }

    #[test]
    fn her_stern_swings_round_where_it_stands_and_no_piece_comes_back() {
        let round = Gape {
            hinge: [-70.0, 0.0],
            by: Vec::new(),
            swings: vec![[0.0, 0.0], [2.0, 90.0]],
        };
        let mut gone = ShipPose::clone(&broken());
        gone.standing = vec![1];
        let swung = round.swung(&Arc::new(gone), 2.0);
        let [stern, bow] = [0, 1].map(|half| swung.pieces[half].transform);
        let stands = Vec3::new(-70.0, 0.0, 0.0);
        assert!((stern * stands - stands).length() < 1e-9);
        let end = stern * Vec3::new(-139.0, 8.0, 0.0);
        assert!((end - Vec3::new(-70.0, 8.0, 69.0)).length() < 1e-9);
        assert_eq!(bow * stands, stands, "her bow is let be");
        assert_eq!(swung.standing, [1], "what is gone stays gone");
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
        let at = |seconds| [1, 2].map(|which| through(&gape().by, which, seconds));
        assert_eq!(at(0.0), [0.0, 0.0]);
        assert_eq!(at(9.0), [8.0, 2.0]);
        assert_eq!(at(2.0), [4.0, 1.0]);
    }

    #[test]
    fn a_whole_ship_has_nothing_to_part() {
        let whole = Arc::new(ShipPose::new(0.0, 0.0, 0.0, Transform3D::IDENTITY));
        assert!(Arc::ptr_eq(&whole, &gape().swung(&whole, 3.0)));
    }
}
