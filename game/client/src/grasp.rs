//! A hand of the film's people brought to what it holds, over what its clip does (ADR 0431).

use crate::extras::Grip;
use crate::people::{self, Bones};
use glam::{Mat3, Mat4, Quat, Vec3};
use shoal_asset::figure::{Figure, Trs};

/// Metres from a wrist to the middle of its palm.
const PALM: f32 = 0.085;
/// Of a hand's turn about its forearm, what the forearm takes.
const TWISTS: f32 = 0.5;

/// The middle of a palm, and its turn from one held up: fingers along +Y, looking to +Z.
#[derive(Clone, Copy, Debug, Default)]
pub struct Palm {
    pub at: Vec3,
    pub turn: Quat,
}

/// Over what those before it did with the hand.
#[derive(Clone, Debug)]
pub struct Reach {
    pub to: Toward,
    pub share: f32,
    /// The way its fingers go and the way it looks, in the space of what it holds; none its clip's.
    pub ways: Option<[Vec3; 2]>,
    /// The clip whose fingers it has.
    pub shape: Option<String>,
}

#[derive(Clone, Copy, Debug)]
pub enum Toward {
    /// Where its clip has it, its ways told in its breast's own space.
    Own,
    /// In the world.
    Point(Vec3),
    /// Of one stood before it: metres toward that thumb, along the fingers and out of the palm.
    Hand { of: usize, side: usize, off: Vec3 },
    /// Metres to that one's left, up and ahead of its breast's joint; of its own with none named.
    Breast { of: Option<usize>, off: Vec3 },
    /// The same of a mouth, as that head is held.
    Mouth { of: Option<usize>, off: Vec3 },
}

/// Its own places a hand may go to, each with its turn from rest.
#[derive(Clone, Copy, Debug)]
struct Own {
    palm: Palm,
    mouth: (Vec3, Quat),
    breast: (Vec3, Quat),
}

impl Toward {
    /// The place, and the turn of what is there.
    fn place(self, own: Own, stood: &[Grip]) -> Option<(Vec3, Quat)> {
        Some(match self {
            Toward::Own => (own.palm.at, own.breast.1),
            Toward::Point(at) => (at, Quat::IDENTITY),
            Toward::Mouth { of, off } => {
                let (at, turn) = match of {
                    Some(of) => stood.get(of).map(|held| (held.mouth, held.looks))?,
                    None => own.mouth,
                };
                (at + turn * off, turn)
            }
            Toward::Hand { of, side, off } => {
                let Palm { at, turn } = stood.get(of)?.palms[side];
                let thumb = if side == 0 { -off.x } else { off.x };
                (at + turn * off.with_x(thumb), turn)
            }
            Toward::Breast { of, off } => {
                let (at, turn) = match of {
                    Some(of) => stood.get(of)?.breast,
                    None => own.breast,
                };
                (at + turn * off, turn)
            }
        })
    }
}

fn facing(fingers: Vec3, palm: Vec3) -> Quat {
    let fingers = fingers.normalize_or(Vec3::Y);
    let palm = (palm - fingers * palm.dot(fingers)).normalize_or(fingers.any_orthonormal_vector());
    Quat::from_mat3(&Mat3::from_cols(fingers.cross(palm), fingers, palm))
}

/// Left, then right, in the figure's own space.
pub fn palms(bones: &Bones, globals: &[Mat4]) -> [Palm; 2] {
    let palm = |side: usize| {
        let (wrist, looks) = bones.wrist(side)?;
        let (_, turn, at) = globals[wrist].to_scale_rotation_translation();
        Some(Palm {
            at: at + turn * Vec3::Y * PALM,
            turn: facing(turn * Vec3::Y, turn * looks),
        })
    };
    [0, 1].map(|side| palm(side).unwrap_or_default())
}

