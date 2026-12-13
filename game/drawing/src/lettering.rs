//! UVs are flipped for wgpu, whose v runs down (docs/client-plan.md, UVs).

use crate::sign_font::{self, SignFont};
use glam::{Vec2, Vec3};

/// Corners from its foot at the reader's left; UVs v down.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Quad {
    pub corners: [Vec3; 4],
    pub uvs: [Vec2; 4],
    pub normal: Vec3,
}

/// Unity baked the font v up; wgpu reads v down.
pub(crate) fn flipped(u: f32, v: f32) -> Vec2 {
    Vec2::new(u, 1.0 - v)
}

/// Centred on its capitals' middle; `across` is the reader's right; size in metres to an em.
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
