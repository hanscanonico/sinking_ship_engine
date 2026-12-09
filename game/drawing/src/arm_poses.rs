//! The poses of a seat's own arms, framed for its eye (Unity's `ArmPoses`; the Godot game's
//! FirstPersonArms.POSES), and the move each stands for, read off the seat's snapshot entry
//! (D5) — what it does on its feet, never the crawl others see it make. Every hand stays clear
//! of the crosshair and the prompt under it, and of the readouts at the bottom left; a pose's
//! elbows hang straight down from shoulders under the eye, so its sleeves rise steeply from the
//! bottom edge rather than slanting in across the readouts.
//!
//! A point is in metres from the eye, x to the right of the view, y up it, z ahead, for a
//! person of the sim's height; `first_person_arms` draws it squashed toward the eye (SQUASH).

use crate::arm_move::ArmMove;
use crate::arm_pose::{mirror, normalized, ArmPose};
use glam::{Vec2, Vec3};
use sim::player_state::{PlayerAction, PlayerBody};
use sim::snapshot_field::{field, Snapshot};
use std::f32::consts::PI;

/// The share of its size the arms are drawn at, about the eye: a picture the same as at full
/// size, but no part of them further from the eye than a body's radius.
pub(crate) const SQUASH: f32 = 0.55;

/// How far under the sea's face a swimmer's hands reach forward, in metres.
pub(crate) const UNDER_FACE: f32 = 0.22;

/// The most the arms are ever drawn at, a share of their size.
pub(crate) const LARGEST: f32 = 5.0;

/// Where the middle of the shoulders is held: under the eye and a little ahead of it.
pub const SHOULDERS: Vec3 = Vec3::new(0.0, -0.26, 0.05);

/// How far either shoulder is from their middle, and an arm's two bones.
pub(crate) const SHOULDER_HALF: f32 = 0.19;
pub const UPPER_ARM: f32 = 0.29;
pub const FOREARM: f32 = 0.26;

/// The way the left elbow hangs from its shoulder: straight down, a little out; the right's is
/// its mirror.
pub(crate) const LEFT_ELBOW: Vec3 = Vec3::new(-0.08, -1.0, -0.05);

/// Seconds a breaststroke takes, and a tread.
pub(crate) const STROKE_SECONDS: f32 = 1.3;
pub(crate) const TREAD_SECONDS: f32 = 2.2;

/// How far a hand pumps fore and aft with a stride at a run's pace, and the speed that is. The
/// swing is drawn as it is, not eased after (a pose comes in by its curve, then holds:
/// `arm_life::coming`), so it is the swing the hands showed when they trailed it.
pub(crate) const SWING_AT_RUN: f32 = 0.045;
pub(crate) const RUN_PACE: f32 = 5.0;

/// Metres a whole stride covers at a run's pace, a step of each foot.
pub(crate) const STRIDE_LENGTH: f32 = 3.4;

/// How the arms ride a run, metres from the eye and degrees.
pub(crate) const BOB_AT_RUN: f32 = 0.012;
pub(crate) const SWAY_AT_RUN: f32 = 0.007;
pub(crate) const ROLL_AT_RUN: f32 = 1.6;

/// How far the arms rise and fall with a breath standing still, metres, how far they come
/// forward with it as the chest fills, and its seconds.
pub(crate) const BREATH: f32 = 0.0035;
pub(crate) const BREATH_AHEAD: f32 = 0.0015;
pub(crate) const BREATH_SECONDS: f32 = 4.2;

/// Seconds the arms take to fall into a new pace, starting or stopping.
pub(crate) const PACE_EASE: f32 = 0.18;

/// What the arms never cover, in pixels of the HUD's canvas (1080 high): a box about the
/// crosshair, its half size; and the readouts at the bottom left, off the canvas' bottom-left
/// corner (x right of its left edge, y up from its bottom one, negative): x, y, width, height.
pub(crate) const CANVAS_HEIGHT: f32 = 1080.0;
pub(crate) const CROSSHAIR_CLEAR: Vec2 = Vec2::new(160.0, 110.0);
pub(crate) const READOUTS_CLEAR: [f32; 4] = [16.0, -232.0, 290.0, 216.0];

