//! A part's place, by the axes it is modelled on.

use glam::{Mat4, Vec3, Vec4};

/// A place by the part's modelled axes (tools/models/kit.py); a mirrored set is drawn mirrored.
pub fn stand_scaled(at: Vec3, across: Vec3, outward: Vec3, up: Vec3, scale: Vec3) -> Mat4 {
    // glTF's axes are Blender's (x, z, -y): across, up, outward.
    Mat4::from_cols(
        (across * scale.x).extend(0.0),
        (up * scale.z).extend(0.0),
        (outward * scale.y).extend(0.0),
        Vec4::new(at.x, at.y, at.z, 1.0),
    )
}

pub fn stand(at: Vec3, across: Vec3, outward: Vec3, up: Vec3) -> Mat4 {
    stand_scaled(at, across, outward, up, Vec3::ONE)
}

/// Unity's `Vector3.Cross`: its axes are the sim's mirrored, so its cross is the negative.
pub fn cross(a: Vec3, b: Vec3) -> Vec3 {
    b.cross(a)
}

/// A plan way (x along her, y to starboard) as a level way of her ship space.
pub fn way(plan: sim::vec2::Vec2) -> Vec3 {
    Vec3::new(plan.x as f32, 0.0, plan.y as f32)
}

/// Unity's `Quaternion.LookRotation(-outward, up)` as a part's turn, unscaled.
pub fn facing(at: Vec3, outward: Vec3, up: Vec3) -> Mat4 {
    let outward = outward.normalize();
    let across = up.cross(outward).normalize();
    let up = outward.cross(across);
    stand(at, across, outward, up)
}
