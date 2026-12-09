//! Where a seat's eye may stand (Unity's `EyeHold`, the Godot game's EyeHold, D14). It stands
//! over the feet along the world's up, so on a ship that lists it leans off the body's own
//! upright toward her high side — half a metre at 17°, more than the body's radius — and the eye
//! of a body against a wall there would stand in the wall or past it, seeing through it. The eye
//! is held short of whatever hides one eye from another (`Surfaces::line_of_sight`): a wall, a
//! shut door, the hull, a fallen funnel.

use sim::ship_pose::ShipPose;
use sim::surfaces::Surfaces;
use sim::vec3::Vec3;

/// How far short of what holds it the eye stands: the camera's near plane, out to its corners
/// at the widest field of view, with room to spare.
pub(crate) const CLEARANCE: f64 = 0.15;

/// The halvings that find how far the eye may lean: to under a centimetre of a 1 m lean.
pub(crate) const STEPS: i32 = 7;

/// Where the eye of the body with its feet at a point stands, wanting to stand at another —
/// both in the frame of the surfaces given, under a pose: where it wants while nothing stands
/// within CLEARANCE of it along its lean from the body's upright, else back along that lean,
/// CLEARANCE short of what does — on the upright itself at the nearest.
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
