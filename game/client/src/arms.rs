//! Your own arms in first person (D14; Unity's `FirstPersonArms`, its client glue): the seat
//! looked out of is not drawn (`people`), but its sleeves and hands are, on its own figure
//! dressed as its look has it (`FigureLook::on_arms`: its body, its outfit and its cuffs, in its
//! skin and colours), its head drawn at nothing, casting no shadow. `drawing::first_person_arms`
//! says each frame where the hands go from the seat's two snapshot entries; here the figure's
//! skeleton is posed to it (Unity's `ArmsJob`): the standing clip at its start, each arm reached
//! by two bones to its wrist's place (`arm_reach`), its elbow toward the frame's hint, its hand
//! turned to point and face the pose's ways, its fingers closed or spread (`arms_job`).
//!
//! The pose's points are in the eye's axes as Unity had them (x right, y up, z ahead: a
//! left-handed frame), the figure's file right-handed (it faces +Z, its left at +X). A point of
//! the pose is in the figure's space mirrored across x (`MIRROR`), and the eye's axes are
//! placed in the world as `(-right, up, forward)` round the eye: so the hands come where Unity
//! put them, before the eye, and the figure is drawn unmirrored.

use crate::people::{self, globals_into, palette_into, Crowd};
use drawing::arm_reach;
use drawing::arms_job;
use drawing::first_person_arms::{self, ArmsFrame, FirstPersonArms};
use glam::{Mat3, Mat4, Quat, Vec3};
use shoal_asset::figure::{Figure, GpuFigure, Skeleton, Trs};
use shoal_render::{Camera, MaterialHandle, Renderer, SkinnedItem};
use sim::brawl_rules::BrawlRules;
use sim::snapshot_field::Snapshot;
use std::collections::HashMap;

/// The mirror across x between the pose's axes (Unity's) and the figure's.
const MIRROR: Vec3 = Vec3::new(-1.0, 1.0, 1.0);

/// Degrees a finger swings aside at a spread muscle of 1.
const SPREAD: f32 = 10.0;

/// How far out from the palm the thumb lies over the fingers in a fist, a share of the index
/// finger's length: the two's thickness, the thumb's middle on the fingers' backs.
const THUMB_OVER: f32 = 0.2;

/// What the arms are shown from this frame.
pub struct Own<'a> {
    pub seat: usize,
    pub then: &'a Snapshot,
    pub now: &'a Snapshot,
    pub alpha: f32,
    /// Whether the eye is inside her.
    pub inside: bool,
    pub seconds: f32,
    /// How high the eye is over the sea's face.
    pub over_sea: f32,
    /// The up of the floors the seat stands on, in the world (`view::deck_up`): what the arms
    /// heave with as she heels.
    pub deck_up: Vec3,
    pub camera: &'a Camera,
}

/// The eye's axes in the world: its right, up and forward.
pub fn eye_axes(camera: &Camera) -> Mat3 {
    let forward = camera.forward();
    let right = forward.cross(Vec3::Y).normalize_or(Vec3::X);
    let up = right.cross(forward);
    Mat3::from_cols(right, up, forward)
}

/// A transform of the pose's axes as it is in the figure's.
fn mirrored(m: Mat4) -> Mat4 {
    let mirror = Mat4::from_scale(MIRROR);
    mirror * m * mirror
}

/// One arm of the figure, by its nodes.
#[derive(Clone, Debug, PartialEq)]
struct Side {
    upper: usize,
    fore: usize,
    hand: usize,
    /// The four fingers' joints, each finger from its knuckle, in `arms_job::FINGERS`' order
    /// (index, middle, ring, little), and the thumb's.
    fingers: [[usize; 3]; 4],
    thumb: [usize; 3],
    /// The way the hand's fingers point and its palm faces, in its own bone.
    own_fingers: Vec3,
    own_palm: Vec3,
}

/// A figure's skeleton made ready for its arms: its standing pose (the clip `Idle` at its
/// start, its head at nothing) and its two arms.
#[derive(Clone, Debug, PartialEq)]
pub struct Rig {
    pub figure: usize,
    base: Vec<Trs>,
    sides: [Side; 2],
    /// The middle of its upper arms, in its own space, standing.
    shoulders: Vec3,
}

/// A node's place in the figure.
fn place(globals: &[Mat4], node: usize) -> Vec3 {
    globals[node].w_axis.truncate()
}

/// The share of a finger's middle bone its end bone is long: the rig has a joint at the end
/// bone's root and none at its tip.
const END_BONE: f32 = 0.8;

/// Where a finger's tip is (its three joints from its knuckle): past its last joint, the way
/// that joint's bone points (its +y, toward a child), an end bone's length.
fn tip(globals: &[Mat4], joints: &[usize; 3]) -> Vec3 {
    let end = place(globals, joints[2]);
    let length = (end - place(globals, joints[1])).length() * END_BONE;
    end + rotation(&globals[joints[2]]) * Vec3::Y * length
}

fn rotation(m: &Mat4) -> Quat {
    m.to_scale_rotation_translation().1
}

/// Turns a node in the figure's space by a turn (its global turn put through it), its children
/// with it, and makes every node's place again.
fn turn(skeleton: &Skeleton, pose: &mut [Trs], globals: &mut Vec<Mat4>, node: usize, by: Quat) {
    let global = by * rotation(&globals[node]);
    let parent = skeleton.parents[node].map_or(Quat::IDENTITY, |p| rotation(&globals[p]));
    pose[node].r = (parent.inverse() * global).normalize();
    globals_into(skeleton, pose, globals);
}

