//! A seat's own arms' poses, in metres from the eye (x right, y up, z ahead), clear of the HUD.

use crate::arm_move::ArmMove;
use crate::arm_pose::{mirror, normalized, ArmPose};
use crate::eye::EYE_HEIGHT;
use crate::loose_view::{HELD_AHEAD, HELD_HEIGHT};
use crate::ship_drawing::RUNG_SPACING;
use glam::{Vec2, Vec3};
use sim::player_state::{PlayerAction, PlayerBody};
use sim::snapshot_field::{field, Snapshot};
use std::f32::consts::PI;

/// Drawn shrunk about the eye: the same picture, but no part further than a body's radius.
pub(crate) const SQUASH: f32 = 0.55;

/// How far under the sea's face a swimmer's hands reach forward, in metres.
pub(crate) const UNDER_FACE: f32 = 0.22;

pub(crate) const LARGEST: f32 = 5.0;
/// The same inside her, where a wall is within reach and the water is seen into.
const UNDER_FACE_INSIDE: f32 = 0.08;
const LARGEST_INSIDE: f32 = 1.6;
const LOWERED: f32 = 0.2;

pub const SHOULDERS: Vec3 = Vec3::new(0.0, -0.26, 0.05);

pub(crate) const SHOULDER_HALF: f32 = 0.19;

/// Straight down, a little out; the right's is its mirror.
pub(crate) const LEFT_ELBOW: Vec3 = Vec3::new(-0.08, -1.0, -0.05);

pub(crate) const STROKE_SECONDS: f32 = 1.3;
pub(crate) const TREAD_SECONDS: f32 = 2.2;

/// Drawn as it is, not eased after (`arm_life::coming`), so the hands show the swing they trailed.
pub(crate) const SWING_AT_RUN: f32 = 0.045;
pub(crate) const RUN_PACE: f32 = 5.0;

/// Metres a whole stride covers at a run's pace, a step of each foot.
pub(crate) const STRIDE_LENGTH: f32 = 3.4;

/// Metres from the eye, and degrees.
pub(crate) const BOB_AT_RUN: f32 = 0.012;
pub(crate) const SWAY_AT_RUN: f32 = 0.007;
pub(crate) const ROLL_AT_RUN: f32 = 1.6;

/// Metres up and ahead with a breath standing still, and its seconds.
pub(crate) const BREATH: f32 = 0.0035;
pub(crate) const BREATH_AHEAD: f32 = 0.0015;
pub(crate) const BREATH_SECONDS: f32 = 4.2;

pub(crate) const PACE_EASE: f32 = 0.18;

/// Canvas pixels: the crosshair's half box; the readouts' x, y (up from the bottom), width, height.
pub(crate) const CANVAS_HEIGHT: f32 = 1080.0;
pub(crate) const CROSSHAIR_CLEAR: Vec2 = Vec2::new(160.0, 110.0);
pub(crate) const READOUTS_CLEAR: [f32; 4] = [16.0, -232.0, 290.0, 216.0];

