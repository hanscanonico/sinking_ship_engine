//! The arms of the film's people kept to what an arm can do: no wrist or elbow is wrung.

use crate::bones::{turn_to, Bones};
use crate::grasp::{facing, Asked, Palm, PALM};
use drawing::maths::smoothstep;
use glam::{Quat, Vec3};
use shoal_asset::figure::{Figure, Trs};

/// Degrees a wrist bends to its palm, to its back, to its thumb and to its little finger.
const BENDS: [f32; 4] = [72.0, 62.0, 20.0, 34.0];
/// Degrees a forearm rolls either way from a thumb held up.
const ROLLS: f32 = 82.0;
/// The share of a joint's most from which it gives less and less.
const GIVES: f32 = 0.7;
/// Of a hand's roll, what its forearm's skin takes.
const FOREARMS: f32 = 0.5;
/// The share of its length from which an arm goes straight ever more slowly, and the most.
const STRAIGHT: [f32; 2] = [0.97, 0.998];
/// The way an elbow points by itself: out, up and ahead.
const POINTS: Vec3 = Vec3::new(0.25, -0.62, -0.75);
/// Metres an elbow is off the arm's own line where it is heeded as much as `POINTS`.
const KNOWN: f32 = 0.05;
/// Degrees an elbow is swung either way in search of ease, and between two tries.
const SWINGS: i16 = 70;
const TRIES: usize = 10;
/// What it costs to swing an elbow 60 degrees from where it is told.
const TOLD: f32 = 20.0;
/// And from where its clip has it, its hand free or holding a thing.
const FREE: f32 = 6.0;
const HOLDS: f32 = 0.35;
/// How near the unease of two tries is for both to be heeded: any less, and it leaps between them.
const HEEDS: f32 = 0.8;
/// Metres an elbow comes in before its own shoulder ere it is in the trunk.
const TRUNK: f32 = 0.06;

/// One arm, in the figure's own space.
struct Arm {
    shoulder: Vec3,
    /// Its upper arm and its forearm.
    long: [f32; 2],
    /// 1 on its left, -1 on its right.
    side: f32,
}

#[derive(Clone, Copy)]
struct Bent {
    elbow: Vec3,
    wrist: Vec3,
    /// Where a palm looks whose thumb is held up: along the elbow's hinge.
    inner: Vec3,
}

impl Bent {
    fn forearm(&self) -> Vec3 {
        (self.wrist - self.elbow).normalize_or(Vec3::NEG_Y)
    }
}

impl Arm {
    /// Its wrist as near there as it goes, its elbow out toward `pole`.
    fn bent(&self, wrist: Vec3, pole: Vec3) -> Bent {
        let [upper, fore] = self.long;
        let to = wrist - self.shoulder;
        let along = to.normalize_or(Vec3::NEG_Y);
        let whole = upper + fore;
        let far = eased_to(to.length() / whole, STRAIGHT) * whole;
        let far = far.max((upper - fore).abs() + whole * 0.05);
        let foot = (upper * upper - fore * fore + far * far) / (2.0 * far);
        let out = (upper * upper - foot * foot).max(0.0).sqrt();
        let pole = (pole - along * pole.dot(along)).normalize_or(along.any_orthonormal_vector());
        Bent {
            elbow: self.shoulder + along * foot + pole * out,
            wrist: self.shoulder + along * far,
            inner: pole.cross(along) * self.side,
        }
    }

    /// The same by its palm, its wrist wrung so; and its hand's turn.
    fn held(&self, palm: Vec3, pole: Vec3, wrung: Wrung) -> (Bent, Quat) {
        let mut bent = self.bent(palm, pole);
        let mut hand = wrung.hand(bent, self.side);
        for _ in 0..6 {
            bent = self.bent(palm - hand * Vec3::Y * PALM, pole);
            hand = wrung.hand(bent, self.side);
        }
        (bent, hand)
    }
}

/// `x` up to the first of them, then ever more slowly toward the second.
fn eased_to(x: f32, [from, most]: [f32; 2]) -> f32 {
    if x <= from {
        return x;
    }
    let left = most - from;
    from + left * (1.0 - (-(x - from) / left).exp())
}

/// A hand's turn told as its forearm's roll and its wrist's bend, in degrees.
#[derive(Clone, Copy)]
struct Wrung {
    /// From a thumb held up.
    roll: f32,
    /// To its palm, or less than none to its back.
    folds: f32,
    /// To its thumb, or less than none to its little finger.
    leans: f32,
}

