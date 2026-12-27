//! A pose bent to what is about the body: its back, head, arms, feet and skirt held off things.

use crate::bones::{
    globals_into, marks_of, palette_into, turn_at, Bones, Marks, HEAD_ROUND, TRUNK_ROUND,
};
use crate::skirt_cloth::{self, SkirtCloth};
use drawing::figure_sway::{self, Bend};
use glam::{Mat4, Quat, Vec3};
use shoal_asset::figure::{Skeleton, Trs};

/// Metres of a crown over its hips a held back is taken to have, however low it is bent.
const LEAST_BACK: f32 = 0.3;

/// A figure's pose while it is bent, and where its nodes lie by it, in its own space.
pub struct Posture<'a> {
    skeleton: &'a Skeleton,
    bones: &'a Bones,
    pub pose: Vec<Trs>,
    globals: Vec<Mat4>,
}

impl<'a> Posture<'a> {
    pub fn of(skeleton: &'a Skeleton, bones: &'a Bones, pose: Vec<Trs>) -> Posture<'a> {
        Posture {
            skeleton,
            bones,
            pose,
            globals: Vec::with_capacity(skeleton.rest.len()),
        }
    }

    /// Each node's matrix, worked out from the pose as it is now.
    pub fn globals(&mut self) -> &[Mat4] {
        globals_into(self.skeleton, &self.pose, &mut self.globals);
        &self.globals
    }

    pub(crate) fn marks(&mut self) -> Marks {
        let bones = self.bones;
        marks_of(self.globals(), bones)
    }

    /// `Skeleton::palette`.
    pub fn palette(&mut self) -> Vec<Mat4> {
        let mut palette = Vec::new();
        palette_into(self.skeleton, &self.pose, &mut self.globals, &mut palette);
        palette
    }

    /// Bent no more: its palette and its marks, from its nodes worked out once.
    pub(crate) fn finished(mut self) -> (Vec<Mat4>, Marks) {
        let palette = self.palette();
        (palette, marks_of(&self.globals, self.bones))
    }

    fn turn(&mut self, node: usize, by: Quat) {
        turn_at(self.skeleton, &mut self.pose, node, by);
    }

    pub(crate) fn bend_spine(&mut self, by: Quat) {
        let bones = self.bones;
        let share = 1.0 / bones.spine.len().max(1) as f32;
        for &node in &bones.spine {
            self.turn(node, Quat::IDENTITY.slerp(by, share));
        }
    }

    /// Turns in the figure's own space: the back's shared down the spine, the head's with the neck.
    pub fn bend(&mut self, bend: &Bend) {
        if *bend == Bend::default() {
            return;
        }
        let bones = self.bones;
        self.bend_spine(bend.spine);
        let (neck_share, head_share) = match (bones.neck, bones.head) {
            (Some(_), Some(_)) => (0.4, 0.6),
            _ => (1.0, 1.0),
        };
        for (node, share) in [(bones.neck, neck_share), (bones.head, head_share)] {
            if let Some(node) = node {
                self.turn(node, Quat::IDENTITY.slerp(bend.head, share));
            }
        }
        let limbs = bones.arms.iter().zip(bend.arms);
        for (bone, by) in limbs.chain(bones.legs.iter().zip(bend.legs)) {
            if let Some(node) = *bone {
                self.turn(node, by);
            }
        }
    }

    /// Its clip's throw, a blow's recoil and its lean off the world's `up` add up to what a back bends.
    pub(crate) fn hold_back(&mut self, up: Vec3) {
        let (Some(neck), Some(&hips)) = (self.bones.neck, self.bones.spine.first()) else {
            return;
        };
        let leans = (-figure_sway::thrown_back(up)).max(0.0);
        let thrown = |posture: &mut Self| {
            let globals = posture.globals();
            let at = |node: usize| globals[node].w_axis.truncate();
            figure_sway::thrown_back(at(neck) - at(hips))
        };
        let was = thrown(self);
        let most = figure_sway::bends_back(was + leans) - leans;
        let mut over = was - most;
        // Shared down the spine, a turn moves the neck by less than itself.
        for _ in 0..4 {
            if over < 1e-3 {
                break;
            }
            self.bend_spine(Quat::from_rotation_x(over));
            over = thrown(self) - most;
        }
        let marks = self.marks();
        let was = figure_sway::thrown_back(marks.crown() - marks.neck);
        let over = was + leans - figure_sway::head_goes_back(was + leans);
        if over > 1e-3 {
            self.turn(neck, Quat::from_rotation_x(over));
        }
    }

    /// Its back bent till its crown is where `held` has it, `past` upright at most: by what, and it.
    pub(crate) fn hold_crown(
        &mut self,
        figure: Mat4,
        past: f32,
        held: impl FnOnce(Vec3) -> Vec3,
    ) -> (Vec3, Vec3) {
        let over_hips = |posture: &mut Self| {
            let crown = figure.transform_point3(posture.marks().crown());
            let hips = posture.bones.spine.first().map_or(Vec3::ZERO, |&hips| {
                figure.transform_point3(posture.globals[hips].w_axis.truncate())
            });
            (crown, crown - hips)
        };
        let (mut crown, mut leant) = over_hips(self);
        let unbent = held(crown);
        let Some(way) = unbent.try_normalize() else {
            return (Vec3::ZERO, crown);
        };
        let to = (leant.dot(way) + unbent.length()).min(past);
        let (_, turned, _) = figure.to_scale_rotation_translation();
        let axis = turned.inverse() * Vec3::Y.cross(way);
        // Shared down the spine, a turn moves the crown by less than itself.
        for _ in 0..4 {
            let short = to - leant.dot(way);
            if short < 5e-3 {
                break;
            }
            let angle = (short / leant.y.max(LEAST_BACK)).min(1.0);
            self.bend_spine(Quat::from_axis_angle(axis, angle));
            (crown, leant) = over_hips(self);
        }
        (unbent, crown)
    }

    /// Hems down the world on her feet, down her legs afloat; a leg let down is `planted` again.
    pub(crate) fn hang_skirt(
        &mut self,
        world: Mat4,
        afloat: bool,
        planted: impl FnOnce(&mut Self),
    ) {
        let bones = self.bones;
        let Some((skirt, legs)) = &bones.skirt else {
            return;
        };
        for &(bone, _) in skirt {
            self.pose[bone] = self.skeleton.rest[bone];
        }
        let globals = self.globals();
        let at = |node: usize| world.transform_point3(globals[node].w_axis.truncate());
        let hems: Vec<Vec3> = skirt.iter().map(|&(_, hem)| at(hem)).collect();
        let first = skirt[0].0;
        let mut posed = drawing::skirt_hang::Posed {
            origin: at(first),
            hems: &hems,
            legs: legs.map(at),
            scale: (world * globals[first]).y_axis.truncate().length(),
        };
        let (_, turn, _) = world.to_scale_rotation_translation();
        let back = turn.inverse();
        let tucked = match afloat {
            true => [[Quat::IDENTITY; 2]; 2],
            false => drawing::skirt_hang::tuck(&posed),
        };
        if tucked != [[Quat::IDENTITY; 2]; 2] {
            for (leg, by) in legs.chunks(3).zip(tucked) {
                self.turn(leg[0], back * by[0] * turn);
                self.turn(leg[1], back * by[1] * turn);
            }
            planted(self);
            let globals = self.globals();
            posed.legs = legs.map(|node| world.transform_point3(globals[node].w_axis.truncate()));
        }
        for (&(bone, _), by) in skirt.iter().zip(drawing::skirt_hang::hang(&posed, afloat)) {
            self.turn(bone, back * by * turn);
        }
    }

    /// Each hand out of her skirt as it hangs; `held` is what stops it, in the figure's own space.
    pub(crate) fn hands_out(&mut self, skirt: &SkirtCloth, held: impl Fn(Vec3) -> Vec3) {
        let whom = (self.skeleton, self.bones, skirt);
        skirt_cloth::hands_out(whom, held, &mut self.pose, &mut self.globals);
    }

    /// Each foot where `hold` has it and no lower than her floor, its knee ahead, its sole as it was.
    pub(crate) fn plant_feet(
        &mut self,
        on_her: Mat4,
        ahead: Vec3,
        floor: impl Fn(Vec3) -> Option<f32>,
        hold: impl FnOnce([Vec3; 2], [Option<f32>; 2]) -> [Vec3; 2],
    ) {
        let bones = self.bones;
        self.globals();
        let (scale, turn, _) = on_her.to_scale_rotation_translation();
        let back = turn.inverse();
        let sole = bones.sole * scale.y;
        let ankles = bones.feet.map(|foot| {
            let at = foot.map_or(Vec3::ZERO, |foot| self.globals[foot].w_axis.truncate());
            on_her.transform_point3(at)
        });
        let over = ankles.map(|ankle| floor(ankle).map(|floor| ankle.y - floor - sole));
        let raised = [0, 1].map(|leg| {
            let under = over[leg].map_or(0.0, |over: f32| over.min(0.0));
            ankles[leg] - Vec3::Y * under
        });
        let goals = hold(raised, over);
        for leg in 0..2 {
            let (Some(thigh), Some(shin), Some(foot)) =
                (bones.legs[leg], bones.shins[leg], bones.feet[leg])
            else {
                continue;
            };
            let at = |node: usize| on_her.transform_point3(self.globals[node].w_axis.truncate());
            let (hip, knee, ankle) = (at(thigh), at(shin), ankles[leg]);
            let least = floor(goals[leg]).map_or(f32::MIN, |floor| floor + sole);
            let goal = goals[leg].with_y(goals[leg].y.max(least));
            if goal.distance(ankle) <= FOOT_SLACK {
                continue;
            }
            let (first, second) =
                drawing::arm_reach::reach(hip, knee, ankle, goal, knee + ahead * 0.3);
            self.turn(thigh, back * first * turn);
            self.turn(shin, back * second * turn);
            self.turn(foot, back * (second * first).inverse() * turn);
        }
    }

    /// Each arm bent so that no hand or elbow of it is past a wall, by `held`'s level moves.
    pub(crate) fn hold_arms(
        &mut self,
        on_her: Mat4,
        held: impl Fn(Vec3, f32) -> Vec3,
        (eased, ease): (&mut [Vec3; 2], f32),
    ) {
        let bones = self.bones;
        self.globals();
        let (scale, turn, _) = on_her.to_scale_rotation_translation();
        let back = turn.inverse();
        for (side, eased) in eased.iter_mut().enumerate() {
            let Some([upper, fore, hand]) = bones.arm(side) else {
                continue;
            };
            let at = |node: usize| on_her.transform_point3(self.globals[node].w_axis.truncate());
            let (shoulder, elbow, wrist) = (at(upper), at(fore), at(hand));
            let along = on_her.transform_vector3(self.globals[hand].y_axis.truncate());
            let tip = wrist + along.normalize_or_zero() * HAND * scale.y;
            // Held back toward the body's middle, two hands would meet before its face.
            let aside = turn * if side == 0 { Vec3::X } else { Vec3::NEG_X };
            let by_tip = held(tip, TIP_OFF);
            let apart = aside * (by_tip.length() * SPREADS).min(MOST_SPREAD);
            let by_tip = apart + held(tip + apart, TIP_OFF);
            let wanted = by_tip + held(wrist + by_tip, WRIST_OFF);
            let moved = held_or_eased(*eased, wanted, ease);
            *eased = moved;
            let folded = Folding {
                arm: [shoulder, elbow, wrist],
                goal: wrist + moved,
                down: turn * Vec3::NEG_Y,
                behind: turn * Vec3::NEG_Z,
                aside,
            };
            let Some((first, second)) = folded.clear_of(moved.length(), &held) else {
                continue;
            };
            self.turn(upper, back * first * turn);
            self.turn(fore, back * second * turn);
            self.turn(hand, back * (second * first).inverse() * turn);
        }
    }
}

