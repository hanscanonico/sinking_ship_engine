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

/// Degrees a finger's every joint closes by from straight, from an open hand's muscle to a
/// fist's (`arms_job::OPEN` to `CURLED`), before the fist's own `arms_job::beyond`.
const CURL_RANGE: f32 = 70.0;

/// Degrees a finger swings aside at a spread muscle of 1; and the thumb across the fist.
const SPREAD: f32 = 10.0;
const THUMB_ACROSS: f32 = 35.0;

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
            // the right hand's `fingers × across`, its opposite the left's: so seen on the GPU, the
            // other sign bending the fingers back over the hand (the tests can't tell the two apart).
            let along = at(fingers[1][0]) - at(hand);
            let across = at(fingers[0][0]) - at(fingers[3][0]);
            let palm = along.cross(across) * if left { -1.0 } else { 1.0 };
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

            // Each finger closes toward the palm about the knuckles' line, as far as its muscle
            // (`arms_job::fingers`) and the fist's own closing past the rig's (`beyond`) take it;
            // swings aside about the palm's way; the thumb curls half as far and comes across.
            let knuckles = fingers.cross(palm).normalize_or_zero();
            let across = place(globals, side.fingers[0][0]) - place(globals, side.fingers[3][0]);
            let aside_sign = palm.cross(fingers).dot(across).signum();
            let muscles = arms_job::fingers(fist, p.spread);
            let closing = |curl: f32| (1.0 - curl) * 0.5 * CURL_RANGE;
            for (finger, joints) in side.fingers.iter().enumerate() {
                let muscle = muscles[finger + 1];
                let aside =
                    Quat::from_axis_angle(palm, (aside_sign * muscle.aside * SPREAD).to_radians());
                turn(skeleton, pose, globals, joints[0], aside);
                let close = (closing(muscle.curl) + arms_job::beyond(fist)).to_radians();
                for &joint in joints {
                    turn(
                        skeleton,
                        pose,
                        globals,
                        joint,
                        Quat::from_axis_angle(knuckles, close),
                    );
                }
            }
            let thumb = muscles[0];
            let tuck =
                Quat::from_axis_angle(fingers, (-aside_sign * fist * THUMB_ACROSS).to_radians());
            turn(skeleton, pose, globals, side.thumb[0], tuck);
            for &joint in &side.thumb {
                let close = (closing(thumb.curl) * 0.5).to_radians();
                turn(
                    skeleton,
                    pose,
                    globals,
                    joint,
                    Quat::from_axis_angle(knuckles, close),
                );
            }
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
        }
    }

    pub fn hide(&mut self) {
        self.arms.hide();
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
}
