//! C#'s `TestData.Text` and `TestData.Hundredths`: numbers as GDScript's `%s` and `%.2f` write
//! them, for the messages the lints compare whole.

use sim::rect2::Rect2;
use sim::surfaces::Contact;
use sim::{Vec2, Vec3};

/// A number a Godot vector holds, as GDScript's %s writes it: the 32-bit float's own text.
pub fn text(held: f64) -> String {
    let single = held as f32;
    if single.is_nan() {
        return "nan".into();
    }

    if single.is_infinite() {
        return if single > 0.0 { "inf" } else { "-inf" }.into();
    }

    let text = format!("{single}");
    if text.contains('.') {
        text
    } else {
        format!("{text}.0")
    }
}

/// A vector as GDScript's %s writes a Vector2.
pub fn text2(value: Vec2) -> String {
    format!("({}, {})", text(value.x), text(value.y))
}

/// A vector as GDScript's %s writes a Vector3.
pub fn text3(value: Vec3) -> String {
    format!("({}, {}, {})", text(value.x), text(value.y), text(value.z))
}

/// A rectangle as GDScript's %s writes a Rect2.
pub fn text_rect(value: Rect2) -> String {
    format!("[P: {}, S: {}]", text2(value.position), text2(value.size))
}

/// A number to two decimals: GDScript's %.2f.
pub fn hundredths(value: f64) -> String {
    format!("{value:.2}")
}

/// Contacts as the deck tests' messages tell them.
pub fn contacts(held: &[Contact]) -> String {
    let told: Vec<String> = held
        .iter()
        .map(|contact| format!("\"n{} d{:.4}\"", text2(contact.normal), contact.depth))
        .collect();
    format!("[{}]", told.join(", "))
}