/// Fists up, palm in, backs of the knuckles seen; deliberately not mirrors.
fn rest() -> ArmPose {
    ArmPose {
        left_hand: Vec3::new(-0.16, -0.21, 0.41),
        right_hand: Vec3::new(0.155, -0.20, 0.39),
        left_fingers: Vec3::new(-0.12, 0.8, 0.6),
        right_fingers: Vec3::new(0.09, 0.8, 0.58),
        left_palm: Vec3::new(0.83, -0.41, 0.39),
        right_palm: Vec3::new(-0.86, -0.36, 0.36),
        left_fist: 1.0,
        right_fist: 0.96,
        spread: 0.0,
    }
    .normalized()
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

/// How far left a landed shove's left wrist goes, metres: further, its arm is over the readouts.
const LANDS_LEFT: f32 = -0.23;

/// Metres a landed shove goes aside and down at most, and its hands' middles are apart by half.
const LANDS_ASIDE: f32 = 0.18;
const LANDS_LOW: f32 = -0.36;
const LANDS_APART: f32 = 0.11;

/// Metres from a wrist to the middle of its palm.
const TO_PALM: f32 = 0.09;

/// A shove's hands on the way from the eye to `chest`, over it as it is seen; no arm is as long.
pub(crate) fn landing(chest: Vec3) -> ArmPose {
    let thrown = thrust();
    let ahead = thrown.left_hand.z;
    if chest.z < 0.2 {
        return thrown;
    }
    let over = chest * (ahead / chest.z);
    let aside = over.x.clamp(-LANDS_ASIDE, LANDS_ASIDE);
    // Aside, the inner hand would come over the crosshair, so both go under it.
    let most = thrown.left_hand.y - (aside.abs() * 2.5).min(0.12);
    let up = (over.y - TO_PALM).clamp(LANDS_LOW, most);
    let low = ((thrown.left_hand.y - up) / 0.12).min(1.0);
    let apart = thrown.right_hand.x + (LANDS_APART - thrown.right_hand.x) * low;
    let palm = Vec3::new(aside, up + TO_PALM, ahead);
    ArmPose {
        left_hand: Vec3::new((aside - apart).max(LANDS_LEFT), up, ahead),
        right_hand: Vec3::new(aside + apart, up, ahead),
        left_palm: palm,
        right_palm: palm,
        ..thrown
    }
    .normalized()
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
    ArmPose {
        left_hand: Vec3::new(-0.36, -0.50, 0.02),
        right_hand: Vec3::new(0.30, -0.12, 0.36),
        left_fingers: Vec3::new(-0.6, -0.2, -0.3),
        right_fingers: Vec3::new(1.0, 0.6, 0.4),
        left_palm: Vec3::new(1.0, 0.0, 0.0),
        right_palm: Vec3::new(-0.3, -1.0, 0.0),
        left_fist: 1.0,
        right_fist: 1.0,
        spread: 0.0,
    }
    .normalized()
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
    ArmPose {
        left_hand: Vec3::new(-0.13, -0.20, 0.33),
        right_hand: Vec3::new(0.16, 0.06, 0.39),
        left_fingers: Vec3::new(0.0, 1.0, 0.4),
        right_fingers: Vec3::new(0.0, 1.0, 0.2),
        left_palm: Vec3::new(0.2, 0.0, 1.0),
        right_palm: Vec3::new(-0.2, 0.0, 1.0),
        left_fist: 1.0,
        right_fist: 1.0,
        spread: 0.0,
    }
    .normalized()
}

/// Metres ahead of the eye a climber's wrists are, and a wrist hangs under the rung its fist is on.
const RUNGS_AHEAD: f32 = 0.35;
const UNDER_RUNG: f32 = 0.07;
/// Metres over the eye a hand takes hold; the share of the climb each hand spends reaching.
const HOLDS_AT: f32 = 0.2;
const REACHING: f32 = 0.4;
/// Metres under the eye a hand is drawn at most: out of the picture.
const LEFT_BEHIND: f32 = -0.45;

/// Hand over hand up the rungs under a deck's edge `top` metres over the eye, the eye pitched so.
pub(crate) fn climbing(top: f32, pitch: Vec2) -> ArmPose {
    let hauling = hauling();
    let (left, left_fist) = on_rungs(top, 0.0);
    let (right, right_fist) = on_rungs(top, 1.0);
    let hand = |x: f32, y: f32| pitched(Vec3::new(x, y, RUNGS_AHEAD), pitch);
    ArmPose {
        left_hand: hand(hauling.left_hand.x, left),
        right_hand: hand(hauling.right_hand.x, right),
        left_fingers: pitched(hauling.left_fingers, pitch),
        right_fingers: pitched(hauling.right_fingers, pitch),
        left_palm: pitched(hauling.left_palm, pitch),
        right_palm: pitched(hauling.right_palm, pitch),
        left_fist,
        right_fist,
        spread: 0.0,
    }
}

/// A wrist's height over the eye and how closed its fist is; `odd` 1 for the hand on odd rungs.
fn on_rungs(top: f32, odd: f32) -> (f32, f32) {
    let (rung, fist) = rung_held(top, odd);
    ((rung - UNDER_RUNG).max(LEFT_BEHIND), fist)
}

/// The height over the eye of the rung one hand is on or on its way to, and its fist.
pub fn rung_held(top: f32, odd: f32) -> (f32, f32) {
    // Rungs from the deck's edge down, the edge being 0 and the last a hand can hold.
    let reach = (HOLDS_AT - top) / RUNG_SPACING;
    let turn = (reach - odd) * 0.5;
    let held = (turn.floor() * 2.0) + odd;
    let going = ((turn - turn.floor() - (1.0 - REACHING)) / REACHING).max(0.0);
    let (from, to) = (held.min(0.0), (held + 2.0).min(0.0));
    let rung = from + ((to - from) * going * going * (3.0 - (2.0 * going)));
    let open = if to > from { (going * PI).sin() } else { 0.0 };
    (top + (rung * RUNG_SPACING), 1.0 - (0.7 * open))
}

/// Metres over the eye hands lie flat under an edge out of reach, and over which they close.
const FLAT_AT: f32 = 0.12;
const CLOSES: f32 = 0.12;
/// Metres a wrist stands over the edge its palm is on.
const OVER_EDGE: f32 = 0.06;

/// Both hands up a side to its edge `top` metres over the eye, then on it as the eye goes by.
pub(crate) fn mounting(top: f32, pitch: Vec2) -> ArmPose {
    let on = 1.0 - ((top - FLAT_AT) / CLOSES).clamp(0.0, 1.0);
    let hand = |x: f32, below: f32| {
        let wrist = top.min(FLAT_AT) + (OVER_EDGE * on) - (below * (1.0 - on));
        pitched(Vec3::new(x, wrist.max(LEFT_BEHIND), RUNGS_AHEAD), pitch)
    };
    // Up her side, then over the edge: fingers ahead, palms down on it.
    let fingers = Vec3::new(0.0, 1.0 - on, 0.15 + on);
    let palm = Vec3::new(0.0, -on, 1.0 - on);
    ArmPose {
        left_hand: hand(-0.16, 0.1),
        right_hand: hand(0.17, 0.02),
        left_fingers: pitched(fingers + Vec3::new(0.12, 0.0, 0.0), pitch),
        right_fingers: pitched(fingers - Vec3::new(0.08, 0.0, 0.0), pitch),
        left_palm: pitched(palm, pitch),
        right_palm: pitched(palm, pitch),
        left_fist: 0.1 + (0.25 * on),
        right_fist: 0.1 + (0.25 * on),
        spread: 0.25,
    }
    .normalized()
}

/// Metres a wrist stays off the wall its palm is on, and how near and far one is drawn.
const PALM: f32 = 0.05;
const PRESSED: std::ops::RangeInclusive<f32> = 0.2..=0.46;

/// Open hands on a wall `away` metres off that faces `toward` the eye (x right, y ahead).
pub(crate) fn pressing(toward: Vec2, away: f32, pitch: Vec2) -> ArmPose {
    let hand = |x: f32, y: f32| {
        let ahead = (away - PALM + (x * toward.x)) / -toward.y;
        pitched(
            Vec3::new(x, y, ahead.clamp(*PRESSED.start(), *PRESSED.end())),
            pitch,
        )
    };
    let palm = pitched(Vec3::new(-toward.x, 0.0, -toward.y), pitch);
    ArmPose {
        left_hand: hand(-0.13, -0.08),
        right_hand: hand(0.14, -0.05),
        left_fingers: pitched(Vec3::new(0.12, 1.0, 0.0), pitch),
        right_fingers: pitched(Vec3::new(-0.08, 1.0, 0.0), pitch),
        left_palm: palm,
        right_palm: palm,
        left_fist: 0.05,
        right_fist: 0.08,
        spread: 0.3,
    }
    .normalized()
}

/// Metres from a held ring's middle to the knuckles over its outer edge, and wrist to knuckles.
const RING_GRIP: f32 = 0.3;
const TO_KNUCKLES: f32 = 0.09;

/// Hands laid over a ring's top, either side of it: its middle, up and facing in the eye's axes.
pub(crate) fn carrying(middle: Vec3, up: Vec3, facing: Vec3) -> ArmPose {
    let across = up.cross(facing);
    let hand = |side: f32| {
        let out = (up * 0.8) + (across * 0.6 * side);
        let fingers = (facing - (out * 0.4)).normalize();
        let wrist = middle + (out * RING_GRIP) - (fingers * TO_KNUCKLES);
        (wrist, fingers, -out)
    };
    let (left_hand, left_fingers, left_palm) = hand(-1.0);
    let (right_hand, right_fingers, right_palm) = hand(1.0);
    ArmPose {
        left_hand,
        right_hand,
        left_fingers,
        right_fingers,
        left_palm,
        right_palm,
        left_fist: 0.4,
        right_fist: 0.45,
        spread: 0.1,
    }
    .normalized()
}

/// What is level ahead, in the axes of an eye pitched by a turn of this cosine and sine.
fn pitched(level: Vec3, pitch: Vec2) -> Vec3 {
    let (cos, sin) = (pitch.x, pitch.y);
    Vec3::new(
        level.x,
        (level.y * cos) - (level.z * sin),
        (level.y * sin) + (level.z * cos),
    )
}

/// SQUASH, but a stroke is as large as puts its hands under the water's face.
pub(crate) fn size_of(arm_move: ArmMove, inside: bool, over_water: f32) -> f32 {
    if arm_move != ArmMove::Swim || over_water <= 0.0 {
        return SQUASH;
    }

    let (under, largest) = if inside {
        (UNDER_FACE_INSIDE, LARGEST_INSIDE)
    } else {
        (UNDER_FACE, LARGEST)
    };
    ((over_water + under) / -stroke_out().left_hand.y).clamp(SQUASH, largest)
}

/// Metres the hands still stand over the water at that size, inside her.
pub(crate) fn short_of(arm_move: ArmMove, inside: bool, over_water: f32, size: f32) -> f32 {
    if arm_move != ArmMove::Swim || !inside || over_water <= 0.0 {
        return 0.0;
    }
    (over_water + UNDER_FACE_INSIDE + stroke_out().left_hand.y * size).clamp(0.0, LOWERED)
}

pub fn of(entry: &Snapshot) -> ArmMove {
    // Hanging by a hold, or pulling itself up it, its hands reach up as a climber's (ADR 0106).
    if field(entry, "hang").as_i32() != 0 {
        return ArmMove::Climb;
    }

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
        _ if field(entry, "scrambling").as_bool() => ArmMove::Climb,
        _ => ArmMove::AtRest,
    }
}