/// Puts a node's global turn at a turn.
fn set_turn(skeleton: &Skeleton, pose: &mut [Trs], globals: &mut Vec<Mat4>, node: usize, to: Quat) {
    let parent = skeleton.parents[node].map_or(Quat::IDENTITY, |p| rotation(&globals[p]));
    pose[node].r = (parent.inverse() * to).normalize();
    globals_into(skeleton, pose, globals);
}

impl Rig {
    /// The rig of a figure (`which` of the crowd's); none for one without two arms.
    pub fn new(figure: &Figure, which: usize) -> Option<Rig> {
        let skeleton = &figure.skeleton;
        let node = |name: String| skeleton.names.iter().position(|n| *n == name);
        let mut base = skeleton.rest.clone();
        if let Some(idle) = figure.clip("Idle") {
            idle.sample(0.0, true, &mut base);
        }
        if let Some(head) = node("head".into()) {
            base[head].s *= first_person_arms::NO_HEAD;
        }
        let mut globals = Vec::new();
        globals_into(skeleton, &base, &mut globals);
        let at = |n: usize| globals[n].w_axis.truncate();
        let side = |s: &str, left: bool| -> Option<Side> {
            let named = |bone: &str| node(format!("{bone}_{s}"));
            let finger = |name: &str| -> Option<[usize; 3]> {
                Some([
                    named(&format!("{name}_01"))?,
                    named(&format!("{name}_02"))?,
                    named(&format!("{name}_03"))?,
                ])
            };
            let hand = named("hand")?;
            let fingers = [
                finger("index")?,
                finger("middle")?,
                finger("ring")?,
                finger("pinky")?,
            ];
            // The fingers' way from the wrist, the palm across the knuckles (FirstPersonArms.Axes):
            // Unity's `fingers × across` for the right hand, the opposite for the left, is in its
            // left-handed axes; in the figure's right-handed ones the same side is the left
            // hand's `fingers × across` and the right's opposite. The side the real hands' fingers
            // and thumbs curl toward at rest (`the_palm_is_the_side_a_real_hand_curls_toward`).
            let along = at(fingers[1][0]) - at(hand);
            let across = at(fingers[0][0]) - at(fingers[3][0]);
            let palm = along.cross(across) * if left { 1.0 } else { -1.0 };
            let into = rotation(&globals[hand]).inverse();
            Some(Side {
                upper: named("upperarm")?,
                fore: named("lowerarm")?,
                hand,
                fingers,
                thumb: finger("thumb")?,
                own_fingers: (into * along).normalize_or_zero(),
                own_palm: (into * palm).normalize_or_zero(),
            })
        };
        let sides = [side("l", true)?, side("r", false)?];
        let shoulders = (at(sides[0].upper) + at(sides[1].upper)) * 0.5;
        Some(Rig {
            figure: which,
            base,
            sides,
            shoulders,
        })
    }

    /// Where the figure's root stands in the pose's axes mirrored (`ArmsFrame::root`).
    fn root(&self) -> Vec3 {
        arm_poses_shoulders() * MIRROR - self.shoulders
    }

    /// A point of the holder's space (the pose's) in the figure's.
    pub fn to_figure(&self, point: Vec3) -> Vec3 {
        point * MIRROR - self.root()
    }

    /// The figure's root in the world, for an eye at a place with its axes (`eye_axes`).
    pub fn placed(&self, frame: &ArmsFrame, eye: Vec3, axes: Mat3) -> Mat4 {
        let world = Mat4::from_cols(
            (-axes.x_axis).extend(0.0),
            axes.y_axis.extend(0.0),
            axes.z_axis.extend(0.0),
            eye.extend(1.0),
        );
        world * mirrored(frame.holder) * Mat4::from_translation(self.root())
    }

    /// The figure posed for a frame of the arms: every node's turn, into `pose`.
    pub fn pose(
        &self,
        figure: &Figure,
        frame: &ArmsFrame,
        pose: &mut Vec<Trs>,
        globals: &mut Vec<Mat4>,
    ) {
        let skeleton = &figure.skeleton;
        pose.clear();
        pose.extend_from_slice(&self.base);
        // The fingers straight as the rig has them, for the hand to close from.
        for side in &self.sides {
            for &joint in side.fingers.iter().flatten().chain(&side.thumb) {
                pose[joint].r = skeleton.rest[joint].r;
            }
        }
        globals_into(skeleton, pose, globals);
        let p = &frame.pose;
        let hands = [
            (p.left_hand, p.left_fingers, p.left_palm, p.left_fist),
            (p.right_hand, p.right_fingers, p.right_palm, p.right_fist),
        ];
        for (at, (side, (wrist, fingers, palm, fist))) in self.sides.iter().zip(hands).enumerate() {
            let goal = self.to_figure(wrist);
            let hint = self.to_figure(frame.hints[at]);
            let (upper, fore) = arm_reach::reach(
                place(globals, side.upper),
                place(globals, side.fore),
                place(globals, side.hand),
                goal,
                hint,
            );
            turn(skeleton, pose, globals, side.upper, upper);
            turn(skeleton, pose, globals, side.fore, fore);

            let fingers = fingers * MIRROR;
            let palm = palm * MIRROR;
            if let Some(hand) = arm_reach::hand_turn(side.own_fingers, side.own_palm, fingers, palm)
            {
                set_turn(skeleton, pose, globals, side.hand, hand);
            }

            self.close(skeleton, pose, globals, side, fist, p.spread);
        }
    }