/// At rest the fists are up, closed tight: each in line with its forearm but for a little of a
/// real fist's set at the wrist — bent back toward the back of the hand and down toward the
/// little finger —, turned palm in and a little down and away, so the eye sees the backs of the
/// knuckles and the thumb across them rather than the curled fingers' insides. The two are not
/// each other's mirror: the left a little ahead, the right a little nearer and higher, turned
/// a little more and held a shade less tight.
fn rest() -> ArmPose {
    ArmPose::new(
        Vec3::new(-0.16, -0.21, 0.41),
        Vec3::new(0.155, -0.20, 0.39),
        Vec3::new(-0.12, 0.8, 0.6),
        Vec3::new(0.09, 0.8, 0.58),
        Vec3::new(0.83, -0.41, 0.39),
        Vec3::new(-0.86, -0.36, 0.36),
        1.0,
        0.96,
        0.0,
    )
}

fn spreading() -> ArmPose {
    ArmPose::mirrored(
        Vec3::new(-0.15, 0.01, 0.42),
        Vec3::new(-0.3, 1.0, 0.5),
        Vec3::new(0.0, -0.4, 1.0),
        0.0,
        1.0,
    )
}

fn drawn() -> ArmPose {
    ArmPose::mirrored(
        Vec3::new(-0.12, -0.08, 0.28),
        Vec3::new(0.2, 1.0, -0.15),
        Vec3::new(0.8, 0.0, 1.0),
        1.0,
        0.0,
    )
}

fn charged() -> ArmPose {
    ArmPose::mirrored(
        Vec3::new(-0.11, -0.10, 0.25),
        Vec3::new(0.3, 1.0, -0.4),
        Vec3::new(0.8, 0.0, 1.0),
        1.0,
        0.0,
    )
}

fn thrust() -> ArmPose {
    ArmPose::mirrored(
        Vec3::new(-0.15, -0.14, 0.49),
        Vec3::new(0.05, 1.0, 0.15),
        Vec3::new(0.0, 0.0, 1.0),
        0.0,
        0.15,
    )
}

fn guard() -> ArmPose {
    ArmPose::mirrored(
        Vec3::new(-0.12, -0.05, 0.30),
        Vec3::new(0.0, 1.0, -0.15),
        Vec3::new(0.8, 0.0, 1.0),
        1.0,
        0.0,
    )
}

fn knocked() -> ArmPose {
    ArmPose::new(
        Vec3::new(-0.36, -0.50, 0.02),
        Vec3::new(0.30, -0.12, 0.36),
        Vec3::new(-0.6, -0.2, -0.3),
        Vec3::new(1.0, 0.6, 0.4),
        Vec3::new(1.0, 0.0, 0.0),
        Vec3::new(-0.3, -1.0, 0.0),
        1.0,
        1.0,
        0.0,
    )
}

fn stroke_out() -> ArmPose {
    ArmPose::mirrored(
        Vec3::new(-0.07, -0.19, 0.49),
        Vec3::new(0.0, 0.1, 1.0),
        Vec3::new(0.4, -1.0, 0.0),
        0.0,
        0.0,
    )
}

fn stroke_apart() -> ArmPose {
    ArmPose::mirrored(
        Vec3::new(-0.21, -0.27, 0.40),
        Vec3::new(-0.2, 0.0, 1.0),
        Vec3::new(-0.6, -1.0, 0.0),
        0.0,
        0.2,
    )
}

fn hauling() -> ArmPose {
    ArmPose::new(
        Vec3::new(-0.13, -0.20, 0.33),
        Vec3::new(0.16, 0.06, 0.39),
        Vec3::new(0.0, 1.0, 0.4),
        Vec3::new(0.0, 1.0, 0.2),
        Vec3::new(0.2, 0.0, 1.0),
        Vec3::new(-0.2, 0.0, 1.0),
        1.0,
        1.0,
        0.0,
    )
}

