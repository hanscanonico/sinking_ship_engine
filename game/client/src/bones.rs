//! A figure's bones by what they are, its pose worked out over them, and where they lie.

use glam::{Mat4, Quat, Vec3};
use shoal_asset::figure::{Figure, Skeleton, Trs};
use shoal_render::{BodyShape, Limb};

/// Metres over the feet, for a figure whose file has no neck.
pub(crate) const COLLAR: f32 = 1.45;

/// Metres over the head's joint, along the head.
const CROWN: f32 = 0.2;

/// Metres, for a figure whose file has no hands.
const SHOULDERS: f32 = 0.35;

/// In the figure's own space as last posed.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Marks {
    pub(crate) neck: Vec3,
    pub(crate) head: Vec3,
    pub(crate) head_turn: Quat,
    pub(crate) hands: [Vec3; 2],
    pub(crate) shoulders: [Vec3; 2],
    pub(crate) chest: Vec3,
    pub(crate) hips: Vec3,
    pub(crate) feet: [Vec3; 2],
}

/// Metres round about a body's bones, as it shades her lamps.
pub(crate) const HEAD_ROUND: f32 = 0.115;
pub(crate) const TRUNK_ROUND: f32 = 0.16;
const ARM_ROUND: f32 = 0.045;
const LEG_ROUND: f32 = 0.085;
const SKIRT_ROUND: f32 = 0.15;
/// From an ankle down to the sole, less the edge's blur, metres.
const SOLE: f32 = 0.05;

impl Marks {
    pub(crate) fn crown(&self) -> Vec3 {
        self.head + self.head_turn * (Vec3::Y * CROWN)
    }

    /// What it shades her lamps with, `to` the world.
    pub(crate) fn shape(&self, to: Mat4, skirted: bool) -> BodyShape {
        let limb = |from: Vec3, end: Vec3, radius: f32| Limb {
            from: to.transform_point3(from),
            to: to.transform_point3(end),
            radius,
        };
        let crown = self.head + self.head_turn * (Vec3::Y * (CROWN * 0.6));
        let leg = if skirted { SKIRT_ROUND } else { LEG_ROUND };
        // Its round end no lower than her sole: through a deck it would shade the ceiling below.
        let end = |foot: Vec3| foot + (self.hips - foot).normalize_or_zero() * (leg - SOLE);
        BodyShape {
            limbs: [
                limb(self.head, crown, HEAD_ROUND),
                limb(self.neck, self.hips, TRUNK_ROUND),
                limb(self.shoulders[0], self.hands[0], ARM_ROUND),
                limb(self.shoulders[1], self.hands[1], ARM_ROUND),
                limb(self.hips, end(self.feet[0]), leg),
                limb(self.hips, end(self.feet[1]), leg),
            ],
        }
    }
}

/// Any mark the figure lacks is guessed from its neck.
pub(crate) fn marks_of(globals: &[Mat4], bones: &Bones) -> Marks {
    let at = |node: Option<usize>| {
        node.and_then(|n| globals.get(n))
            .map(|m| m.w_axis.truncate())
    };
    let neck = at(bones.neck).unwrap_or(Vec3::Y * COLLAR);
    let (head, head_turn) = match bones.head.and_then(|n| globals.get(n)) {
        Some(m) => (
            m.w_axis.truncate(),
            (m.to_scale_rotation_translation().1 * bones.rest_head.inverse()).normalize(),
        ),
        None => (neck + Vec3::Y * 0.15, Quat::IDENTITY),
    };
    let side = [Vec3::X * SHOULDERS, Vec3::NEG_X * SHOULDERS];
    let hands = [0, 1].map(|hand| at(bones.hands[hand]).unwrap_or(neck + side[hand]));
    let shoulders = [0, 1].map(|arm| at(bones.arms[arm]).unwrap_or(neck + side[arm]));
    let chest = at(bones.spine.last().copied()).unwrap_or(neck - Vec3::Y * 0.2);
    let hips = at(bones.spine.first().copied()).unwrap_or(neck - Vec3::Y * 0.5);
    let feet = [0, 1].map(|foot| at(bones.feet[foot]).unwrap_or(hips * Vec3::new(1.0, 0.0, 1.0)));
    Marks {
        neck,
        head,
        head_turn,
        hands,
        shoulders,
        chest,
        hips,
        feet,
    }
}