    /// Closes a hand (its bone turned already) so far, its fingers spread so far: each finger
    /// swung aside about the palm's way, then bent toward the palm in its own plane — its own
    /// way's and the palm's, about the line across it — each joint as far as its muscle and the
    /// finger have it (`arms_job::closing`); the thumb bent toward the front of the closed index and middle
    /// fingers and swung from its root to lie across them, as far as the hand is closed.
    fn close(
        &self,
        skeleton: &Skeleton,
        pose: &mut [Trs],
        globals: &mut Vec<Mat4>,
        side: &Side,
        fist: f32,
        spread: f32,
    ) {
        // The hand's own ways as its bone now has them, not the pose's: what the fingers
        // bend from.
        let turned = rotation(&globals[side.hand]);
        let along = turned * side.own_fingers;
        let palm = turned * side.own_palm;
        let across = place(globals, side.fingers[0][0]) - place(globals, side.fingers[3][0]);
        let aside_sign = palm.cross(along).dot(across).signum();
        let muscles = arms_job::fingers(fist, spread);
        for (finger, joints) in side.fingers.iter().enumerate() {
            let muscle = muscles[finger + 1];
            let aside =
                Quat::from_axis_angle(palm, (aside_sign * muscle.aside * SPREAD).to_radians());
            turn(skeleton, pose, globals, joints[0], aside);
            // Its plane: its own way and the palm's; its line straight in it, along the hand.
            let way = place(globals, joints[1]) - place(globals, joints[0]);
            let Some(bend) = way.cross(palm).try_normalize() else {
                continue;
            };
            let straight = palm.cross(bend);
            // Each bone set at its angle from that line (the joints' bends summed), whatever
            // the rig's own rest curls it by.
            let mut wanted = 0.0;
            for (j, close) in arms_job::closing(finger, muscle.curl)
                .into_iter()
                .enumerate()
            {
                wanted += close;
                let end = if j < 2 {
                    place(globals, joints[j + 1])
                } else {
                    tip(globals, joints)
                };
                let bone = end - place(globals, joints[j]);
                let now = bone.dot(palm).atan2(bone.dot(straight)).to_degrees();
                let by = Quat::from_axis_angle(bend, (wanted - now).to_radians());
                turn(skeleton, pose, globals, joints[j], by);
            }
        }

        // Where the thumb's tip lies in a fist: over the middle bones of the index and middle
        // fingers, out from the palm past the farthest of them (their middle joints in a fist,
        // their tips on the way to one) by the two's thickness.
        let index = &side.fingers[0];
        let middle =
            |joints: &[usize; 3]| (place(globals, joints[1]) + place(globals, joints[2])) * 0.5;
        let index_length = (place(globals, index[1]) - place(globals, index[0])).length()
            + (place(globals, index[2]) - place(globals, index[1])).length() * (1.0 + END_BONE);
        let mid = (middle(index) + middle(&side.fingers[1])) * 0.5;
        let front = side.fingers[..2]
            .iter()
            .flat_map(|joints| {
                [
                    place(globals, joints[1]),
                    place(globals, joints[2]),
                    tip(globals, joints),
                ]
            })
            .map(|point| (point - mid).dot(palm))
            .fold(0.0, f32::max);
        let over = mid + palm * (front + index_length * THUMB_OVER);
        let thumb = side.thumb;
        let way = place(globals, thumb[2]) - place(globals, thumb[1]);
        if let Some(bend) = way.cross(over - place(globals, thumb[1])).try_normalize() {
            for (&joint, close) in thumb[1..]
                .iter()
                .zip(arms_job::thumb_closing(muscles[0].curl))
            {
                let by = Quat::from_axis_angle(bend, close.to_radians());
                turn(skeleton, pose, globals, joint, by);
            }
        }
        let root = place(globals, thumb[0]);
        let (from, to) = (tip(globals, &thumb) - root, over - root);
        if let (Some(from), Some(to)) = (from.try_normalize(), to.try_normalize()) {
            // It comes over late, the fingers mostly closed, so as not to cross them closing.
            let share = fist.clamp(0.0, 1.0).powi(2);
            let swing = Quat::IDENTITY.slerp(Quat::from_rotation_arc(from, to), share);
            turn(skeleton, pose, globals, thumb[0], swing);
        }
    }
}

/// Where the pose holds the middle of the shoulders (`arm_poses::SHOULDERS`).
fn arm_poses_shoulders() -> Vec3 {
    drawing::arm_poses::SHOULDERS
}

/// A seat's own arms, from frame to frame.
pub struct Arms {
    arms: FirstPersonArms,
    rig: Option<Rig>,
    /// Each seat's arms' parts and their materials, dry and under the sea, made once.
    dressed: HashMap<usize, [Vec<(usize, MaterialHandle)>; 2]>,
    pose: Vec<Trs>,
    globals: Vec<Mat4>,
    joints: Vec<Mat4>,
    /// The holder in the world as last shown, and whether inside her: where its charge's
    /// sparks fly (`seat_charge`, own); none while hidden.
    held: Option<(Mat4, bool)>,
}

impl Arms {
    pub fn new(rules: Option<BrawlRules>) -> Arms {
        Arms {
            arms: FirstPersonArms::new(rules),
            rig: None,
            dressed: HashMap::new(),
            pose: Vec::new(),
            globals: Vec::new(),
            joints: Vec::new(),
            held: None,
        }
    }

    pub fn hide(&mut self) {
        self.arms.hide();
        self.held = None;
    }

    /// The sparks off its fists while a charge is held, flying away from the eye (Unity's
    /// `SeatCharge`, own), as the crowd's are drawn.
    pub fn grains(&self, out: &mut Vec<drawing::gash_fx::Sprite>) {
        if let Some((holder, inside)) = self.held {
            people::charge_sprites(self.arms.charge(), holder, inside, out);
        }
    }

