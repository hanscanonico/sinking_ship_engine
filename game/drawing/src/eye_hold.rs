//! Where a seat's eye may stand. It stands over the feet along the world's up, so on a listing
//! ship it leans past the body's radius and would see through a wall it stands against; it is
//! held short of whatever blocks sight (`Surfaces::line_of_sight`).

use sim::ship_pose::ShipPose;
use sim::surfaces::Surfaces;
use sim::vec3::Vec3;

/// How far short of what holds it the eye stands: the camera's near plane, out to its corners
/// at the widest field of view, with room to spare.
pub(crate) const CLEARANCE: f64 = 0.15;

/// The halvings that find how far the eye may lean: to under a centimetre of a 1 m lean.
pub(crate) const STEPS: i32 = 7;

/// Where the eye of the body with its feet at a point stands, wanting to stand at `eye` (both
/// in the surfaces' frame): there while nothing lies within CLEARANCE along its lean from the
/// body's upright, else back along the lean CLEARANCE short of it, at most to the upright.
pub fn held(here: &Surfaces, pose: &ShipPose, feet: Vec3, eye: Vec3) -> Vec3 {
    let upright = Vec3::new(feet.x, eye.y, feet.z);
    let lean = upright.distance_to(eye);
    if lean < 1e-6 {
        return eye;
    }

    let way = (eye - upright) / lean;
    let mut blocked = lean + CLEARANCE;
    if here.line_of_sight(upright, upright + (way * blocked), pose) {
        return eye;
    }

    let mut clear = 0.0;
    for _ in 0..STEPS {
        let middle = (clear + blocked) * 0.5;
        if here.line_of_sight(upright, upright + (way * middle), pose) {
            clear = middle;
        } else {
            blocked = middle;
        }
    }

    let kept = clear - CLEARANCE;
    upright + (way * if kept > 0.0 { kept } else { 0.0 })
}