/// An arm whose hand is held back at `goal`, and the ways its elbow may go for it.
struct Folding {
    arm: [Vec3; 3],
    goal: Vec3,
    down: Vec3,
    behind: Vec3,
    aside: Vec3,
}

impl Folding {
    /// The turns of its upper arm and forearm that keep its elbow clear; none for an arm left be.
    fn clear_of(&self, moved: f32, held: &impl Fn(Vec3, f32) -> Vec3) -> Option<(Quat, Quat)> {
        let [shoulder, elbow, wrist] = self.arm;
        // A straight arm says nothing of where its elbow goes: out and down, as in a press-up.
        let own = (elbow - shoulder).normalize_or(self.down);
        let bent = |to: Vec3, share: f32| {
            let hint = shoulder + own.lerp(to, share);
            drawing::arm_reach::reach(shoulder, elbow, wrist, self.goal, hint)
        };
        let past_by = |to: Vec3, share: f32| {
            let at = shoulder + bent(to, share).0 * (elbow - shoulder);
            held(at, ELBOW_OFF).length()
        };
        let mut out = (self.down + self.aside * ELBOW_OUT).normalize();
        let mut share = (moved / FOLDS_BY).min(1.0);
        if past_by(out, share) > 1e-3 {
            // With a wall at its side there is no out: behind it, then under it, then ahead.
            let mut least = past_by(out, 1.0);
            let ways = [
                self.behind + self.aside,
                self.behind,
                Vec3::ZERO,
                -self.behind,
            ];
            for way in ways {
                let to = (self.down + way * ELBOW_OUT).normalize();
                if least < 1e-3 {
                    break;
                }
                let past = past_by(to, 1.0);
                if past < least {
                    (out, least) = (to, past);
                }
            }
        }
        let clear = |share: f32| past_by(out, share) < 1e-3;
        if !clear(share) {
            let (mut past, mut free) = (share, 1.0);
            for _ in 0..ELBOW_TRIES {
                let middle = (past + free) * 0.5;
                if clear(middle) {
                    free = middle;
                } else {
                    past = middle;
                }
            }
            share = free;
        }
        (share >= 1e-3).then(|| bent(out, share))
    }
}

