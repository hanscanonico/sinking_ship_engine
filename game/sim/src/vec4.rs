//! Four numbers (Godot's Vector4), a value (`Vec4.cs`): a rectangle of the ship plane by
//! its corners, low x, low z, high x, high z (WaterFronts), or a colour.

/// Four numbers (C# `Vec4`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Vec4 {
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub w: f64,
}

impl Vec4 {
    pub const fn new(x: f64, y: f64, z: f64, w: f64) -> Self {
        Vec4 { x, y, z, w }
    }
}