/// Arms bent, wrists turned, fingers closed; `head` its joint and turn from rest, in its own space.
pub fn bring(
    (figure, bones): (&Figure, &Bones),
    (transform, head): (Mat4, (Vec3, Quat)),
    reaches: &[Vec<Reach>; 2],
    stood: &[Grip],
    pose: &mut [Trs],
) {
    if reaches.iter().all(Vec::is_empty) {
        return;
    }
    let skeleton = &figure.skeleton;
    let mut globals = Vec::new();
    people::globals_into(skeleton, pose, &mut globals);
    let (_, body, _) = transform.to_scale_rotation_translation();
    let back = transform.inverse();
    let (mouth, _) = drawing::people_fx::mouth(head.0, head.1);
    let mouth = (transform.transform_point3(mouth), body * head.1);
    let (breast, leant) = bones.breast(&globals).unwrap_or(head);
    let breast = (transform.transform_point3(breast), body * leant);
    for (side, own) in palms(bones, &globals).into_iter().enumerate() {
        let Some([upper, fore, hand]) = bones.arm(side) else {
            continue;
        };
        let held = Palm {
            at: transform.transform_point3(own.at),
            turn: body * own.turn,
        };
        let at = |node: usize| globals[node].w_axis.truncate();
        let (shoulder, elbow, wrist) = (at(upper), at(fore), at(hand));
        let hangs = transform.transform_point3(shoulder);
        let far = shoulder.distance(elbow) + elbow.distance(wrist) + PALM;
        let far = far * transform.x_axis.length();
        let mut goal = held;
        for reach in &reaches[side] {
            let own = Own {
                palm: held,
                mouth,
                breast,
            };
            let Some((at, there)) = reach.to.place(own, stood) else {
                continue;
            };
            let turn = reach.ways.map_or(held.turn, |[fingers, palm]| {
                facing(there * fingers, there * palm)
            });
            // No farther than its arm goes, or let go of what is gone it comes back all at once.
            let at = hangs + (at - hangs).clamp_length_max(far);
            goal.at = goal.at.lerp(at, reach.share);
            goal.turn = goal.turn.slerp(turn, reach.share);
        }
        let turn = body.inverse() * goal.turn;
        let wrist_to = back.transform_point3(goal.at) - turn * Vec3::Y * PALM;
        let (first, second) = drawing::arm_reach::reach(shoulder, elbow, wrist, wrist_to, elbow);
        people::turn_at(skeleton, pose, upper, first);
        people::turn_at(skeleton, pose, fore, second);
        let moved = second * first;
        let left = turn * own.turn.inverse() * moved.inverse();
        let rolled = Quat::IDENTITY.slerp(about(left, moved * (wrist - elbow)), TWISTS);
        people::turn_at(skeleton, pose, fore, rolled);
        people::turn_at(skeleton, pose, hand, left * rolled.inverse());
        close((figure, bones), side, &reaches[side], pose);
    }
}

/// What a turn has of one about an axis, the short way.
fn about(turn: Quat, axis: Vec3) -> Quat {
    let axis = axis.normalize_or(Vec3::Y);
    let turn = if turn.w < 0.0 { -turn } else { turn };
    let by = axis * turn.xyz().dot(axis);
    let twist = Quat::from_xyzw(by.x, by.y, by.z, turn.w);
    if twist.length_squared() > 1e-8 {
        twist.normalize()
    } else {
        Quat::IDENTITY
    }
}