/// The share of their size the arms are drawn at in a move, inside her or out, with the eye so
/// high over the sea's face: SQUASH, but a stroke in the open sea as large as brings its hands
/// reaching forward under the face.
pub(crate) fn size_of(arm_move: ArmMove, inside: bool, over_sea: f32) -> f32 {
    if arm_move != ArmMove::Swim || inside || over_sea <= 0.0 {
        return SQUASH;
    }

    ((over_sea + UNDER_FACE) / -stroke_out().left_hand.y).clamp(SQUASH, LARGEST)
}

/// The move of a seat's arms for its snapshot entry: in the air spread, in the sea a stroke or,
/// hauled out of it, a climb; knocked aside in a stagger whatever its hands were doing; a
/// wind-up, a charge or a shove by its action; a guard while it braces.
pub fn of(entry: &Snapshot) -> ArmMove {
    match PlayerBody::from_i32(field(entry, "state").as_i32()) {
        Some(PlayerBody::Airborne) => return ArmMove::Spread,
        Some(PlayerBody::Swimming) => {
            return if field(entry, "climb").as_i32() > 0 {
                ArmMove::Climb
            } else {
                ArmMove::Swim
            }
        }
        _ => {}
    }

    if field(entry, "stagger").as_i32() > 0 {
        return ArmMove::Stagger;
    }

    match PlayerAction::from_i32(field(entry, "action").as_i32()) {
        Some(PlayerAction::Windup) => ArmMove::Windup,
        Some(PlayerAction::Charge) => ArmMove::Charge,
        Some(PlayerAction::Active) => ArmMove::Shove,
        _ if field(entry, "bracing").as_bool() => ArmMove::Brace,
        _ => ArmMove::AtRest,
    }
}

/// The pose of a move; a stroke's at a share of the way round it (0 the hands out together, a
/// half apart).
pub fn pose(arm_move: ArmMove, stroke: f32) -> ArmPose {
    match arm_move {
        ArmMove::Spread => spreading(),
        ArmMove::Windup => drawn(),
        ArmMove::Charge => charged(),
        ArmMove::Shove => thrust(),
        ArmMove::Brace => guard(),
        ArmMove::Stagger => knocked(),
        ArmMove::Swim => ArmPose::lerp(
            &stroke_out(),
            &stroke_apart(),
            0.5 - (0.5 * (stroke * 2.0 * PI).cos()),
        ),
        ArmMove::Climb => hauling(),
        ArmMove::AtRest => rest(),
    }
}

/// Seconds the arms' size and their soaking take to come in with a move (its pose comes in by
/// its own curve: `arm_life::coming`).
pub fn blend(arm_move: ArmMove) -> f32 {
    match arm_move {
        ArmMove::Shove | ArmMove::Stagger => 0.04,
        ArmMove::Windup | ArmMove::Charge | ArmMove::Spread => 0.07,
        ArmMove::Brace => 0.09,
        _ => 0.15,
    }
}

/// How much of a run's pace a speed across the deck is, 0 to 1.
pub fn pace(speed: f32) -> f32 {
    (speed / RUN_PACE).clamp(0.0, 1.0)
}

/// A pose with its hands pumping at a share of the way through a stride, at a share of a run's
/// pace: the left forward as the right goes back, each hand rising and coming in toward the
/// middle as it comes forward. A hand goes back half as far as it comes forward.
pub fn swung(pose: &ArmPose, stride: f32, pace: f32) -> ArmPose {
    let swing = (stride * 2.0 * PI).cos();
    pose.swung(pumped(swing * pace), mirror(pumped(-swing * pace)))
}

/// Where a left hand pumps to, a share of its whole reach forward (1) or back (-1).
fn pumped(share: f32) -> Vec3 {
    let reach = SWING_AT_RUN * if share > 0.0 { share } else { 0.5 * share };
    Vec3::new(0.3 * reach.max(0.0), 0.45 * reach, reach)
}