/// Nodes, left before right, spine parents first; any a figure lacks is left be.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Bones {
    pub(crate) spine: Vec<usize>,
    /// By node: the back and all it carries.
    upper: Vec<bool>,
    pub(crate) neck: Option<usize>,
    pub(crate) head: Option<usize>,
    pub(crate) arms: [Option<usize>; 2],
    pub(crate) forearms: [Option<usize>; 2],
    pub(crate) legs: [Option<usize>; 2],
    pub(crate) shins: [Option<usize>; 2],
    pub(crate) feet: [Option<usize>; 2],
    pub(crate) hands: [Option<usize>; 2],
    /// And back from how it is turned at rest.
    breast: Option<(usize, Quat)>,
    /// Out of each palm, in its hand's own space.
    palms: [Vec3; 2],
    /// How each upper arm and forearm is turned at rest.
    rest_arms: [[Quat; 2]; 2],
    fingers: [Vec<usize>; 2],
    pub(crate) skirt: Option<Skirt>,
    /// How its head's bone is turned at rest.
    rest_head: Quat,
    /// Its ankles over its soles at rest, in its own metres.
    pub(crate) sole: f32,
}

/// Metres an ankle stands over its sole, whatever a figure's rest says.
const SOLE_LEAST: f32 = 0.04;
const SOLE_MOST: f32 = 0.15;

/// Each bone with its hem's, round her from her front; then thigh, calf, foot left and right.
type Skirt = (Vec<(usize, usize)>, [usize; 6]);

impl Bones {
    pub fn of(skeleton: &Skeleton) -> Bones {
        let node = |name: &str| {
            skeleton
                .names
                .iter()
                .position(|n| n.eq_ignore_ascii_case(name))
        };
        let hands = [node("hand_l"), node("hand_r")];
        let mut rest = Vec::new();
        globals_into(skeleton, &skeleton.rest, &mut rest);
        let turned = |node: usize| rest[node].to_scale_rotation_translation().1;
        let back = node("spine_01");
        let mut upper: Vec<bool> = Vec::with_capacity(skeleton.parents.len());
        for (at, parent) in skeleton.parents.iter().enumerate() {
            upper.push(Some(at) == back || parent.is_some_and(|up| upper[up]));
        }
        let (head, feet) = (node("head"), [node("foot_l"), node("foot_r")]);
        let [left, right] = feet.map(|foot| foot.map_or(SOLE_MOST, |foot| rest[foot].w_axis.y));
        Bones {
            rest_head: head.map_or(Quat::IDENTITY, turned),
            sole: left.min(right).clamp(SOLE_LEAST, SOLE_MOST),
            upper,
            spine: ["spine_01", "spine_02", "spine_03"]
                .iter()
                .filter_map(|name| node(name))
                .collect(),
            neck: node("neck_01"),
            head,
            arms: [node("upperarm_l"), node("upperarm_r")],
            forearms: [node("lowerarm_l"), node("lowerarm_r")],
            legs: [node("thigh_l"), node("thigh_r")],
            shins: [node("calf_l"), node("calf_r")],
            feet,
            hands,
            breast: node("spine_03").map(|breast| (breast, turned(breast).inverse())),
            // At rest they look down.
            palms: hands
                .map(|hand| hand.map_or(Vec3::Z, |hand| turned(hand).inverse() * Vec3::NEG_Y)),
            rest_arms: ["_l", "_r"].map(|side| {
                ["upperarm", "lowerarm"]
                    .map(|part| node(&format!("{part}{side}")).map_or(Quat::IDENTITY, turned))
            }),
            fingers: ["_l", "_r"].map(|side| {
                let of_it = |name: &str| {
                    let mut names = ["thumb", "index", "middle", "ring", "pinky"].iter();
                    name.ends_with(side) && names.any(|finger| name.starts_with(finger))
                };
                let nodes = skeleton.names.iter().enumerate();
                let nodes = nodes.filter(|(_, name)| of_it(&name.to_ascii_lowercase()));
                nodes.map(|(node, _)| node).collect()
            }),
            skirt: skirt_of(&node),
        }
    }

    /// Its breast's joint, and how it is turned from rest.
    pub fn breast(&self, globals: &[Mat4]) -> Option<(Vec3, Quat)> {
        let (breast, back) = self.breast?;
        let (_, turn, at) = globals[breast].to_scale_rotation_translation();
        Some((at, (turn * back).normalize()))
    }

    /// Upper arm, forearm and hand.
    pub fn arm(&self, side: usize) -> Option<[usize; 3]> {
        Some([self.arms[side]?, self.forearms[side]?, self.hands[side]?])
    }

    /// And the way out of its palm, in its own space.
    pub fn wrist(&self, side: usize) -> Option<(usize, Vec3)> {
        Some((self.hands[side]?, self.palms[side]))
    }

    /// How its upper arm and forearm are turned at rest.
    pub fn rest_arm(&self, side: usize) -> [Quat; 2] {
        self.rest_arms[side]
    }

    pub fn fingers(&self, side: usize) -> &[usize] {
        &self.fingers[side]
    }

    /// Its head's joint, and how it is turned from rest.
    pub fn head(&self, globals: &[Mat4]) -> Option<(Vec3, Quat)> {
        let (_, turn, at) = globals[self.head?].to_scale_rotation_translation();
        Some((at, (turn * self.rest_head.inverse()).normalize()))
    }

    pub fn feet(&self) -> [Option<usize>; 2] {
        self.feet
    }
}

