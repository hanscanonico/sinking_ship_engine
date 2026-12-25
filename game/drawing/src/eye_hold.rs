//! On a listing ship the eye leans past the body's radius: held short of what blocks sight.

use sim::her_side::HerSide;
use sim::ship_pose::ShipPose;
use sim::surfaces::Surfaces;
use sim::vec3::Vec3;

/// The camera's near plane out to its corners at the widest field of view, with room to spare.
pub(crate) const CLEARANCE: f64 = 0.15;

/// Halvings: to under a centimetre of a 1 m lean.
pub(crate) const STEPS: i32 = 7;

/// What an eye is let near a wall in time: room for its own hands on it, within a body's radius.
const FACE_CLEARANCE: f64 = 0.32;

/// Back along its lean from the body's upright, CLEARANCE short of what blocks it.
pub fn held(here: &Surfaces, pose: &ShipPose, feet: Vec3, eye: Vec3) -> Vec3 {
    held_short(here, pose, feet, eye, CLEARANCE)
}

/// Metres of its lean an eye keeps: at once at most, and what it comes to in time.
pub fn leans(here: &Surfaces, pose: &ShipPose, feet: Vec3, eye: Vec3) -> [f64; 2] {
    let upright = Vec3::new(feet.x, eye.y, feet.z);
    [CLEARANCE, FACE_CLEARANCE]
        .map(|short| upright.distance_to(held_short(here, pose, feet, eye, short)))
}

/// Metres an eye's lean gives or takes in a tick on its way to what it comes to.
const LEAN_STEP: f64 = 0.02;

/// Its lean a tick on from `was`: a step toward `to`, never over `most`.
pub fn leant(was: f64, [most, to]: [f64; 2]) -> f64 {
    let step = (to - was).clamp(-LEAN_STEP, LEAN_STEP);
    (was + step).min(most)
}

/// Half a head, and a hat's brim.
pub(crate) const CROWN_CLEARANCE: f64 = 0.14;

/// Less lean than this, with its clearance, is within the radius her walls hold a body off by.
pub(crate) const CROWN_LEAN: f64 = 0.2;

/// The level move that keeps a lunging or crawling head from poking through a wall.
pub fn crown_held(here: &Surfaces, pose: &ShipPose, feet: Vec3, crown: Vec3) -> Vec3 {
    let upright = Vec3::new(feet.x, crown.y, feet.z);
    if upright.distance_to(crown) < CROWN_LEAN {
        return Vec3::ZERO;
    }

    held_short(here, pose, feet, crown, CROWN_CLEARANCE) - crown
}

/// Metres round a body that her walls keep clear of.
const CLEAR_ROUND: f64 = 0.38;

/// The level move that keeps a joint of a body over `feet` this side of a wall, by `clearance`.
pub fn limb_held(here: &Surfaces, pose: &ShipPose, feet: Vec3, limb: Vec3, clearance: f64) -> Vec3 {
    let out = Vec3::new(feet.x, limb.y, feet.z).distance_to(limb);
    if out + clearance < CLEAR_ROUND {
        return Vec3::ZERO;
    }
    held_short(here, pose, feet, limb, clearance) - limb
}

fn held_short(here: &Surfaces, pose: &ShipPose, feet: Vec3, eye: Vec3, clearance: f64) -> Vec3 {
    let upright = Vec3::new(feet.x, eye.y, feet.z);
    let lean = upright.distance_to(eye);
    if lean < 1e-6 {
        return eye;
    }

    let way = (eye - upright) / lean;
    let mut blocked = lean + clearance;
    // Beside her, over no floor of hers, her side blocks it as well as her walls.
    let layout = here.layout();
    let beside =
        !HerSide::holds(layout, upright) && here.landing(upright, Surfaces::NONE) == Surfaces::NONE;
    let clear_to = |far: f64| {
        let to = upright + (way * far);
        here.line_of_sight(upright, to, pose) && !(beside && HerSide::holds(layout, to))
    };
    if clear_to(blocked) {
        return eye;
    }

    let mut clear = 0.0;
    for _ in 0..STEPS {
        let middle = (clear + blocked) * 0.5;
        if clear_to(middle) {
            clear = middle;
        } else {
            blocked = middle;
        }
    }

    let kept = clear - clearance;
    upright + (way * if kept > 0.0 { kept } else { 0.0 })
}