/// At `wanted` at once if it is held further, else let go by no more than `ease`.
pub(crate) fn held_or_eased(was: Vec3, wanted: Vec3, ease: f32) -> Vec3 {
    if wanted.length_squared() >= was.length_squared() || was.distance(wanted) <= ease {
        wanted
    } else {
        was + (wanted - was).normalize() * ease
    }
}

/// Metres between two crowns, and the most a head gives another of that.
const HEADS_APART: f32 = 0.3;
pub(crate) const MOST_GIVEN: f32 = 0.28;

/// Half the level way two heads must part, back toward its own `feet` from the other's.
pub(crate) fn parted(feet: [Vec3; 2], crowns: [Vec3; 2]) -> Vec3 {
    let Some(back) = (feet[0] - feet[1]).with_y(0.0).try_normalize() else {
        return Vec3::ZERO;
    };
    let over = crowns[0] - crowns[1];
    let along = over.dot(back);
    let left = HEADS_APART * HEADS_APART - (over.length_squared() - along * along);
    if left <= 0.0 {
        return Vec3::ZERO;
    }
    back * ((left.sqrt() - along) * 0.5).clamp(0.0, MOST_GIVEN)
}

/// The most a hand is moved back out of a body: past that it is reaching round it.
const MOST_OUT: f32 = 0.6;

