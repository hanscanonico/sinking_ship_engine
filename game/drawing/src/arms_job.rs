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

/// Degrees each joint of each of the four fingers is bent by in a fist (index, middle, ring,
/// little), from its knuckle out, each bone from the one before it and the first from the
/// hand's own line: each joint less than the one before, so the finger rolls into the palm
/// rather than hooking, the knuckle about square and the tip back onto the palm (an index's
/// bones at 92°, 182° and 242° from the hand's line, not round past it into a coil); and each
/// finger a little further than the one before it, so the little finger closes tightest and the
/// fist's front slopes back from the index the way a real one does. Unity closed its rig's
/// fingers by its avatar's muscle ranges and then each joint 28° more
/// (`FirstPersonArms.FistBeyond`); here, with no avatar, a real fist's angles are given.
pub const FIST_JOINTS: [[f32; 3]; 4] = [
    [92.0, 90.0, 60.0],
    [94.0, 92.0, 62.0],
    [96.0, 94.0, 64.0],
    [98.0, 96.0, 66.0],
];

/// How late each joint of a finger starts to close, a share of the way to a fist, from its
/// knuckle out: the knuckle leads and the end joint follows, so a closing hand rolls its
/// fingers in from the root.
pub const CLOSING_LEAD: [f32; 3] = [0.0, 0.1, 0.2];

/// How far each finger swings toward the index in a fist, as a spread muscle (thumb, index,
/// middle, ring, little): the ring and little fingers come in toward the thumb's root, as a
/// fist's fingers do.
pub const CONVERGE: [f32; 5] = [0.0, 0.0, 0.0, 0.25, 0.5];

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
/// the other; closed, the ring and little fingers drawn in toward the thumb (`CONVERGE`).
pub fn fingers(fist: f32, spread: f32) -> [Finger; 5] {
    let fist = fist.clamp(0.0, 1.0);
    std::array::from_fn(|finger| {
        let curl = OPEN + (CURLED - OPEN) * fist;
        let splay = match finger {
            0 | 1 => 1.0,
            2 => 0.0,
            _ => -1.0,
        };
        let aside = splay * spread * (1.0 - fist);
        Finger {
            curl,
            aside: if finger == 0 {
                aside + (THUMB_TUCKED - aside) * fist
            } else {
                aside + CONVERGE[finger] * fist
            },
        }
    })
}

/// How far from open to a fist a curl muscle is: 0 at `OPEN` (or straighter), 1 at `CURLED`.
fn closed(curl: f32) -> f32 {
    ((OPEN - curl) / (OPEN - CURLED)).clamp(0.0, 1.0)
}

/// Degrees each joint of one of the four fingers (0 the index … 3 the little finger) is bent by
/// at a curl muscle: none at a muscle of 1 (straight), an open hand's at `OPEN`, the finger's
/// fist at `CURLED`; between, each joint on its way as late as `CLOSING_LEAD` has it, eased in
/// and out.
pub fn closing(finger: usize, curl: f32) -> [f32; 3] {
    if curl >= OPEN {
        let share = ((1.0 - curl) / (1.0 - OPEN)).clamp(0.0, 1.0);
        OPEN_JOINTS.map(|joint| joint * share)
    } else {
        let share = closed(curl);
        let fist = FIST_JOINTS[finger.min(3)];
        std::array::from_fn(|joint| {
            let lead = CLOSING_LEAD[joint];
            let own = ((share - lead) / (1.0 - lead)).clamp(0.0, 1.0);
            let eased = own * own * (3.0 - 2.0 * own);
            OPEN_JOINTS[joint] + (fist[joint] - OPEN_JOINTS[joint]) * eased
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
        assert!(
            fist[4].aside > fist[3].aside && fist[3].aside > 0.0,
            "the ring and little fingers drawn in toward the thumb"
        );
        let open = fingers(0.0, 1.0);
        assert!(open.iter().all(|finger| finger.curl == OPEN));
        assert_eq!(open[1].aside, 1.0);
        assert_eq!(open[2].aside, 0.0);
        assert_eq!(open[4].aside, -1.0);
    }

    #[test]
    fn a_fist_bends_each_joint_as_a_real_one_and_an_open_hand_a_little() {
        for finger in 0..4 {
            assert_eq!(closing(finger, CURLED), FIST_JOINTS[finger]);
            assert_eq!(closing(finger, 1.0), [0.0; 3]);
            assert_eq!(closing(finger, OPEN), OPEN_JOINTS);
        }
        assert_eq!(thumb_closing(CURLED), THUMB_JOINTS);
        assert_eq!(thumb_closing(OPEN), [0.0; 2]);
        assert!(
            OPEN_JOINTS.iter().all(|&joint| joint < 20.0),
            "{OPEN_JOINTS:?}"
        );
        for (finger, joints) in FIST_JOINTS.iter().enumerate() {
            // Each joint bent less than the one before it, each within a real hand's range.
            assert!(joints[0] > joints[1] && joints[1] > joints[2], "{joints:?}");
            assert!((80.0..=100.0).contains(&joints[0]), "{joints:?}");
            assert!((80.0..=105.0).contains(&joints[1]), "{joints:?}");
            assert!((45.0..=80.0).contains(&joints[2]), "{joints:?}");
            // The whole finger turned back on itself, not round past its palm into a coil.
            let fist: f32 = joints.iter().sum();
            assert!((220.0..=270.0).contains(&fist), "{fist}");
            // Each finger a little further than the one before it, the index least.
            if finger > 0 {
                let before: f32 = FIST_JOINTS[finger - 1].iter().sum();
                assert!(fist > before, "{finger}: {fist} {before}");
            }
        }
    }

    #[test]
    fn a_closing_finger_rolls_in_from_its_knuckle() {
        // Half way to a fist the knuckle is further on its way than the middle joint, and that
        // than the end; each joint only ever closes, and all get there together.
        let half = closing(1, (OPEN + CURLED) * 0.5);
        let on = |joint: usize| {
            (half[joint] - OPEN_JOINTS[joint]) / (FIST_JOINTS[1][joint] - OPEN_JOINTS[joint])
        };
        assert!(on(0) > on(1) && on(1) > on(2), "{half:?}");
        assert!((on(0) - 0.5).abs() < 1e-4);
        let mut last = closing(1, OPEN);
        for at in 1..=20 {
            let curl = OPEN + (CURLED - OPEN) * at as f32 / 20.0;
            let now = closing(1, curl);
            for joint in 0..3 {
                assert!(now[joint] >= last[joint], "joint {joint} opened at {curl}");
            }
            last = now;
        }
        assert_eq!(last, FIST_JOINTS[1]);
    }
}