/// As Unity's `SkirtHang.Of`: `skirt_00` on, each with its hem, at least three, and both legs.
fn skirt_of(node: &dyn Fn(&str) -> Option<usize>) -> Option<Skirt> {
    use drawing::skirt_hang::{HEM, PREFIX};
    let mut bones = Vec::new();
    while let Some(bone) = node(&format!("{PREFIX}{:02}", bones.len())) {
        let hem = node(&format!("{PREFIX}{:02}{HEM}", bones.len()))?;
        bones.push((bone, hem));
    }
    let names = ["thigh_l", "calf_l", "foot_l", "thigh_r", "calf_r", "foot_r"];
    let mut legs = [0; 6];
    for (leg, name) in legs.iter_mut().zip(names) {
        *leg = node(name)?;
    }
    (bones.len() >= 3).then_some((bones, legs))
}

/// `by` is in the figure's own space; all under the node turns with it.
pub(crate) fn turn_at(skeleton: &Skeleton, pose: &mut [Trs], node: usize, by: Quat) {
    if by == Quat::IDENTITY {
        return;
    }
    let over = turned_over(skeleton, pose, node);
    pose[node].r = (over.inverse() * by * over * pose[node].r).normalize();
}

/// A node turned so in the figure's own space, all under it with it.
pub(crate) fn turn_to(skeleton: &Skeleton, pose: &mut [Trs], node: usize, to: Quat) {
    pose[node].r = (turned_over(skeleton, pose, node).inverse() * to).normalize();
}

fn turned_over(skeleton: &Skeleton, pose: &[Trs], node: usize) -> Quat {
    let mut over = Quat::IDENTITY;
    let mut at = skeleton.parents[node];
    while let Some(parent) = at {
        over = pose[parent].r * over;
        at = skeleton.parents[parent];
    }
    over
}

pub fn blend(
    figure: &Figure,
    clips: &[drawing::seat_figure::ClipPlay],
    pose: &mut Vec<Trs>,
    blended: &mut Vec<Trs>,
) {
    let rest = &figure.skeleton.rest;
    blended.clear();
    blended.extend_from_slice(rest);
    let mut weighed = 0.0;
    for play in clips {
        if play.weight <= 0.0 {
            continue;
        }
        let Some(clip) = figure.clip(play.clip.name()) else {
            continue;
        };
        pose.clear();
        pose.extend_from_slice(rest);
        clip.sample(play.time, true, pose);
        weighed += play.weight;
        let share = play.weight / weighed;
        for (into, from) in blended.iter_mut().zip(pose.iter()) {
            *into = into.lerp(from, share);
        }
    }
}

/// A node's turn in the figure's own space.
pub(crate) fn turn_of(skeleton: &Skeleton, pose: &[Trs], node: usize) -> Quat {
    let above = std::iter::successors(skeleton.parents[node], |&up| skeleton.parents[up]);
    above.fold(pose[node].r, |turn, up| pose[up].r * turn)
}

/// Hips and legs by a mix of their own, turned to their left; the back over them faces as it did.
pub(crate) fn over_legs(
    figure: &Figure,
    bones: &Bones,
    (legs, turned): (&[drawing::seat_figure::ClipPlay], f32),
    pose: &mut Vec<Trs>,
    blended: &mut [Trs],
) {
    let Some(&back) = bones.spine.first() else {
        return;
    };
    let turn = turn_of(&figure.skeleton, blended, back);
    let mut lower = Vec::new();
    blend(figure, legs, pose, &mut lower);
    for ((into, from), upper) in blended.iter_mut().zip(lower).zip(&bones.upper) {
        if !upper {
            *into = from;
        }
    }
    let Some(hips) = figure.skeleton.parents[back] else {
        return;
    };
    turn_at(
        &figure.skeleton,
        blended,
        hips,
        Quat::from_rotation_y(turned),
    );
    let under = turn_of(&figure.skeleton, blended, hips);
    blended[back].r = (under.inverse() * turn).normalize();
}

/// Nodes come parents first.
pub fn globals_into(skeleton: &Skeleton, pose: &[Trs], globals: &mut Vec<Mat4>) {
    globals.clear();
    for (node, trs) in pose.iter().enumerate() {
        let local = trs.matrix();
        let global = match skeleton.parents[node] {
            Some(parent) => globals[parent] * local,
            None => local,
        };
        globals.push(global);
    }
}

/// `Skeleton::palette` with its scratch kept between calls.
pub fn palette_into(
    skeleton: &Skeleton,
    pose: &[Trs],
    globals: &mut Vec<Mat4>,
    out: &mut Vec<Mat4>,
) {
    globals_into(skeleton, pose, globals);
    out.clear();
    out.extend(
        skeleton
            .joint_nodes
            .iter()
            .zip(&skeleton.inverse_bind)
            .map(|(&node, bind)| globals[node] * *bind),
    );
}