/// The level way back toward `feet` that has `joint` out of a body's hips, neck and crown by `off`.
pub(crate) fn out_of_body(
    feet: Vec3,
    joint: Vec3,
    off: f32,
    &[hips, neck, crown]: &[Vec3; 3],
) -> Vec3 {
    let (low, high, round) = if joint.y < neck.y {
        (hips, neck, TRUNK_ROUND)
    } else {
        (neck, crown, HEAD_ROUND)
    };
    if joint.y < hips.y - off || joint.y > crown.y + off {
        return Vec3::ZERO;
    }
    let share = (joint.y - low.y) / (high.y - low.y).max(1e-3);
    let middle = low.lerp(high, share.clamp(0.0, 1.0));
    let Some(back) = (feet - middle).with_y(0.0).try_normalize() else {
        return Vec3::ZERO;
    };
    let over = (joint - middle).with_y(0.0);
    let along = over.dot(back);
    let left = (round + off).powi(2) - (over.length_squared() - along * along);
    if left <= 0.0 {
        return Vec3::ZERO;
    }
    let out = left.sqrt() - along;
    back * if out > MOST_OUT { 0.0 } else { out.max(0.0) }
}

/// Metres a foot may lie under her floor and be left there.
const FOOT_SLACK: f32 = 0.005;

/// Shares of its way in under the body a foot goes for each metre it is lifted, and at most.
const DRAWN_IN: f32 = 2.0;
const MOST_DRAWN_IN: f32 = 0.3;

/// Holds for `plant_feet` a foot that comes in as it comes up, else its knee is out of the cloth.
pub(crate) fn drawn_in(under: Vec3) -> impl Fn([Vec3; 2], [Option<f32>; 2]) -> [Vec3; 2] {
    move |ankles, over| {
        [0, 1].map(|leg| {
            let lifted = over[leg].map_or(0.0, |over| (-over).max(0.0));
            let share = (lifted * DRAWN_IN).min(MOST_DRAWN_IN);
            ankles[leg] + (under - ankles[leg]).with_y(0.0) * share
        })
    }
}

/// Metres from a wrist to its fingertips, in a figure's file.
const HAND: f32 = 0.17;

/// Metres a fingertip, a wrist and an elbow are kept off a wall.
const TIP_OFF: f32 = 0.02;
pub(crate) const WRIST_OFF: f32 = 0.05;
const ELBOW_OFF: f32 = 0.06;

/// Metres aside a hand goes for each it is held back, and at most.
const SPREADS: f32 = 0.6;
const MOST_SPREAD: f32 = 0.18;

/// How far out a folded arm's elbow goes for each metre down.
const ELBOW_OUT: f32 = 1.5;

/// Metres a hand is held back by at which its elbow is all the way there.
const FOLDS_BY: f32 = 0.08;

/// Halvings to find how far out of a wall an elbow has to go.
const ELBOW_TRIES: usize = 4;