/// `stroke`: a share of the way round, 0 the hands out together, a half apart.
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
        ArmMove::Press => pressing(Vec2::NEG_Y, 0.4, Vec2::X),
        ArmMove::Carry => {
            let below = HELD_HEIGHT as f32 - EYE_HEIGHT;
            carrying(Vec3::new(0.0, below, HELD_AHEAD as f32), Vec3::Y, Vec3::Z)
        }
        ArmMove::AtRest => rest(),
    }
}

/// Seconds the arms' size takes to come in (the pose has its own: `arm_life::coming`).
pub fn blend(arm_move: ArmMove) -> f32 {
    match arm_move {
        ArmMove::Shove | ArmMove::Stagger => 0.04,
        ArmMove::Windup | ArmMove::Charge | ArmMove::Spread => 0.07,
        ArmMove::Brace => 0.09,
        _ => 0.15,
    }
}

pub fn pace(speed: f32) -> f32 {
    (speed / RUN_PACE).clamp(0.0, 1.0)
}

/// The hands pumping, left forward as right goes back, rising and coming in as they come forward.
pub fn swung(pose: &ArmPose, stride: f32, pace: f32) -> ArmPose {
    let swing = (stride * 2.0 * PI).cos();
    pose.swung(pumped(swing * pace), mirror(pumped(-swing * pace)))
}