/// Where the arms ride from their place about the eye at a share of the way through a stride,
/// at a share of a run's pace, so many seconds into their breathing: dipped at each footfall —
/// twice a stride —, swayed toward the foot down and rolled with it (degrees); and standing
/// still, rising and falling with a breath, and coming forward a little as it is drawn in.
pub fn ride(stride: f32, pace: f32, breathing: f32) -> (Vec3, f32) {
    let turn = stride * 2.0 * PI;
    let dip = 0.5 - (0.5 * (2.0 * turn).cos());
    let breath = (1.0 - pace) * (breathing * 2.0 * PI / BREATH_SECONDS).sin();
    let offset = Vec3::new(
        SWAY_AT_RUN * pace * turn.sin(),
        (-BOB_AT_RUN * pace * dip) + BREATH * breath,
        BREATH_AHEAD * breath,
    );
    (offset, ROLL_AT_RUN * pace * turn.sin())
}

/// Whether the arms walk in a move: on the deck, not in the air, the sea or a climb.
pub fn walks(arm_move: ArmMove) -> bool {
    !matches!(arm_move, ArmMove::Spread | ArmMove::Swim | ArmMove::Climb)
}

/// A shoulder: the left's or the right's, for a person of the sim's height.
pub(crate) fn shoulder(left: bool) -> Vec3 {
    SHOULDERS + Vec3::new(if left { -SHOULDER_HALF } else { SHOULDER_HALF }, 0.0, 0.0)
}

/// Where an elbow comes, of an arm of two bones reaching from a shoulder to a wrist and bending
/// toward a way: the wrist pulled in to its reach if it is further.
pub(crate) fn elbow(shoulder: Vec3, wrist: Vec3, bend: Vec3, upper: f32, fore: f32) -> Vec3 {
    let toward = wrist - shoulder;
    let reach = toward
        .length()
        .clamp((upper - fore).abs() + 1e-4, upper + fore - 1e-4);
    let along = normalized(toward);
    let aside = normalized(bend - along * bend.dot(along));
    let cos = ((upper * upper) + (reach * reach) - (fore * fore)) / (2.0 * upper * reach);
    let sin = (1.0 - (cos * cos)).max(0.0).sqrt();
    shoulder + (along * (upper * cos)) + (aside * (upper * sin))
}

/// Where a point ahead of the eye is drawn on the HUD's canvas, in its pixels from its top-left
/// corner, through a horizontal field of view and a window's width over its height; none for a
/// point not ahead of the eye.
pub fn on_canvas(point: Vec3, horizontal_fov_deg: f32, aspect: f32) -> Option<Vec2> {
    if point.z <= 1e-3 {
        return None;
    }

    let across = (horizontal_fov_deg * 0.5).to_radians().tan();
    let up = across / aspect;
    let width = CANVAS_HEIGHT * aspect;
    Some(Vec2::new(
        width * 0.5 * (1.0 + (point.x / point.z / across)),
        CANVAS_HEIGHT * 0.5 * (1.0 - (point.y / point.z / up)),
    ))
}

/// Whether a spot of the canvas, as wide about as given, is clear of the crosshair's box and
/// the readouts'.
pub fn clear(spot: Vec2, aspect: f32, about: f32) -> bool {
    let middle = Vec2::new(CANVAS_HEIGHT * aspect * 0.5, CANVAS_HEIGHT * 0.5);
    let crosshair = (spot.x - middle.x).abs() < CROSSHAIR_CLEAR.x + about
        && (spot.y - middle.y).abs() < CROSSHAIR_CLEAR.y + about;
    let [x, y, width, height] = READOUTS_CLEAR;
    let (x_min, y_min) = (x, CANVAS_HEIGHT + y);
    let readout = spot.x > x_min - about
        && spot.x < x_min + width + about
        && spot.y > y_min - about
        && spot.y < y_min + height + about;
    !crosshair && !readout
}

#[cfg(test)]
mod tests {
    use super::*;
    use sim::player_state::PlayerState;

    /// The windows the zones are tried in, and a horizontal field of view (MatchView.HorizontalFov).
    const ASPECTS: [f32; 2] = [16.0 / 9.0, 16.0 / 10.0];
    const FOV: f32 = 90.0;

