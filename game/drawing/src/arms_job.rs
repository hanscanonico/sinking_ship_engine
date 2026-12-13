//! A seat's own hands closing, in muscle values (-1 to 1 of a joint's range) and joint degrees.

pub(crate) const CURLED: f32 = -1.0;
/// Long, with a little of a relaxed hand's curl.
pub(crate) const OPEN: f32 = 0.5;

/// Swung across the fist's front, over the index finger.
pub(crate) const THUMB_TUCKED: f32 = 1.0;

/// Index to little, knuckle out: each joint less, each finger more, so the fist's front slopes.
pub(crate) const FIST_JOINTS: [[f32; 3]; 4] = [
    [92.0, 90.0, 60.0],
    [94.0, 92.0, 62.0],
    [96.0, 94.0, 64.0],
    [98.0, 96.0, 66.0],
];

/// The knuckle leads and the end joint follows, so a closing hand rolls in from the root.
pub(crate) const CLOSING_LEAD: [f32; 3] = [0.0, 0.1, 0.2];

/// Thumb to little: the ring and little come in toward the thumb's root, as a fist's do.
pub(crate) const CONVERGE: [f32; 5] = [0.0, 0.0, 0.0, 0.25, 0.5];

pub(crate) const OPEN_JOINTS: [f32; 3] = [10.0, 10.0, 5.0];

/// The thumb's knuckle and end, past the rig's own; an open hand's thumb is the rig's.
pub(crate) const THUMB_JOINTS: [f32; 2] = [35.0, 45.0];

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Finger {
    pub curl: f32,
    pub aside: f32,
}

/// Spread fans index and thumb one way, ring and little the other.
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

fn closed(curl: f32) -> f32 {
    ((OPEN - curl) / (OPEN - CURLED)).clamp(0.0, 1.0)
}

/// None at curl 1 (straight), `OPEN_JOINTS` at `OPEN`, the fist at `CURLED`.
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
            assert!(joints[0] > joints[1] && joints[1] > joints[2], "{joints:?}");
            assert!((80.0..=100.0).contains(&joints[0]), "{joints:?}");
            assert!((80.0..=105.0).contains(&joints[1]), "{joints:?}");
            assert!((45.0..=80.0).contains(&joints[2]), "{joints:?}");
            // Turned back on itself, not round past its palm into a coil.
            let fist: f32 = joints.iter().sum();
            assert!((220.0..=270.0).contains(&fist), "{fist}");
            if finger > 0 {
                let before: f32 = FIST_JOINTS[finger - 1].iter().sum();
                assert!(fist > before, "{finger}: {fist} {before}");
            }
        }
    }

    #[test]
    fn a_closing_finger_rolls_in_from_its_knuckle() {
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