impl Wrung {
    fn of(bent: Bent, hand: Quat, side: f32) -> Wrung {
        let along = bent.forearm();
        let (fingers, palm) = (hand * Vec3::Y, hand * Vec3::Z);
        let axis = along.cross(fingers).normalize_or(palm);
        let bend = along.angle_between(fingers);
        let unbent = Quat::from_axis_angle(axis, -bend) * palm;
        let roll = (bent.inner.cross(unbent).dot(along)).atan2(bent.inner.dot(unbent));
        let from = hand.inverse() * along;
        let degrees = bend.to_degrees() / from.x.hypot(from.z).max(1e-5);
        Wrung {
            roll: roll.to_degrees(),
            folds: -from.z * degrees,
            leans: from.x * side * degrees,
        }
    }

    fn hand(self, bent: Bent, side: f32) -> Quat {
        let along = bent.forearm();
        let inner = Quat::from_axis_angle(along, self.roll.to_radians()) * bent.inner;
        let unbent = facing(along, inner);
        let toward = Vec3::new(-self.leans * side, 0.0, self.folds);
        let axis = Vec3::Y.cross(toward).normalize_or(Vec3::X);
        unbent * Quat::from_axis_angle(axis, toward.length().to_radians())
    }

    /// Each bend as a share of the most a wrist has that way.
    fn shares(self) -> [f32; 2] {
        let [palm, back, thumb, little] = BENDS;
        let of = |by: f32, ahead: f32, behind: f32| by / if by > 0.0 { ahead } else { behind };
        [of(self.folds, palm, back), of(self.leans, thumb, little)]
    }

    /// As much of it as its joints have; it leans less first, for that keeps its palm on a thing.
    fn eased(self) -> Wrung {
        let within = |share: f32, most: f32| {
            let share = share.abs() / most;
            eased_to(share, [GIVES, 1.0]) / share.max(1e-4)
        };
        let [folds, leans] = self.shares();
        let folded = within(folds, 1.0);
        let left = (1.0 - (folds * folded).powi(2)).max(0.09).sqrt();
        // Bent or rolled right back it could as well go the other way: it is let off by then.
        let sure = |degrees: f32| 1.0 - smoothstep(120.0, 180.0, degrees.abs());
        let sure_bent = sure(self.folds.hypot(self.leans));
        Wrung {
            roll: self.roll * within(self.roll / ROLLS, 1.0) * sure(self.roll),
            folds: self.folds * folded * sure_bent,
            leans: self.leans * within(leans, left) * sure_bent,
        }
    }
}

fn unease(arm: &Arm, bent: Bent, hand: Quat, leant: Quat) -> f32 {
    let is = Wrung::of(bent, hand, arm.side);
    let [folds, leans] = is.shares();
    let rolled = is.roll / ROLLS;
    let out = (leant.inverse() * (bent.elbow - arm.shoulder)).x * arm.side;
    let sunk = (-out / TRUNK - 1.0).max(0.0);
    let hinge = (bent.wrist - arm.shoulder).cross(bent.elbow - arm.shoulder);
    let lifted = hinge.cross(bent.wrist - arm.shoulder).normalize_or_zero();
    let lifted = lifted.dot(leant * Vec3::Y).max(0.0);
    folds * folds + leans * leans + rolled.powi(4) + sunk * sunk + lifted * lifted
}

/// The way its elbow is out, swung to where its wrist and forearm are easier.
fn swung(arm: &Arm, wrist: Vec3, pole: Vec3, hand: Quat, (leant, costs): (Quat, f32)) -> Vec3 {
    let along = (wrist - arm.shoulder).normalize_or(Vec3::NEG_Y);
    let turned = |by: f32| Quat::from_axis_angle(along, by.to_radians()) * pole;
    let (mut sum, mut all, mut least) = (0.0, 0.0, f32::MAX);
    let tries = (-SWINGS..=SWINGS).step_by(TRIES).map(f32::from);
    let tries = tries.map(|by| {
        let own = (by / 60.0).powi(2) * costs;
        (
            by,
            unease(arm, arm.bent(wrist, turned(by)), hand, leant) + own,
        )
    });
    let tries: Vec<(f32, f32)> = tries.collect();
    for (_, unease) in &tries {
        least = f32::min(least, *unease);
    }
    for (by, unease) in tries {
        let share = ((least - unease) / HEEDS).exp();
        sum += by * share;
        all += share;
    }
    turned(sum / all)
}

