//! How a seat's own hands close (Unity's `ArmsJob`, the pass over its figure's pose that put
//! each hand at its wrist's place by the humanoid's own reach and set its fingers' muscles).
//! The reach itself — each wrist to `ArmPose`'s place and turn, its elbow toward
//! `first_person_arms::hint` — is the client's two-bone solve on its skeleton
//! (`arm_poses::elbow` is the same solve); here are the fingers: how far each curls and swings
//! aside, as Unity's muscle values (-1…1 of a joint's range), and the degrees each joint of
//! theirs is bent by at a curl.

/// The finger muscle's value of a finger curled into a fist, and of one held open: long, with a
/// little of a relaxed hand's curl.
pub const CURLED: f32 = -1.0;
pub const OPEN: f32 = 0.5;

/// The thumb's spread muscle in a fist: swung across its front, over the index finger.
pub const THUMB_TUCKED: f32 = 1.0;

/// Degrees each joint of a finger is bent by in a fist, from its knuckle out, each bone from
/// the one before it and the first from the hand's own line: the knuckle about square, the
/// middle joint past it, the end joint less, so the tip comes back onto the palm (its bones at
/// 85°, 185° and 250° from the hand's line, not round past it into a coil). Unity closed its
/// rig's fingers by its avatar's muscle ranges and then each joint 28° more
/// (`FirstPersonArms.FistBeyond`); here, with no avatar, a real fist's angles are given.
pub const FIST_JOINTS: [f32; 3] = [85.0, 100.0, 65.0];

/// The same of an open hand (`OPEN`): long, a little of a relaxed hand's curl.
pub const OPEN_JOINTS: [f32; 3] = [10.0, 10.0, 5.0];

/// Degrees the thumb's two outer joints (its knuckle and its end) are bent by in a fist past
/// the rig's own, onto the fingers' front; an open hand's thumb is the rig's.
pub const THUMB_JOINTS: [f32; 2] = [35.0, 45.0];

/// The fingers of a hand, in the humanoid's order.
pub const FINGERS: [&str; 5] = ["thumb", "index", "middle", "ring", "pinky"];

/// One finger as a hand so closed and so spread holds it: its three joints' curl (all one
/// value) and its swing aside, as muscle values.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Finger {
    pub curl: f32,
    pub aside: f32,
}

/// Each finger of a hand closed so far (0 open, 1 a fist) and spread so far: each curls from
/// open to its fist; the thumb as far, and swung in across the fist's front so it lies over the
/// index finger. Spread: the index and the thumb out one way, the ring and the little finger
/// the other.
pub fn fingers(fist: f32, spread: f32) -> [Finger; 5] {
    std::array::from_fn(|finger| {
        let curl = OPEN + (CURLED - OPEN) * fist.clamp(0.0, 1.0);
        let splay = match finger {
            0 | 1 => 1.0,
            2 => 0.0,
            _ => -1.0,
        };
        let aside = splay * spread * (1.0 - fist);
        Finger {
            curl,
            aside: if finger == 0 {
                aside + (THUMB_TUCKED - aside) * fist.clamp(0.0, 1.0)
            } else {
                aside
            },
        }
    })
}

/// How far from open to a fist a curl muscle is: 0 at `OPEN` (or straighter), 1 at `CURLED`.
fn closed(curl: f32) -> f32 {
    ((OPEN - curl) / (OPEN - CURLED)).clamp(0.0, 1.0)
}

/// Degrees each joint of one of the four fingers is bent by at a curl muscle: none at a muscle
/// of 1 (straight), an open hand's at `OPEN`, a fist's at `CURLED`, in proportion between.
pub fn closing(curl: f32) -> [f32; 3] {
    if curl >= OPEN {
        let share = ((1.0 - curl) / (1.0 - OPEN)).clamp(0.0, 1.0);
        OPEN_JOINTS.map(|joint| joint * share)
    } else {
        let share = closed(curl);
        std::array::from_fn(|joint| {
            OPEN_JOINTS[joint] + (FIST_JOINTS[joint] - OPEN_JOINTS[joint]) * share
        })
    }
}

/// Degrees the thumb's two outer joints are bent by past the rig's own at a curl muscle: none
/// open, `THUMB_JOINTS` in a fist.
pub fn thumb_closing(curl: f32) -> [f32; 2] {
    THUMB_JOINTS.map(|joint| joint * closed(curl))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_fist_curls_every_finger_and_tucks_the_thumb() {
        let fist = fingers(1.0, 1.0);
        assert!(fist.iter().all(|finger| finger.curl == CURLED));
        assert_eq!(fist[0].aside, THUMB_TUCKED);
        assert_eq!(fist[1].aside, 0.0, "no spread in a fist");
        let open = fingers(0.0, 1.0);
        assert!(open.iter().all(|finger| finger.curl == OPEN));
        assert_eq!(open[1].aside, 1.0);
        assert_eq!(open[2].aside, 0.0);
        assert_eq!(open[4].aside, -1.0);
    }

    #[test]
    fn a_fist_bends_each_joint_as_a_real_one_and_an_open_hand_a_little() {
        assert_eq!(closing(CURLED), FIST_JOINTS);
        assert_eq!(thumb_closing(CURLED), THUMB_JOINTS);
        assert_eq!(closing(1.0), [0.0; 3]);
        assert_eq!(closing(OPEN), OPEN_JOINTS);
        assert_eq!(thumb_closing(OPEN), [0.0; 2]);
        let half = closing((OPEN + CURLED) * 0.5);
        assert!((half[1] - (OPEN_JOINTS[1] + FIST_JOINTS[1]) * 0.5).abs() < 1e-4);
        assert!(
            OPEN_JOINTS.iter().all(|&joint| joint < 20.0),
            "{OPEN_JOINTS:?}"
        );
        // The whole finger turned back on itself, not round past its palm into a coil.
        let fist: f32 = FIST_JOINTS.iter().sum();
        assert!((220.0..=270.0).contains(&fist), "{fist}");
    }
}