fn close((figure, bones): (&Figure, &Bones), side: usize, reaches: &[Reach], pose: &mut [Trs]) {
    let own: Vec<Quat> = bones.fingers(side).iter().map(|&n| pose[n].r).collect();
    for reach in reaches {
        let shape = reach.shape.as_ref().and_then(|name| figure.clip(name));
        let shape = shape.map(|clip| {
            let mut taken = figure.skeleton.rest.clone();
            clip.sample(0.0, false, &mut taken);
            taken
        });
        for (&node, own) in bones.fingers(side).iter().zip(&own) {
            let to = shape.as_ref().map_or(*own, |shape| shape[node].r);
            pose[node].r = pose[node].r.slerp(to, reach.share);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stood(figure: &Figure, pose: &[Trs], transform: Mat4) -> [Palm; 2] {
        let mut globals = Vec::new();
        people::globals_into(&figure.skeleton, pose, &mut globals);
        let (_, body, _) = transform.to_scale_rotation_translation();
        palms(&Bones::of(&figure.skeleton), &globals).map(|palm| Palm {
            at: transform.transform_point3(palm.at),
            turn: body * palm.turn,
        })
    }

    fn reach(to: Toward, share: f32) -> Reach {
        Reach {
            to,
            share,
            ways: Some([Vec3::NEG_Y, Vec3::NEG_Z]),
            shape: Some("Hang".into()),
        }
    }

    #[test]
    fn a_hand_goes_where_it_is_brought_and_the_other_stays() {
        let figures = people::readied_figures();
        for figure in figures.iter() {
            let bones = Bones::of(&figure.skeleton);
            let transform = Mat4::from_scale_rotation_translation(
                Vec3::splat(0.97),
                Quat::from_rotation_y(0.7),
                Vec3::new(4.0, 2.0, -1.0),
            );
            let was = stood(figure, &figure.skeleton.rest, transform);
            let to = transform.transform_point3(Vec3::new(-0.25, 1.35, 0.33));
            let mut pose = figure.skeleton.rest.clone();
            let reaches = [vec![], vec![reach(Toward::Point(to), 1.0)]];
            let told = (transform, (Vec3::Y * 1.55, Quat::IDENTITY));
            bring((figure, &bones), told, &reaches, &[], &mut pose);
            let now = stood(figure, &pose, transform);
            assert!(now[0].at.distance(was[0].at) < 1e-5);
            assert!(now[1].at.distance(to) < 2e-3, "{} not {to}", now[1].at);
            assert!((now[1].turn * Vec3::Y).distance(Vec3::NEG_Y) < 1e-3);
            assert!((now[1].turn * Vec3::Z).distance(Vec3::NEG_Z) < 1e-3);
            let tip = bones.fingers(1)[0];
            assert!(pose[tip].r.angle_between(figure.skeleton.rest[tip].r) > 0.2);
            let mut pose = figure.skeleton.rest.clone();
            let lets_go = Reach {
                ways: None,
                ..reach(Toward::Own, 1.0)
            };
            let gone = [vec![], vec![reach(Toward::Point(to), 1.0), lets_go]];
            bring((figure, &bones), told, &gone, &[], &mut pose);
            assert!(stood(figure, &pose, transform)[1].at.distance(was[1].at) < 2e-3);
        }
    }

    #[test]
    fn a_hand_that_lets_go_of_what_is_out_of_its_reach_comes_back_evenly() {
        let figures = people::readied_figures();
        let figure = &figures[0];
        let bones = Bones::of(&figure.skeleton);
        let told = (Mat4::IDENTITY, (Vec3::Y * 1.55, Quat::IDENTITY));
        let at = |share: f32| {
            let mut pose = figure.skeleton.rest.clone();
            let gone = Toward::Point(Vec3::new(-0.6, -2.5, 1.2));
            let lets_go = Reach {
                ways: None,
                ..reach(Toward::Own, share)
            };
            let reaches = [vec![], vec![reach(gone, 1.0), lets_go]];
            bring((figure, &bones), told, &reaches, &[], &mut pose);
            stood(figure, &pose, Mat4::IDENTITY)[1].at
        };
        let gone = (0..10u8).map(|step| {
            let [was, is] = [step, step + 1].map(|step| at(f32::from(step) / 10.0));
            was.distance(is)
        });
        let most = gone.fold(0.0, f32::max);
        let whole = at(0.0).distance(at(1.0));
        assert!(whole > 0.3 && most < whole * 0.25, "{most} of {whole}");
    }

    #[test]
    fn a_hand_left_where_its_clip_has_it_may_yet_be_turned() {
        let figures = people::readied_figures();
        for figure in figures.iter() {
            let bones = Bones::of(&figure.skeleton);
            let mut pose = figure.skeleton.rest.clone();
            let clip = figure.clip("Fiddle").expect("a fiddler");
            clip.sample(0.0, true, &mut pose);
            let mut globals = Vec::new();
            people::globals_into(&figure.skeleton, &pose, &mut globals);
            let (_, leant) = bones.breast(&globals).expect("a breast");
            let was = stood(figure, &pose, Mat4::IDENTITY);
            let told = (Mat4::IDENTITY, (Vec3::Y * 1.55, Quat::IDENTITY));
            let turned = [vec![], vec![reach(Toward::Own, 1.0)]];
            bring((figure, &bones), told, &turned, &[], &mut pose);
            let now = stood(figure, &pose, Mat4::IDENTITY);
            assert!(now[1].at.distance(was[1].at) < 2e-3);
            assert!((now[1].turn * Vec3::Y).distance(leant * Vec3::NEG_Y) < 1e-3);
            assert!((now[1].turn * Vec3::Z).distance(leant * Vec3::NEG_Z) < 1e-3);
        }
    }

    #[test]
    fn a_hand_at_the_mouth_goes_with_the_head() {
        let off = Vec3::new(0.03, -0.01, 0.02);
        let looks_left = Quat::from_rotation_y(std::f32::consts::FRAC_PI_2);
        let to = |turn| {
            let own = Own {
                palm: Palm::default(),
                mouth: (Vec3::Y, turn),
                breast: (Vec3::ZERO, turn),
            };
            let to_breast = Toward::Breast { of: None, off };
            let (at, _) = to_breast.place(own, &[]).expect("its own");
            let to_mouth = Toward::Mouth { of: None, off };
            let (mouth, _) = to_mouth.place(own, &[]).expect("its own");
            assert!(mouth.distance(at + Vec3::Y) < 1e-6);
            at
        };
        assert!(to(Quat::IDENTITY).distance(off) < 1e-6);
        assert!(to(looks_left).distance(Vec3::new(0.02, -0.01, -0.03)) < 1e-6);
    }

    #[test]
    fn a_hand_held_is_told_toward_its_own_thumb_whichever_it_is() {
        let turn = facing(Vec3::Y, Vec3::Z);
        let grip = Grip {
            palms: [Palm {
                at: Vec3::ZERO,
                turn,
            }; 2],
            breast: (Vec3::Y, turn),
            head: Vec3::Y,
            mouth: Vec3::Y * 2.0,
            looks: turn,
            breathes: Vec3::Z,
            up: Vec3::Y,
            ahead: Vec3::Z,
            inside: false,
        };
        let off = Vec3::new(0.02, -0.05, 0.03);
        let own = Own {
            palm: Palm::default(),
            mouth: (Vec3::Y, turn),
            breast: (Vec3::ZERO, turn),
        };
        let place = |to: Toward| to.place(own, &[grip]);
        let at = |side| place(Toward::Hand { of: 0, side, off }).expect("stood").0;
        assert!(at(1).distance(off) < 1e-6 && at(0).distance(off.with_x(-0.02)) < 1e-6);
        let (at, _) = place(Toward::Breast { of: Some(0), off }).expect("stood");
        assert!(at.distance(Vec3::Y + off) < 1e-6);
        assert!(place(Toward::Breast { of: Some(1), off }).is_none());
        let (at, _) = place(Toward::Mouth { of: Some(0), off }).expect("stood");
        assert!(at.distance(Vec3::Y * 2.0 + off) < 1e-6);
        assert!(place(Toward::Mouth { of: Some(1), off }).is_none());
    }
}