/// How an arm is bent, told by its joints, so that any two of them have a sound one between them.
#[derive(Clone, Copy)]
struct Joints {
    /// The middle of its palm.
    palm: Vec3,
    /// The way its elbow is out.
    pole: Vec3,
    wrung: Wrung,
}

impl Joints {
    /// Those that bring a palm there as told, or as near to it as an arm comes.
    fn settled(arm: &Arm, asked: &Asked, palm: Palm, told: Option<Vec3>, costs: f32) -> Joints {
        let [shoulder, elbow, _] = asked.limb;
        let wrist = palm.at - palm.turn * Vec3::Y * PALM;
        let along = (wrist - shoulder).normalize_or(Vec3::NEG_Y);
        let off = |way: Vec3| way - along * way.dot(along);
        let points = off(asked.leant * (POINTS * Vec3::new(arm.side, 1.0, 1.0)));
        // As an arm goes straight its elbow's own way out is lost: then it is the one all elbows have.
        let own = off(arm.bent(wrist, elbow - shoulder).elbow - shoulder) + points * KNOWN;
        let pole = told.map_or(own, off).normalize_or(points);
        let costs = if told.is_some() { TOLD } else { costs };
        let pole = swung(arm, wrist, pole, palm.turn, (asked.leant, costs));
        let mut wrung = Wrung::of(arm.bent(wrist, pole), palm.turn, arm.side).eased();
        for _ in 0..4 {
            let bent = arm.held(palm.at, pole, wrung).0;
            wrung = Wrung::of(bent, palm.turn, arm.side).eased();
        }
        Joints {
            palm: palm.at,
            pole,
            wrung,
        }
    }

    /// A share of the way to those, its hand swung round its shoulder: straight there it went by it.
    fn toward(self, to: Joints, share: f32, shoulder: Vec3) -> Joints {
        let part = |from: f32, to: f32| from + (to - from) * share;
        let [from, there] = [self.palm, to.palm].map(|palm| palm - shoulder);
        let [near, far] = [from, there].map(|out| out.normalize_or(Vec3::NEG_Y));
        let swing = Quat::IDENTITY.slerp(Quat::from_rotation_arc(near, far), share);
        Joints {
            palm: shoulder + swing * near * part(from.length(), there.length()),
            pole: self.pole.lerp(to.pole, share).normalize_or(to.pole),
            wrung: Wrung {
                roll: part(self.wrung.roll, to.wrung.roll),
                folds: part(self.wrung.folds, to.wrung.folds),
                leans: part(self.wrung.leans, to.wrung.leans),
            },
        }
    }
}