    /// How far about a wrist, a knuckle or a sleeve its flesh or cloth reaches, metres.
    const THICK: f32 = 0.045;

    fn poses() -> Vec<(String, ArmPose)> {
        let mut all = Vec::new();
        for arm_move in ArmMove::ALL {
            let strokes = if arm_move == ArmMove::Swim { 8 } else { 1 };
            for at in 0..strokes {
                all.push((
                    format!("{arm_move:?} {at}"),
                    pose(arm_move, at as f32 / 8.0),
                ));
            }
        }

        all
    }

    fn arm(left: bool, wrist: Vec3, fingers: Vec3) -> Vec<Vec3> {
        let bend = if left { LEFT_ELBOW } else { mirror(LEFT_ELBOW) };
        let elbow = elbow(shoulder(left), wrist, bend, UPPER_ARM, FOREARM);
        let mut points = vec![wrist + (fingers * 0.09)];
        points.extend((0..=10).map(|at| wrist.lerp(elbow, at as f32 / 10.0)));
        points
    }

    #[test]
    fn a_seats_entry_names_the_pose_of_its_arms() {
        let mut seat = PlayerState::new(2);
        assert_eq!(of(&seat.to_dict()), ArmMove::AtRest);
        seat.bracing = true;
        assert_eq!(of(&seat.to_dict()), ArmMove::Brace);
        seat.action = PlayerAction::Windup;
        assert_eq!(of(&seat.to_dict()), ArmMove::Windup);
        seat.action = PlayerAction::Charge;
        assert_eq!(of(&seat.to_dict()), ArmMove::Charge);
        seat.action = PlayerAction::Active;
        assert_eq!(of(&seat.to_dict()), ArmMove::Shove);
        seat.action = PlayerAction::Recovery;
        seat.bracing = false;
        assert_eq!(
            of(&seat.to_dict()),
            ArmMove::AtRest,
            "easing out of a shove"
        );

        // Knocked aside whatever its hands were doing; the air and the sea over that.
        seat.action = PlayerAction::Windup;
        seat.stagger_ticks = 4;
        assert_eq!(of(&seat.to_dict()), ArmMove::Stagger);
        seat.body = PlayerBody::Airborne;
        assert_eq!(of(&seat.to_dict()), ArmMove::Spread);
        seat.body = PlayerBody::Swimming;
        assert_eq!(of(&seat.to_dict()), ArmMove::Swim);
        seat.climb_left = 3;
        assert_eq!(of(&seat.to_dict()), ArmMove::Climb);
    }

