//! The sim's axes as the drawing's: the same. The sim is right-handed, x toward her bow,
//! y up, z to starboard, and so is Shoal; Unity's `Axes` mirrored x and z for a left-handed
//! engine, so here its functions are identities kept under the same names, the sim's
//! doubles brought to the drawing's floats.

use glam::{Quat, Vec3};
use sim::{Basis, Vec3 as SimVec3};

/// Her bow, in the drawing's axes (Unity's `Vector3.forward`).
pub(crate) const BOW: Vec3 = Vec3::X;
/// Her starboard side (Unity's `Vector3.right`).
pub const STARBOARD: Vec3 = Vec3::Z;

/// A sim point as the drawing's.
pub fn point(sim: SimVec3) -> Vec3 {
    Vec3::new(sim.x as f32, sim.y as f32, sim.z as f32)
}

/// A point given as the sim names its axes: toward the bow, up, to starboard.
pub fn point_of(bow: f64, up: f64, starboard: f64) -> Vec3 {
    Vec3::new(bow as f32, up as f32, starboard as f32)
}

pub fn to_sim(v: Vec3) -> SimVec3 {
    SimVec3::new(v.x as f64, v.y as f64, v.z as f64)
}

/// A sim turn as the drawing's: the basis's columns are its axes.
pub fn rotation(sim: &Basis) -> Quat {
    Quat::from_mat3(&glam::Mat3::from_cols(
        point(sim.x()),
        point(sim.y()),
        point(sim.z()),
    ))
    .normalize()
}

/// The unit vector along a look yaw (radians from her bow toward starboard) in a sim plane.
pub fn ahead(yaw: f64) -> SimVec3 {
    SimVec3::new(yaw.cos(), 0.0, yaw.sin())
}
