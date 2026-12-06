//! An arm of two bones reached to a wrist's place (Unity's `ArmsJob`, its humanoid reach), and
//! a hand turned so its fingers point and its palm faces given ways: what the client does to
//! the skeleton of a seat's own arms (`first_person_arms`). All in one space, any: the turns
//! given are what the bones' turns in that space are put through.

use crate::arm_pose::normalized;
use crate::arm_poses;
use glam::{Mat3, Quat, Vec3};

/// The turns that reach an arm — its shoulder, elbow and wrist where they are — to a wrist's
/// place, its elbow bent toward a point: the upper arm's turn, and the forearm's after it (each
/// what its bone's turn is put through, in the space given). A place beyond the arm's reach is
/// reached toward as far as it goes.
pub fn reach(shoulder: Vec3, elbow: Vec3, wrist: Vec3, goal: Vec3, hint: Vec3) -> (Quat, Quat) {
    let upper = (elbow - shoulder).length();
    let fore = (wrist - elbow).length();
    if upper < 1e-5 || fore < 1e-5 {
        return (Quat::IDENTITY, Quat::IDENTITY);
    }

    let bent = arm_poses::elbow(shoulder, goal, hint - shoulder, upper, fore);
    let toward = goal - shoulder;
    let length = toward
        .length()
        .clamp((upper - fore).abs() + 1e-4, upper + fore - 1e-4);
    let reached = shoulder + normalized(toward) * length;
    let first = arc(elbow - shoulder, bent - shoulder);
    let second = arc(first * (wrist - elbow), reached - bent);
    (first, second)
}

/// The least turn from one way to another.
fn arc(from: Vec3, to: Vec3) -> Quat {
    let (from, to) = (normalized(from), normalized(to));
    if from == Vec3::ZERO || to == Vec3::ZERO {
        return Quat::IDENTITY;
    }
    Quat::from_rotation_arc(from, to)
}

/// The axes of a hand as its fingers point and its palm faces: the fingers, the palm made
/// square to them, and across them.
fn frame(fingers: Vec3, palm: Vec3) -> Option<Mat3> {
    let fingers = normalized(fingers);
    let palm = normalized(palm - fingers * palm.dot(fingers));
    if fingers == Vec3::ZERO || palm == Vec3::ZERO {
        return None;
    }
    Some(Mat3::from_cols(fingers, palm, fingers.cross(palm)))
}

/// The turn of a hand whose fingers point and palm faces so in its own bone (`own_fingers`,
/// `own_palm`) that brings them to point and face as wanted: its bone's turn in the space the
/// wanted ways are in. None where either pair has no way.
pub fn hand_turn(own_fingers: Vec3, own_palm: Vec3, fingers: Vec3, palm: Vec3) -> Option<Quat> {
    let own = frame(own_fingers, own_palm)?;
    let wanted = frame(fingers, palm)?;
    Some(Quat::from_mat3(&(wanted * own.transpose())).normalize())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: Vec3, b: Vec3) -> bool {
        (a - b).length() < 1e-3
    }

    #[test]
    fn an_arm_reaches_its_wrist_to_the_goal_its_elbow_bent_toward_the_hint() {
        let shoulder = Vec3::new(0.2, 1.4, 0.0);
        let elbow = shoulder + Vec3::new(0.0, -0.29, 0.0);
        let wrist = elbow + Vec3::new(0.0, -0.26, 0.0);
        let goal = Vec3::new(0.25, 1.3, 0.35);
        let hint = Vec3::new(0.3, 1.0, 0.1);
        let (first, second) = reach(shoulder, elbow, wrist, goal, hint);
        let bent = shoulder + first * (elbow - shoulder);
        let reached = bent + second * first * (wrist - elbow);
        assert!(close(reached, goal), "{reached} {goal}");
        assert!(
            ((bent - shoulder).length() - 0.29).abs() < 1e-4,
            "bones keep length"
        );
        // The elbow lies on the hint's side of the line from shoulder to wrist.
        let along = (goal - shoulder).normalize();
        let side = |p: Vec3| (p - shoulder) - along * (p - shoulder).dot(along);
        assert!(side(bent).dot(side(hint)) > 0.0);
    }

    #[test]
    fn a_goal_out_of_reach_is_reached_toward() {
        let shoulder = Vec3::ZERO;
        let elbow = Vec3::new(0.0, -0.3, 0.0);
        let wrist = Vec3::new(0.0, -0.6, 0.0);
        let (first, second) = reach(
            shoulder,
            elbow,
            wrist,
            Vec3::new(0.0, 0.0, 5.0),
            Vec3::NEG_Y,
        );
        let bent = first * elbow;
        let reached = bent + second * first * (wrist - elbow);
        assert!(reached.z > 0.59 && reached.x.abs() < 1e-3, "{reached}");
    }

    #[test]
    fn a_hand_is_turned_to_point_and_face_as_wanted() {
        let turn = hand_turn(Vec3::X, Vec3::NEG_Y, Vec3::Z, Vec3::X).unwrap();
        assert!(close(turn * Vec3::X, Vec3::Z));
        assert!(close(turn * Vec3::NEG_Y, Vec3::X));
        assert!(hand_turn(Vec3::ZERO, Vec3::Y, Vec3::Z, Vec3::X).is_none());
    }
}
