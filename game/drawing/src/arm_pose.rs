//! Where the two hands of a seat's own arms are, as its eye has them: each wrist in metres from
//! the eye (x right, y up, z ahead: `eye + right * x + up * y + forward * z`), the way its
//! fingers point and its palm faces, how far it is closed (0 open, 1 a fist) and spread.

use glam::Vec3;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ArmPose {
    pub left_hand: Vec3,
    pub right_hand: Vec3,
    pub left_fingers: Vec3,
    pub right_fingers: Vec3,
    pub left_palm: Vec3,
    pub right_palm: Vec3,
    pub left_fist: f32,
    pub right_fist: f32,
    pub spread: f32,
}

/// Unity's `Vector3.normalized`: none for a vector too short to have a way.
pub fn normalized(v: Vec3) -> Vec3 {
    let length = v.length();
    if length > 1e-5 {
        v / length
    } else {
        Vec3::ZERO
    }
}

/// Unity's `Vector3.Slerp`: the way turned and the length eased, a share of the way.
pub fn slerp(from: Vec3, to: Vec3, share: f32) -> Vec3 {
    let share = share.clamp(0.0, 1.0);
    let (from_length, to_length) = (from.length(), to.length());
    if from_length < 1e-6 || to_length < 1e-6 {
        return from.lerp(to, share);
    }

    let (a, b) = (from / from_length, to / to_length);
    let angle = a.dot(b).clamp(-1.0, 1.0).acos();
    let length = from_length + (to_length - from_length) * share;
    if angle < 1e-5 {
        return a.lerp(b, share).normalize() * length;
    }

    let axis = a.cross(b);
    let axis = if axis.length_squared() > 1e-12 {
        axis.normalize()
    } else {
        a.any_orthonormal_vector()
    };
    (glam::Quat::from_axis_angle(axis, angle * share) * a) * length
}

impl ArmPose {
    /// The pose with its fingers' and palms' ways made unit (Unity's constructor).
    pub fn normalized(self) -> ArmPose {
        ArmPose {
            left_fingers: normalized(self.left_fingers),
            right_fingers: normalized(self.right_fingers),
            left_palm: normalized(self.left_palm),
            right_palm: normalized(self.right_palm),
            ..self
        }
    }

    /// A pose mirrored left for right across the middle of the view: the right hand's numbers
    /// from the left's.
    pub fn mirrored(
        left_hand: Vec3,
        left_fingers: Vec3,
        left_palm: Vec3,
        fist: f32,
        spread: f32,
    ) -> ArmPose {
        ArmPose {
            left_hand,
            right_hand: mirror(left_hand),
            left_fingers,
            right_fingers: mirror(left_fingers),
            left_palm,
            right_palm: mirror(left_palm),
            left_fist: fist,
            right_fist: fist,
            spread,
        }
        .normalized()
    }

    /// The way from one pose to another, a share of it: what is drawn while one move gives way
    /// to the next.
    pub fn lerp(from: &ArmPose, to: &ArmPose, share: f32) -> ArmPose {
        let s = share.clamp(0.0, 1.0);
        ArmPose {
            left_hand: from.left_hand.lerp(to.left_hand, s),
            right_hand: from.right_hand.lerp(to.right_hand, s),
            left_fingers: slerp(from.left_fingers, to.left_fingers, s),
            right_fingers: slerp(from.right_fingers, to.right_fingers, s),
            left_palm: slerp(from.left_palm, to.left_palm, s),
            right_palm: slerp(from.right_palm, to.right_palm, s),
            left_fist: from.left_fist + (to.left_fist - from.left_fist) * s,
            right_fist: from.right_fist + (to.right_fist - from.right_fist) * s,
            spread: from.spread + (to.spread - from.spread) * s,
        }
        .normalized()
    }

    /// The way from one pose to another a share of it, the share free to pass 1 for the hands'
    /// places (a strike reaching past its pose before it settles on it); their ways, their
    /// closing and their spread go no further than the pose.
    pub fn toward(from: &ArmPose, to: &ArmPose, share: f32) -> ArmPose {
        let held = ArmPose::lerp(from, to, share);
        ArmPose {
            left_hand: from.left_hand + (to.left_hand - from.left_hand) * share,
            right_hand: from.right_hand + (to.right_hand - from.right_hand) * share,
            ..held
        }
    }

    /// The same pose with both hands moved by so much each, as a stride swings them.
    pub fn swung(&self, left: Vec3, right: Vec3) -> ArmPose {
        ArmPose {
            left_hand: self.left_hand + left,
            right_hand: self.right_hand + right,
            ..*self
        }
    }
}

/// A left-hand vector as the right hand's: x across the middle of the view.
pub fn mirror(left: Vec3) -> Vec3 {
    Vec3::new(-left.x, left.y, left.z)
}