    #[test]
    fn no_pose_covers_the_crosshair_or_the_readouts() {
        for aspect in ASPECTS {
            let across = (FOV * 0.5).to_radians().tan();
            let pixels = CANVAS_HEIGHT * 0.5 / (across / aspect);
            for (named, pose) in poses() {
                let mut points = arm(true, pose.left_hand, pose.left_fingers);
                points.extend(arm(false, pose.right_hand, pose.right_fingers));
                for point in points {
                    if let Some(spot) = on_canvas(point, FOV, aspect) {
                        assert!(
                            clear(spot, aspect, THICK / point.z * pixels),
                            "{named} covers a zone at {spot} ({point}) in a window of {aspect}"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn no_stride_of_a_run_covers_the_crosshair_or_the_readouts() {
        for aspect in ASPECTS {
            let across = (FOV * 0.5).to_radians().tan();
            let pixels = CANVAS_HEIGHT * 0.5 / (across / aspect);
            for at in 0..16 {
                let pose = swung(&pose(ArmMove::AtRest, 0.0), at as f32 / 16.0, 1.0);
                // The ride is about the eye, the pose squashed toward it.
                let ride = ride(at as f32 / 16.0, 1.0, 0.0).0 / SQUASH;
                let mut points = arm(true, pose.left_hand, pose.left_fingers);
                points.extend(arm(false, pose.right_hand, pose.right_fingers));
                for point in points {
                    if let Some(spot) = on_canvas(point + ride, FOV, aspect) {
                        assert!(
                            clear(spot, aspect, THICK / point.z * pixels),
                            "a stride at {at}/16 covers a zone at {spot}"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn at_a_run_the_hands_pump_and_the_arms_dip_with_each_footfall() {
        let rest = pose(ArmMove::AtRest, 0.0);
        let ahead = swung(&rest, 0.0, 1.0);
        let behind = swung(&rest, 0.5, 1.0);
        assert!(
            ahead.left_hand.z - behind.left_hand.z > 0.06,
            "the left hand pumps"
        );
        assert!(
            ahead.right_hand.z < rest.right_hand.z,
            "the right goes back"
        );
        assert!(
            ahead.left_hand.y > behind.left_hand.y,
            "a hand rises as it comes forward"
        );
        assert!(ride(0.25, 1.0, 0.0).0.y < -0.009);
        assert!(ride(0.75, 1.0, 0.0).0.y < -0.009);
        assert!(ride(0.0, 1.0, 0.0).0.y.abs() < 1e-4);
        assert!((ride(0.25, 1.0, 0.0).0.x + ride(0.75, 1.0, 0.0).0.x).abs() < 1e-4);
        // Standing, a breath of a few millimetres, up and a little forward together.
        let breath = Vec3::new(0.0, BREATH, BREATH_AHEAD).length();
        let mut most: f32 = 0.0;
        for at in 0..32 {
            let (offset, roll) = ride(at as f32 / 8.0, 0.0, at as f32 * BREATH_SECONDS / 32.0);
            assert!(offset.length() <= breath + 1e-5);
            assert!(offset.y * offset.z >= 0.0, "forward as it rises");
            assert_eq!(roll, 0.0);
            most = most.max(offset.length());
        }
        assert!(most > 0.9 * breath && most < 0.005, "{most}");

        assert!(!walks(ArmMove::Swim), "no stride in the sea");
        assert!(walks(ArmMove::Brace));
    }

    #[test]
    fn the_fists_at_rest_are_in_view() {
        let rest = pose(ArmMove::AtRest, 0.0);
        for knuckles in [
            rest.left_hand + (rest.left_fingers * 0.09),
            rest.right_hand + (rest.right_fingers * 0.09),
        ] {
            let spot = on_canvas(knuckles, FOV, 16.0 / 9.0).unwrap();
            assert!(
                spot.y < CANVAS_HEIGHT - 40.0,
                "a fist at rest shows over the bottom edge"
            );
            assert!((0.0..=CANVAS_HEIGHT * 16.0 / 9.0).contains(&spot.x));
        }
    }

    #[test]
    fn as_drawn_no_part_of_the_arms_is_further_than_a_bodys_radius() {
        let radius = 0.4; // the data's body_radius (data/rules/brawl.json)
        for (named, pose) in poses() {
            for point in [
                pose.left_hand + (pose.left_fingers * 0.2),
                pose.right_hand + (pose.right_fingers * 0.2),
                shoulder(true),
                shoulder(false),
            ] {
                let across = Vec2::new(point.x, point.z).length() * SQUASH;
                assert!(
                    across < radius,
                    "{named} reaches through a wall the body stands at"
                );
            }
        }
    }

    #[test]
    fn swimming_in_the_open_sea_the_hands_reach_under_its_face() {
        let stroke = pose(ArmMove::Swim, 0.0);
        for over_sea in [0.1, 0.2, 0.3, 0.45, 0.7] {
            let size = size_of(ArmMove::Swim, false, over_sea);
            for hand in [stroke.left_hand, stroke.right_hand] {
                assert!(
                    (hand.y * size) + over_sea < 0.0,
                    "a hand lies on the sea {over_sea} m under the eye"
                );
            }
        }

        assert_eq!(size_of(ArmMove::Swim, true, 0.3), SQUASH);
        assert_eq!(size_of(ArmMove::AtRest, false, 0.3), SQUASH);
        assert_eq!(size_of(ArmMove::Swim, false, -0.2), SQUASH);
    }
}
