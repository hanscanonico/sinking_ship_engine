//! Godot's Quaternion (`Quat.cs`): read only to make a `Basis` of (SinkTimeline.Blend).

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Quat {
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub w: f64,
}

impl Quat {
    pub const fn new(x: f64, y: f64, z: f64, w: f64) -> Self {
        Quat { x, y, z, w }
    }
}