    /// A seat's arms this frame, posed and placed before the eye: its parts into `items`, its
    /// joints onto `palette`.
    #[allow(clippy::too_many_arguments)]
    pub fn show(
        &mut self,
        r: &mut Renderer,
        own: &Own,
        crowd: &Crowd,
        gpu: &[GpuFigure],
        dress: &[MaterialHandle],
        items: &mut Vec<SkinnedItem>,
        palette: &mut Vec<Mat4>,
    ) {
        let axes = eye_axes(own.camera);
        self.arms.feel_deck(own.deck_up);
        let frame = self.arms.show(
            own.seat as i32,
            own.then,
            own.now,
            own.alpha,
            own.inside,
            own.seconds,
            own.over_sea,
            axes,
        );
        let which = crowd.figure_of(own.seat);
        let figure = &crowd.figures()[which];
        if self.rig.as_ref().is_none_or(|rig| rig.figure != which) {
            self.rig = Rig::new(figure, which);
        }
        let Some(rig) = &self.rig else {
            return;
        };
        rig.pose(figure, &frame, &mut self.pose, &mut self.globals);
        palette_into(
            &figure.skeleton,
            &self.pose,
            &mut self.globals,
            &mut self.joints,
        );
        let transform = rig.placed(&frame, own.camera.position, axes);
        let eye = Mat4::from_cols(
            axes.x_axis.extend(0.0),
            axes.y_axis.extend(0.0),
            axes.z_axis.extend(0.0),
            own.camera.position.extend(1.0),
        );
        self.held = Some((eye * frame.holder, frame.inside));
        let palette_offset = palette.len() as u32;
        palette.extend_from_slice(&self.joints);
        let look = crowd.look(own.seat);
        let parts = &gpu[which].parts;
        let dressed = self.dressed.entry(own.seat).or_insert_with(|| {
            let worn: Vec<usize> = (0..parts.len())
                .filter(|&part| look.on_arms(&parts[part].0))
                .collect();
            let made = |soaked: bool, r: &mut Renderer| -> Vec<(usize, MaterialHandle)> {
                worn.iter()
                    .map(|&part| {
                        let mut desc = r.material_desc(dress[part]).clone();
                        desc.casts_shadow = false;
                        if soaked {
                            let under = first_person_arms::UNDER_SEA;
                            desc.base_color = glam::Vec4::new(
                                desc.base_color.x * under.x,
                                desc.base_color.y * under.y,
                                desc.base_color.z * under.z,
                                desc.base_color.w,
                            );
                        }
                        (part, r.add_material(&desc))
                    })
                    .collect()
            };
            [made(false, r), made(true, r)]
        });
        for &(part, material) in &dressed[usize::from(frame.soaked > 0.5)] {
            items.push(SkinnedItem {
                mesh: parts[part].1,
                material,
                transform,
                palette_offset,
                layers: people::layers(frame.inside),
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use drawing::arm_move::ArmMove;
    use shoal_asset::figure::{Channel, Clip, Track};
    use sim::player_state::{PlayerAction, PlayerBody, PlayerState};

    /// A figure of a root, hips, a chest, a neck and head, and two arms of the sim's size with
    /// a hand of five fingers each, hanging at its sides, its palms in: its left at +X.
    fn humanoid() -> Figure {
        let mut names = Vec::new();
        let mut parents = Vec::new();
        let mut rest = Vec::new();
        let mut add = |name: String, parent: Option<usize>, t: Vec3| {
            names.push(name);
            parents.push(parent);
            rest.push(Trs {
                t,
                ..Trs::default()
            });
            names.len() - 1
        };
        let root = add("Root".into(), None, Vec3::ZERO);
        let pelvis = add("pelvis".into(), Some(root), Vec3::new(0.0, 1.0, 0.0));
        let chest = add("spine_03".into(), Some(pelvis), Vec3::new(0.0, 0.38, 0.0));
        let neck = add("neck_01".into(), Some(chest), Vec3::new(0.0, 0.1, 0.0));
        add("head".into(), Some(neck), Vec3::new(0.0, 0.1, 0.0));
        for (s, x) in [("l", 1.0), ("r", -1.0)] {
            let clavicle = add(
                format!("clavicle_{s}"),
                Some(chest),
                Vec3::new(x * 0.05, 0.0, 0.0),
            );
            let upper = add(
                format!("upperarm_{s}"),
                Some(clavicle),
                Vec3::new(x * 0.14, 0.0, 0.0),
            );
            let fore = add(
                format!("lowerarm_{s}"),
                Some(upper),
                Vec3::new(0.0, -0.29, 0.0),
            );
            let hand = add(format!("hand_{s}"), Some(fore), Vec3::new(0.0, -0.26, 0.0));
            for (finger, z) in [
                ("thumb", 0.04),
                ("index", 0.03),
                ("middle", 0.01),
                ("ring", -0.01),
                ("pinky", -0.03),
            ] {
                let first = add(
                    format!("{finger}_01_{s}"),
                    Some(hand),
                    Vec3::new(0.0, -0.08, z),
                );
                let second = add(
                    format!("{finger}_02_{s}"),
                    Some(first),
                    Vec3::new(0.0, -0.03, 0.0),
                );
                add(
                    format!("{finger}_03_{s}"),
                    Some(second),
                    Vec3::new(0.0, -0.025, 0.0),
                );
            }
        }
        let count = names.len();
        Figure {
            skeleton: Skeleton {
                names,
                parents,
                rest,
                joint_nodes: (0..count).collect(),
                inverse_bind: vec![Mat4::IDENTITY; count],
            },
            clips: vec![Clip {
                name: "Idle".into(),
                duration: 1.0,
                tracks: vec![Track {
                    node: 2,
                    channel: Channel::Rotation,
                    times: vec![0.0],
                    values: vec![Quat::IDENTITY.into()],
                    step: false,
                }],
            }],
            parts: Vec::new(),
            materials: Vec::new(),
            images: Vec::new(),
        }
    }

    fn entry(state: &PlayerState) -> Snapshot {
        state.to_dict()
    }

    /// The arms shown for a seat in a state, settled over a second.
    fn settled(state: &PlayerState) -> ArmsFrame {
        let entry = entry(state);
        let mut arms = FirstPersonArms::new(None);
        let mut frame = arms.show(0, &entry, &entry, 1.0, false, 0.0, 0.0, Mat3::IDENTITY);
        for _ in 0..60 {
            frame = arms.show(
                0,
                &entry,
                &entry,
                1.0,
                false,
                1.0 / 60.0,
                0.0,
                Mat3::IDENTITY,
            );
        }
        frame
    }

    fn posed(figure: &Figure, rig: &Rig, frame: &ArmsFrame) -> Vec<Mat4> {
        let (mut pose, mut globals) = (Vec::new(), Vec::new());
        rig.pose(figure, frame, &mut pose, &mut globals);
        globals
    }

    fn node(figure: &Figure, name: &str) -> usize {
        figure
            .skeleton
            .names
            .iter()
            .position(|n| n == name)
            .unwrap()
    }

    /// Each wrist where the pose puts it, as near as the arm reaches.
    fn assert_reached(figure: &Figure, rig: &Rig, frame: &ArmsFrame) {
        let globals = posed(figure, rig, frame);
        for (name, wrist) in [
            ("hand_l", frame.pose.left_hand),
            ("hand_r", frame.pose.right_hand),
        ] {
            let at = globals[node(figure, name)].w_axis.truncate();
            let goal = rig.to_figure(wrist);
            assert!(
                (at - goal).length() < 0.03,
                "{:?} {name}: {at} {goal}",
                frame.arm_move
            );
        }
    }

    #[test]
    fn a_punch_a_brace_and_a_grab_are_each_posed() {
        let figure = humanoid();
        let rig = Rig::new(&figure, 0).expect("two arms");
        let mut punch = PlayerState::new(0);
        punch.action = PlayerAction::Active;
        let mut brace = PlayerState::new(0);
        brace.bracing = true;
        let mut grab = PlayerState::new(0);
        grab.body = PlayerBody::Swimming;
        grab.climb_left = 10;
        let mut hands = Vec::new();
        for (state, wanted) in [
            (punch, ArmMove::Shove),
            (brace, ArmMove::Brace),
            (grab, ArmMove::Climb),
            (PlayerState::new(0), ArmMove::AtRest),
        ] {
            let frame = settled(&state);
            assert_eq!(frame.arm_move, wanted);
            assert_reached(&figure, &rig, &frame);
            let globals = posed(&figure, &rig, &frame);
            hands.push(globals[node(&figure, "hand_r")].w_axis.truncate());
        }
        for (a, b) in [(0, 1), (0, 2), (1, 2), (0, 3)] {
            assert!((hands[a] - hands[b]).length() > 0.05, "{a} and {b} alike");
        }
    }

    #[test]
    fn the_hands_point_their_fingers_the_way_the_pose_has_them() {
        let figure = humanoid();
        let rig = Rig::new(&figure, 0).unwrap();
        let mut state = PlayerState::new(0);
        state.action = PlayerAction::Active;
        let frame = settled(&state);
        let mut pose = Vec::new();
        let mut globals = Vec::new();
        rig.pose(&figure, &frame, &mut pose, &mut globals);
        let hand = rotation(&globals[node(&figure, "hand_l")]);
        let fingers = hand * rig.sides[0].own_fingers;
        let wanted = (frame.pose.left_fingers * MIRROR).normalize();
        assert!(fingers.dot(wanted) > 0.99, "{fingers} {wanted}");
    }

    #[test]
    fn a_fist_closes_the_fingers_an_open_hand_does_not() {
        let figure = humanoid();
        let rig = Rig::new(&figure, 0).unwrap();
        let curl = |fist: f32| {
            let mut frame = settled(&PlayerState::new(0));
            frame.pose.left_fist = fist;
            frame.pose.spread = 0.0;
            let globals = posed(&figure, &rig, &frame);
            let hand = globals[node(&figure, "hand_l")];
            let along = rotation(&hand) * rig.sides[0].own_fingers;
            let first = globals[node(&figure, "index_01_l")].w_axis.truncate();
            let tip = globals[node(&figure, "index_03_l")].w_axis.truncate();
            (tip - first).normalize().dot(along)
        };
        assert!(curl(0.0) > curl(1.0) + 0.5, "{} {}", curl(0.0), curl(1.0));
    }

    #[test]
    fn the_hands_come_before_the_eye_where_unity_put_them() {
        let figure = humanoid();
        let rig = Rig::new(&figure, 0).unwrap();
        let mut state = PlayerState::new(0);
        state.bracing = true;
        let frame = settled(&state);
        let camera = Camera {
            position: Vec3::new(3.0, 1.6, -2.0),
            yaw: 0.7,
            pitch: -0.2,
            ..Camera::default()
        };
        let axes = eye_axes(&camera);
        let placed = rig.placed(&frame, camera.position, axes);
        let globals = posed(&figure, &rig, &frame);
        for (name, wrist) in [
            ("hand_l", frame.pose.left_hand),
            ("hand_r", frame.pose.right_hand),
        ] {
            let drawn = placed.transform_point3(globals[node(&figure, name)].w_axis.truncate());
            let held = frame.holder.transform_point3(wrist);
            let wanted = camera.position + axes * held;
            assert!((drawn - wanted).length() < 0.02, "{name}: {drawn} {wanted}");
        }
        // The left hand is drawn to the left of the view.
        let left = placed.transform_point3(globals[node(&figure, "hand_l")].w_axis.truncate());
        assert!((left - camera.position).dot(axes.x_axis) < 0.0);
        assert!(placed.determinant() > 0.0, "drawn unmirrored");
    }

    #[test]
    fn the_arms_pose_the_same_every_time() {
        let figure = humanoid();
        let run = || {
            let rig = Rig::new(&figure, 0).unwrap();
            let mut state = PlayerState::new(0);
            state.action = PlayerAction::Windup;
            let entry = entry(&state);
            let mut arms = FirstPersonArms::new(None);
            let mut seen = Vec::new();
            for step in 0..20 {
                let eye = Mat3::from_rotation_y(step as f32 * 0.05);
                let frame = arms.show(0, &entry, &entry, 0.5, false, 1.0 / 60.0, 0.0, eye);
                seen.push(posed(&figure, &rig, &frame));
            }
            seen
        };
        assert_eq!(run(), run());
    }

    #[test]
    fn the_small_figure_has_no_arms_to_rig() {
        assert!(Rig::new(&crate::people::tests::small_figure(), 0).is_none());
    }

    // The real figures' hands (`assets/figures`, each as the crowd loads it), closed and open.

    /// Every figure the arms are drawn on, by its file's name, loaded once.
    fn real_figures() -> &'static [(String, Figure)] {
        static FIGURES: std::sync::OnceLock<Vec<(String, Figure)>> = std::sync::OnceLock::new();
        FIGURES.get_or_init(|| {
            crate::people::figure_paths()
                .iter()
                .map(|path| {
                    let name = path.file_stem().unwrap().to_string_lossy().into_owned();
                    let figure = shoal_asset::figure::load_figure(path)
                        .unwrap_or_else(|e| panic!("{}: {e:?}", path.display()));
                    (name, figure)
                })
                .collect()
        })
    }

    /// A hand's own axes as it is posed: its bone's place, the way its fingers point (f), the
    /// side its palm faces (p) and across it (k = f × p).
    struct Hand {
        at: Vec3,
        f: Vec3,
        p: Vec3,
        k: Vec3,
    }

    impl Hand {
        fn of(side: &Side, globals: &[Mat4]) -> Hand {
            let turn = rotation(&globals[side.hand]);
            let f = turn * side.own_fingers;
            let p = turn * side.own_palm;
            Hand {
                at: place(globals, side.hand),
                f,
                p,
                k: f.cross(p),
            }
        }

        /// A point in the hand's axes: (along f, along p, along k).
        fn local(&self, point: Vec3) -> Vec3 {
            let v = point - self.at;
            Vec3::new(v.dot(self.f), v.dot(self.p), v.dot(self.k))
        }
    }

    /// Each hand of a figure posed at rest closed so far and spread so far: for each side
    /// (left, right) its four fingers and its thumb (index first, the thumb last), each as its
    /// three joints and its tip, in the hand's axes.
    fn hands(figure: &Figure, rig: &Rig, fist: f32, spread: f32) -> [[[Vec3; 4]; 5]; 2] {
        let mut frame = settled(&PlayerState::new(0));
        frame.pose.left_fist = fist;
        frame.pose.right_fist = fist;
        frame.pose.spread = spread;
        let globals = posed(figure, rig, &frame);
        std::array::from_fn(|s| {
            let side = &rig.sides[s];
            let hand = Hand::of(side, &globals);
            std::array::from_fn(|finger| {
                let joints = if finger < 4 {
                    &side.fingers[finger]
                } else {
                    &side.thumb
                };
                let mut points = [Vec3::ZERO; 4];
                for (point, &joint) in points.iter_mut().zip(joints) {
                    *point = hand.local(place(&globals, joint));
                }
                points[3] = hand.local(tip(&globals, joints));
                points
            })
        })
    }

    /// A finger's length, knuckle to tip.
    fn length(points: &[Vec3; 4]) -> f32 {
        points.windows(2).map(|w| (w[1] - w[0]).length()).sum()
    }

    /// How far a point is from a bone, its two ends.
    fn from_bone(point: Vec3, a: Vec3, b: Vec3) -> f32 {
        let t = ((point - a).dot(b - a) / (b - a).length_squared()).clamp(0.0, 1.0);
        (point - (a + (b - a) * t)).length()
    }

    /// How far the thumb's tip is from the middle bones of the index and middle fingers, the
    /// nearer.
    fn over(fingers: &[[Vec3; 4]; 5]) -> f32 {
        let thumb = fingers[4][3];
        (0..2)
            .map(|f| from_bone(thumb, fingers[f][1], fingers[f][2]))
            .fold(f32::MAX, f32::min)
    }

    const NAMES: [&str; 5] = ["index", "middle", "ring", "pinky", "thumb"];
    const SIDES: [&str; 2] = ["left", "right"];

    /// The fingertips of every figure's hands at a fist of 0, 0.5 and 1, in millimetres in the
    /// hand's axes from its wrist bone (f along the fingers, p out of the palm, k across); with
    /// each finger's tip's distance from its knuckle as a share of its length, and the way each
    /// of its three bones points, in degrees from f toward p (a fist's about 85, 185, 250; past
    /// 270 the finger coils). To see: `cargo test -p last_one_dry fingertips -- --nocapture`.
    #[test]
    fn fingertips_at_each_fist_printed() {
        for (name, figure) in real_figures() {
            let rig = Rig::new(figure, 0).expect("two arms");
            for fist in [0.0, 0.5, 0.8, 1.0] {
                let hands = hands(figure, &rig, fist, 0.0);
                for (s, fingers) in hands.iter().enumerate() {
                    println!("{name} {} fist {fist}:", SIDES[s]);
                    for (points, finger) in fingers.iter().zip(NAMES) {
                        let t = points[3] * 1000.0;
                        let reach = (points[3] - points[0]).length() / length(points);
                        let mut ways = Vec::new();
                        let mut last = 0.0;
                        for w in points.windows(2) {
                            let bone = w[1] - w[0];
                            let mut way = bone.y.atan2(bone.x).to_degrees();
                            // Unwound from the bone before, so a coil reads past 360.
                            while way < last - 180.0 {
                                way += 360.0;
                            }
                            ways.push(format!("{way:.0}"));
                            last = way;
                        }
                        let over = if finger == "thumb" {
                            format!(" over the fingers {:.0}", over(fingers) * 1000.0)
                        } else {
                            String::new()
                        };
                        println!(
                            "  {finger:6} tip ({:.0} {:.0} {:.0}) reach {reach:.2} bones {}{over}",
                            t.x,
                            t.y,
                            t.z,
                            ways.join("/")
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn the_palm_is_the_side_a_real_hand_curls_toward() {
        // At rest (the clip `Idle`), a hand's fingers curl a little toward its palm and its
        // thumb stands out on the palm's side: the palm the rig reads off the knuckles is there.
        for (name, figure) in real_figures() {
            let rig = Rig::new(figure, 0).expect("two arms");
            let mut globals = Vec::new();
            globals_into(&figure.skeleton, &rig.base, &mut globals);
            for (s, side) in rig.sides.iter().enumerate() {
                let hand = Hand::of(side, &globals);
                for (finger, joints) in side.fingers.iter().chain([&side.thumb]).enumerate() {
                    let knuckle = hand.local(place(&globals, joints[0]));
                    let end = hand.local(tip(&globals, joints));
                    assert!(
                        end.y > knuckle.y,
                        "{name} {} {}: tip {end} knuckle {knuckle}",
                        SIDES[s],
                        NAMES[finger]
                    );
                }
            }
        }
    }

    #[test]
    fn a_real_fist_closes_onto_its_palm() {
        for (name, figure) in real_figures() {
            let rig = Rig::new(figure, 0).expect("two arms");
            let open = hands(figure, &rig, 0.0, 0.0);
            let fist = hands(figure, &rig, 1.0, 0.0);
            for s in 0..2 {
                let what = |finger: usize| format!("{name} {} {}", SIDES[s], NAMES[finger]);
                for finger in 0..4 {
                    let [knuckle, middle, end, tip] = fist[s][finger];
                    let length = length(&fist[s][finger]);
                    // Its tip on the palm's side of its knuckle, back over the palm, near it.
                    assert!(
                        tip.y - knuckle.y > 0.05 * length,
                        "{}: tip {tip} knuckle {knuckle} not on the palm's side",
                        what(finger)
                    );
                    assert!(
                        tip.x < knuckle.x,
                        "{}: tip {tip} not back over the palm",
                        what(finger)
                    );
                    assert!(
                        (tip - knuckle).length() < 0.6 * length,
                        "{}: tip {tip} {:.2} of its length from its knuckle {knuckle}",
                        what(finger),
                        (tip - knuckle).length() / length
                    );
                    // No joint of it out on the back of the hand.
                    for point in [middle, end, tip] {
                        assert!(
                            point.y - knuckle.y > -0.1 * length,
                            "{}: {point} on the back of the hand",
                            what(finger)
                        );
                    }
                    // It bends in one plane, its open way's and the palm's: no twist.
                    let way = open[s][finger][1] - open[s][finger][0];
                    let normal = Vec3::new(way.x, 0.0, way.z).cross(Vec3::Y).normalize();
                    for point in [middle, end, tip] {
                        let off = (point - knuckle).dot(normal);
                        assert!(
                            off.abs() < 0.12 * length,
                            "{}: {point} {:.2} of its length out of its plane",
                            what(finger),
                            off / length
                        );
                    }
                }
                // The tips across the fist in the knuckles' order: none passed through another.
                let order = (fist[s][0][0].z - fist[s][3][0].z).signum();
                for finger in 0..3 {
                    let gap = (fist[s][finger][3].z - fist[s][finger + 1][3].z) * order;
                    assert!(
                        gap > 0.0,
                        "{} tip past the next one's across the hand: {gap}",
                        what(finger)
                    );
                }
                // The thumb across the front of the index and middle fingers' middle bones: out
                // past them from the palm, between their knuckles and their end joints, and
                // over them across the hand, not inside the palm nor on its back.
                let thumb = fist[s][4][3];
                let (index, middle) = (fist[s][0], fist[s][1]);
                let front = (index[1].y + middle[1].y) * 0.5;
                assert!(
                    thumb.y > 0.8 * front,
                    "{}: tip {thumb} behind the fingers' front {front}",
                    what(4)
                );
                let back = index[2].x.min(middle[2].x) - 0.2 * length(&index);
                assert!(
                    thumb.x > back && thumb.x < index[0].x + 0.1 * length(&index),
                    "{}: tip {thumb} not over the middle bones ({back} to {})",
                    what(4),
                    index[0].x
                );
                let ring = fist[s][2][0].z;
                assert!(
                    (thumb.z - ring) * order > 0.0
                        && (thumb.z - index[0].z) * order < 0.2 * length(&index),
                    "{}: tip {thumb} not across the index and middle (ring at {ring}, index at {})",
                    what(4),
                    index[0].z
                );
                // On them, not sunk into them nor standing off.
                let on = over(&fist[s]) / length(&index);
                assert!(
                    (0.12..0.35).contains(&on),
                    "{}: tip {on:.2} of the index's length off the fingers",
                    what(4)
                );
            }
        }
    }

    #[test]
    fn a_real_hand_closing_keeps_its_fingers_apart() {
        // On the way to a fist (the arms at rest hold 0.8) no fingertip passes another across
        // the hand and the thumb comes over without going through the fingers.
        for (name, figure) in real_figures() {
            let rig = Rig::new(figure, 0).expect("two arms");
            for fist in [0.25, 0.5, 0.65, 0.8, 0.9] {
                let hands = hands(figure, &rig, fist, 0.0);
                for (s, fingers) in hands.iter().enumerate() {
                    let what = format!("{name} {} fist {fist}", SIDES[s]);
                    let order = (fingers[0][0].z - fingers[3][0].z).signum();
                    for finger in 0..3 {
                        let gap = (fingers[finger][3].z - fingers[finger + 1][3].z) * order;
                        assert!(gap > 0.0, "{what}: {} past the next", NAMES[finger]);
                    }
                    let on = over(fingers) / length(&fingers[0]);
                    assert!(on > 0.12, "{what}: thumb {on:.2} into the fingers");
                }
            }
        }
    }

    #[test]
    fn a_real_open_hand_stays_open() {
        for (name, figure) in real_figures() {
            let rig = Rig::new(figure, 0).expect("two arms");
            for spread in [0.0, 1.0] {
                let open = hands(figure, &rig, 0.0, spread);
                for s in 0..2 {
                    let what = |finger: usize| {
                        format!("{name} {} {} spread {spread}", SIDES[s], NAMES[finger])
                    };
                    for (finger, points) in open[s][..4].iter().enumerate() {
                        let [knuckle, _, _, tip] = *points;
                        let length = length(points);
                        // Long, a relaxed hand's curl toward the palm and none back.
                        assert!(
                            (tip - knuckle).length() > 0.85 * length,
                            "{}: tip {tip} curled",
                            what(finger)
                        );
                        assert!(
                            tip.y >= knuckle.y && tip.x > knuckle.x,
                            "{}: tip {tip} bent back or round, knuckle {knuckle}",
                            what(finger)
                        );
                    }
                    let order = (open[s][0][0].z - open[s][3][0].z).signum();
                    for finger in 0..3 {
                        let gap = (open[s][finger][3].z - open[s][finger + 1][3].z) * order;
                        assert!(gap > 0.0, "{}: tips crossed", what(finger));
                    }
                    // The thumb out to the index's side, not tucked.
                    let thumb = open[s][4][3];
                    assert!(
                        (thumb.z - open[s][0][0].z) * order > 0.0,
                        "{}: tip {thumb} tucked",
                        what(4)
                    );
                }
            }
        }
    }

    #[test]
    fn a_real_fist_at_rest_sits_on_its_wrist_as_a_real_one_does() {
        // Each fist at rest a little bent back at the wrist and down toward its little finger,
        // never curled in toward its palm; its palm turned from the eye, so the eye sees the
        // backs of its knuckles; and the two hands not set alike.
        let camera = Camera {
            position: Vec3::ZERO,
            yaw: 0.4,
            pitch: -0.1,
            ..Camera::default()
        };
        let axes = eye_axes(&camera);
        for (name, figure) in real_figures() {
            let rig = Rig::new(figure, 0).expect("two arms");
            let frame = settled(&PlayerState::new(0));
            let globals = posed(figure, &rig, &frame);
            let placed = rig.placed(&frame, camera.position, axes);
            let mut set = Vec::new();
            for (s, side) in rig.sides.iter().enumerate() {
                let what = format!("{name} {}", SIDES[s]);
                let hand = Hand::of(side, &globals);
                let forearm = (hand.at - place(&globals, side.fore)).normalize();
                let palm = (hand.p - forearm * hand.p.dot(forearm)).normalize();
                let across =
                    place(&globals, side.fingers[3][0]) - place(&globals, side.fingers[0][0]);
                let ulnar =
                    (across - forearm * across.dot(forearm) - palm * across.dot(palm)).normalize();
                let back = (-hand.f.dot(palm)).atan2(hand.f.dot(forearm)).to_degrees();
                let down = hand.f.dot(ulnar).atan2(hand.f.dot(forearm)).to_degrees();
                assert!((3.0..25.0).contains(&back), "{what}: bent back {back:.1}");
                assert!(
                    (0.0..15.0).contains(&down),
                    "{what}: toward the little finger {down:.1}"
                );
                let seen = placed.transform_point3(hand.at) - camera.position;
                let facing = placed.transform_vector3(hand.p).normalize();
                assert!(
                    facing.dot(seen.normalize()) > 0.1,
                    "{what}: its palm to the eye {:.2}",
                    facing.dot(seen.normalize())
                );
                set.push((back, down));
            }
            let (left, right) = (set[0], set[1]);
            assert!(
                (left.0 - right.0).abs() + (left.1 - right.1).abs() > 2.0,
                "{name}: the two fists set alike {left:?} {right:?}"
            );
        }
    }
}
