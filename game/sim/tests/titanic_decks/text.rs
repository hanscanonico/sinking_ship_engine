//! TestData.Text and TestData.Hundredths: numbers and vectors as the C# tests' messages write
//! them (a Godot vector's 32-bit floats, and GDScript's %.2f).

use sim::{Rect2, Vec2, Vec3};

/// A number a Godot vector holds: the 32-bit float's own text.
pub fn number(held: f64) -> String {
    let single = held as f32;
    let text = format!("{single}");
    if text.contains('.') || text.contains("inf") || text.contains("NaN") {
        text
    } else {
        format!("{text}.0")
    }
}

pub fn vec2(value: Vec2) -> String {
    format!("({}, {})", number(value.x), number(value.y))
}

pub fn vec3(value: Vec3) -> String {
    format!(
        "({}, {}, {})",
        number(value.x),
        number(value.y),
        number(value.z)
    )
}

pub fn rect(value: Rect2) -> String {
    format!("[P: {}, S: {}]", vec2(value.position), vec2(value.size))
}

pub fn hundredths(value: f64) -> String {
    format!("{value:.2}")
}
