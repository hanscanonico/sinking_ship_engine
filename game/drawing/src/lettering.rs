//! A line of words lettered on a plate from the SignFont (Unity's `Lettering`): a quad to each
//! glyph, gathered with her fittings in an ink's finish, the line centred on a point, its
//! capitals' middle at the point's height, read left to right by an eye the plate faces
//! (CorridorFittings' door signs, VehicleFittings' notices).
//!
//! Unity added each quad to its `Fittings` (package C2's); here each is handed to a callback,
//! its corners and their UVs, which C2's fittings gather. The UVs are flipped for wgpu, whose v
//! runs down the picture where Unity's ran up it (docs/client-plan.md, UVs).

use crate::sign_font::{self, SignFont};
use glam::{Vec2, Vec3};

/// One glyph's quad: its corners round it from its foot at the reader's left, and the place of
/// each on the font's picture, v down.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Quad {
    pub corners: [Vec3; 4],
    pub uvs: [Vec2; 4],
    /// The way the plate faces.
    pub normal: Vec3,
}

/// A place on the font's picture as Unity baked it (v up) as wgpu reads it (v down).
pub(crate) fn flipped(u: f32, v: f32) -> Vec2 {
    Vec2::new(u, 1.0 - v)
}

/// Letters a line at a centre (ship space), along a way across the plate — the reader's right —
/// on a plate facing a way, its letters so many metres to an em: each glyph's quad handed to
/// add.
pub fn line(
    font: &SignFont,
    words: &str,
    centre: Vec3,
    across: Vec3,
    normal: Vec3,
    em: f32,
    mut add: impl FnMut(Quad),
) {
    let mut pen = -font.width(words) * em * 0.5;
    let baseline = -font.capital() * em * 0.5;
    for letter in words.chars() {
        let Some(glyph) = font.glyph(letter) else {
            pen += sign_font::SPACE * em;
            continue;
        };

        let (uv, boxed) = (glyph.uv, glyph.boxed);
        if boxed.width > 0.0 && boxed.height > 0.0 {
            let low = centre
                + (across * (pen + (boxed.x * em)))
                + (Vec3::Y * (baseline + (boxed.y * em)));
            let wide = across * (boxed.width * em);
            let high = Vec3::Y * (boxed.height * em);
            add(Quad {
                corners: [low, low + wide, low + wide + high, low + high],
                uvs: [
                    flipped(uv.x, uv.y),
                    flipped(uv.x_max(), uv.y),
                    flipped(uv.x_max(), uv.y_max()),
                    flipped(uv.x, uv.y_max()),
                ],
                normal,
            });
        }

        pen += glyph.advance * em;
    }
}
