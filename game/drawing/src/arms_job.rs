//! How a seat's own hands close (Unity's `ArmsJob`, the pass over its figure's pose that put
//! each hand at its wrist's place by the humanoid's own reach and set its fingers' muscles).
//! The reach itself — each wrist to `ArmPose`'s place and turn, its elbow toward
//! `first_person_arms::hint` — is the client's two-bone solve on its skeleton
//! (`arm_poses::elbow` is the same solve); here are the fingers: how far each curls and swings
//! aside, as Unity's muscle values (-1…1 of a joint's range), and the turn past the rig's own
//! fist each finger joint closes by.

/// The finger muscle's value of a finger curled into a fist, and of one held open: long, with a
/// little of a relaxed hand's curl.
pub const CURLED: f32 = -1.0;
pub const OPEN: f32 = 0.5;

/// The thumb's spread muscle in a fist: swung across its front, over the index finger.
pub const THUMB_TUCKED: f32 = 1.0;

/// Degrees each joint of a finger closes past the rig's own fist (`FirstPersonArms.FistBeyond`),
/// about the axis across the knuckles (`fingers × palm`), toward the palm.
pub const FIST_BEYOND: f32 = 28.0;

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

/// Degrees each joint of the four fingers closes past the rig's fist, for a hand so closed.
pub fn beyond(fist: f32) -> f32 {
    if fist <= 0.0 {
        0.0
    } else {
        FIST_BEYOND * fist
    }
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
        assert_eq!(beyond(0.0), 0.0);
    }
}