/// `Asked`'s arm bent as one can be, from each of its goals to the next by its joints.
pub fn ease((figure, bones): (&Figure, &Bones), asked: &Asked, pose: &mut [Trs]) {
    let (Some(nodes), Some((_, looks))) = (bones.arm(asked.side), bones.wrist(asked.side)) else {
        return;
    };
    let skeleton = &figure.skeleton;
    let [shoulder, elbow, wrist] = asked.limb;
    let arm = Arm {
        shoulder,
        long: [shoulder.distance(elbow), elbow.distance(wrist)],
        side: if asked.side == 0 { 1.0 } else { -1.0 },
    };
    let own = Joints::settled(&arm, asked, asked.own, None, FREE);
    let joints = asked.goals.iter().fold(own, |joints, goal| {
        joints.toward(
            Joints::settled(&arm, asked, goal.palm, goal.elbow, HOLDS),
            goal.share,
            shoulder,
        )
    });
    let (bent, held) = arm.held(joints.palm, joints.pole, joints.wrung);

    let roll = (joints.wrung.roll * FOREARMS).to_radians();
    let rolled = Quat::from_axis_angle(bent.forearm(), roll) * bent.inner;
    let [_, fore, hand] = nodes;
    let [upper_rests, fore_rests] = bones.rest_arm(asked.side);
    let rests = |turn: Quat, next: usize| facing(turn * skeleton.rest[next].t, Vec3::NEG_Y);
    let wanted = [
        facing(bent.elbow - shoulder, bent.inner)
            * rests(upper_rests, fore).inverse()
            * upper_rests,
        facing(bent.forearm(), rolled) * rests(fore_rests, hand).inverse() * fore_rests,
        held * facing(Vec3::Y, looks).inverse(),
    ];
    for (node, wanted) in nodes.into_iter().zip(wanted) {
        turn_to(skeleton, pose, node, wanted);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bones::globals_into;
    use crate::grasp::{bring_by, palms, Reach, Toward};
    use glam::Mat4;

    /// One hand's forearm, fingers and palm, and where that palm is.
    fn hand(figure: &Figure, pose: &[Trs], side: usize) -> ([Vec3; 3], Vec3) {
        let bones = Bones::of(&figure.skeleton);
        let mut globals = Vec::new();
        globals_into(&figure.skeleton, pose, &mut globals);
        let [_, fore, wrist] = bones.arm(side).expect("an arm");
        let along = (globals[wrist].w_axis - globals[fore].w_axis).truncate();
        let palm = palms(&bones, &globals)[side];
        let ways = [along.normalize(), palm.turn * Vec3::Y, palm.turn * Vec3::Z];
        (ways, palm.at)
    }

    fn to(at: Vec3, ways: [Vec3; 2], share: f32) -> Reach {
        Reach {
            to: Toward::Point(at),
            share,
            ways: Some(ways),
            shape: None,
            elbow: None,
        }
    }

    fn brought(figure: &Figure, side: usize, reaches: Vec<Reach>) -> Vec<Trs> {
        let bones = Bones::of(&figure.skeleton);
        let mut pose = figure.skeleton.rest.clone();
        let mut all = [vec![], vec![]];
        all[side] = reaches;
        let placed = (Mat4::IDENTITY, (Vec3::Y * 1.55, Quat::IDENTITY));
        bring_by((figure, &bones), placed, (&all, &[]), &mut pose, ease);
        pose
    }

    #[test]
    fn a_wrist_bends_no_further_than_one_does_whatever_its_hand_is_told() {
        let ways = [Vec3::X, Vec3::Y, Vec3::Z].map(|way| [way, -way]);
        let ways = ways.as_flattened();
        for figure in crate::people::readied_figures().iter() {
            for (side, out) in [(0, 1.0), (1, -1.0)] {
                for at in [[0.2, 1.2, 0.35], [0.05, 1.5, 0.2], [0.5, 1.3, 0.1]] {
                    let at = Vec3::from(at) * Vec3::new(out, 1.0, 1.0);
                    for &fingers in ways {
                        for &palm in ways.iter().filter(|palm| palm.dot(fingers) == 0.0) {
                            let pose = brought(figure, side, vec![to(at, [fingers, palm], 1.0)]);
                            let ([along, fingers, palm], held) = hand(figure, &pose, side);
                            let bend = along.angle_between(fingers).to_degrees();
                            assert!(bend < 73.0, "{bend} at {at}");
                            // Straight aside, across the palm, it has the least.
                            let aside = fingers.cross(palm).dot(along).abs().asin().to_degrees();
                            assert!(aside < 35.0, "{aside} aside at {at}");
                            assert!(held.distance(at) < 0.012, "{held} not {at}");
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn a_hand_told_what_an_arm_can_do_does_just_that() {
        for figure in crate::people::readied_figures().iter() {
            let (at, ways) = (Vec3::new(0.18, 1.2, 0.36), [Vec3::Z, Vec3::NEG_X]);
            let pose = brought(figure, 0, vec![to(at, ways, 1.0)]);
            let ([_, fingers, palm], held) = hand(figure, &pose, 0);
            assert!(held.distance(at) < 2e-3, "{held}");
            assert!(fingers.distance(ways[0]) < 1e-3 && palm.distance(ways[1]) < 1e-3);
        }
    }

    /// The short way between these two is with the forearm wrung right round.
    #[test]
    fn a_hand_goes_from_palm_up_to_palm_down_by_the_thumb_and_never_leaps() {
        let at = Vec3::new(0.2, 1.15, 0.36);
        let [up, down] = [
            [Vec3::new(0.0, 0.0, 1.0), Vec3::new(0.1, 1.0, 0.0)],
            [Vec3::new(0.0, 0.0, 1.0), Vec3::new(0.1, -1.0, 0.0)],
        ];
        for figure in crate::people::readied_figures().iter() {
            let seen = |step: u8| {
                let share = f32::from(step) / 20.0;
                let reaches = vec![to(at, up, 1.0), to(at, down, share)];
                hand(figure, &brought(figure, 0, reaches), 0).0
            };
            let [_, _, midway] = seen(10);
            assert!(midway.x < -0.8, "its palm looks in at {midway}");
            for step in 0..20 {
                let ([_, _, was], [_, _, is]) = (seen(step), seen(step + 1));
                let by = was.angle_between(is).to_degrees();
                assert!(by < 14.0, "{by} degrees at step {step}");
            }
        }
    }
}