/// A left hand, `share` forward (1) or back (-1); back goes half as far.
fn pumped(share: f32) -> Vec3 {
    let reach = SWING_AT_RUN * if share > 0.0 { share } else { 0.5 * share };
    Vec3::new(0.3 * reach.max(0.0), 0.45 * reach, reach)
}

/// Dipped at each footfall, swayed and rolled (degrees) toward the foot down; still, breathing.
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

pub fn walks(arm_move: ArmMove) -> bool {
    !matches!(arm_move, ArmMove::Spread | ArmMove::Swim | ArmMove::Climb)
}

pub(crate) fn shoulder(left: bool) -> Vec3 {
    SHOULDERS + Vec3::new(if left { -SHOULDER_HALF } else { SHOULDER_HALF }, 0.0, 0.0)
}

/// Two-bone reach toward `bend`; a wrist past the arm's reach is pulled in to it.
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

    const UPPER_ARM: f32 = 0.29;
    const FOREARM: f32 = 0.26;

    /// In canvas pixels from its top-left corner; none for a point not ahead of the eye.
    fn on_canvas(point: Vec3, horizontal_fov_deg: f32, aspect: f32) -> Option<Vec2> {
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

    const ASPECTS: [f32; 2] = [16.0 / 9.0, 16.0 / 10.0];
    /// MatchView.HorizontalFov.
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
        for (aside, up) in (-6..=6).flat_map(|x| (-6..=3).map(move |y| (x, y))) {
            let chest = Vec3::new(aside as f32 * 0.1, up as f32 * 0.1, 0.8);
            all.push((format!("a shove landing at {chest}"), landing(chest)));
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

        assert!(size_of(ArmMove::Swim, true, 0.3) <= LARGEST_INSIDE);
        assert_eq!(size_of(ArmMove::Swim, true, -0.1), SQUASH);
        assert_eq!(size_of(ArmMove::AtRest, false, 0.3), SQUASH);
        assert_eq!(size_of(ArmMove::Swim, false, -0.2), SQUASH);
    }
}
