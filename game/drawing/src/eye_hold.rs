//! On a listing ship the eye leans past the body's radius: held short of what blocks sight.

use sim::her_side::HerSide;
use sim::ship_pose::ShipPose;
use sim::surfaces::Surfaces;
use sim::vec3::Vec3;

/// The camera's near plane out to its corners at the widest field of view, with room to spare.
pub(crate) const CLEARANCE: f64 = 0.15;

/// Halvings: to under a centimetre of a 1 m lean.
pub(crate) const STEPS: i32 = 7;

/// Back along its lean from the body's upright, CLEARANCE short of what blocks it.
pub fn held(here: &Surfaces, pose: &ShipPose, feet: Vec3, eye: Vec3) -> Vec3 {
    held_short(here, pose, feet, eye, CLEARANCE)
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
