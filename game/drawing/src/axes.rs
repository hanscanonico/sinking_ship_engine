//! The sim's axes are the drawing's (x bow, y up, z starboard); Unity's `Axes` mirrored x and z.

use glam::{Quat, Vec3};
use sim::{Basis, Vec3 as SimVec3};

pub(crate) const BOW: Vec3 = Vec3::X;
pub const STARBOARD: Vec3 = Vec3::Z;

pub fn point(sim: SimVec3) -> Vec3 {
    Vec3::new(sim.x as f32, sim.y as f32, sim.z as f32)
}

pub fn point_of(bow: f64, up: f64, starboard: f64) -> Vec3 {
    Vec3::new(bow as f32, up as f32, starboard as f32)
}

pub fn to_sim(v: Vec3) -> SimVec3 {
    SimVec3::new(v.x as f64, v.y as f64, v.z as f64)
}

pub fn rotation(sim: &Basis) -> Quat {
    Quat::from_mat3(&glam::Mat3::from_cols(
        point(sim.x()),
        point(sim.y()),
        point(sim.z()),
    ))
    .normalize()
}

/// `yaw` in radians from her bow toward starboard.
pub fn ahead(yaw: f64) -> SimVec3 {
    SimVec3::new(yaw.cos(), 0.0, yaw.sin())
}
