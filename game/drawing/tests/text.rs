//! A sign's line lettered from its font. (What a room says while its players wait is the shell's
//! now: `shell/tests/online.rs`.)

use drawing::lettering;
use drawing::sign_font::{Rect, SignFont};
use glam::Vec3;

/// A line is centred on its point, its capitals' middle at its height, each glyph a quad whose
/// picture is read with v down, and a letter not baked a space.
#[test]
fn a_line_is_lettered_about_its_centre_with_its_picture_flipped() {
    let mut font = SignFont::default();
    font.fill(
        "AB",
        vec![Rect::new(0.0, 0.5, 0.5, 0.5), Rect::new(0.5, 0.5, 0.5, 0.5)],
        vec![Rect::new(0.0, 0.0, 0.5, 0.7), Rect::new(0.0, 0.0, 0.5, 0.7)],
        vec![0.5, 0.5],
        0.7,
    );
    assert_eq!(font.width("A B"), 1.25, "a space is a quarter em");
    let mut quads = Vec::new();
    lettering::line(
        &font,
        "A B",
        Vec3::new(0.0, 2.0, 0.0),
        Vec3::X,
        Vec3::NEG_Z,
        1.0,
        |quad| quads.push(quad),
    );
    assert_eq!(quads.len(), 2);
    let low = quads[0].corners[0];
    let high = quads[1].corners[2];
    assert!((low.x + high.x).abs() < 1e-6, "centred across");
    assert!(
        ((low.y + high.y) * 0.5 - 2.0).abs() < 1e-6,
        "its capitals' middle at its height"
    );
    // Its foot at the picture's v 0.5 up (Unity's) is 0.5 down (wgpu's); its head at the top.
    assert_eq!(quads[0].uvs[0].y, 0.5);
    assert_eq!(quads[0].uvs[2].y, 0.0);
}
