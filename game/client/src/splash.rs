//! The window's first picture (ADR 0091): the menu's wordmark where the menu will draw it,
//! over a dark sea's colour, shown from the moment the GPU is opened while the renderer is
//! made. Drawn by the UI on the CPU (`shoal_ui::soft`): there is no renderer yet.

use crate::menus;
use crate::ui_look::{self, UiLook};
use shell::language::Language;
use shoal_render::{Splash, SplashPicture};
use shoal_ui::geom::srgb_to_linear;
use shoal_ui::{soft, Input};
use std::collections::HashMap;
use std::sync::Arc;

/// The window's colour under the wordmark: a night sea's.
pub const COLOUR: [u8; 3] = [9, 13, 19];

/// Logical pixels kept round the wordmark for its words' shadows.
const MARGIN: f32 = 16.0;

/// The game's splash in a language: the colour, and the wordmark for the window's size.
pub fn splash(lang: &Language) -> Splash {
    let lang = lang.clone();
    Splash {
        colour: COLOUR,
        picture: Some(Arc::new(move |width, height| {
            wordmark([width, height], &lang)
        })),
    }
}

/// The wordmark as the menu draws it in a window of `size`, over the splash's colour: the
/// window's top left corner, cut to the wordmark. None where the typefaces do not read.
pub fn wordmark(size: [u32; 2], lang: &Language) -> Option<SplashPicture> {
    let (mut ctx, look) = UiLook::context().ok()?;
    let scale = ui_look::ui_scale(size);
    // A first frame for where it stands, then one of that corner alone.
    let mut ui = ctx.begin(size, scale, Input::default());
    let bounds = menus::wordmark(&mut ui, &look, lang);
    ui.finish();
    let cut = |logical: f32, most: u32| (((logical + MARGIN) * scale).ceil() as u32).clamp(1, most);
    let cut = [
        cut(bounds.right(), size[0].max(1)),
        cut(bounds.bottom(), size[1].max(1)),
    ];
    let mut ui = ctx.begin(cut, scale, Input::default());
    menus::wordmark(&mut ui, &look, lang);
    let list = ui.finish();
    let [r, g, b] = COLOUR.map(srgb_to_linear);
    let mut target = vec![[r, g, b, 1.0]; (cut[0] * cut[1]) as usize];
    let atlas = ctx.atlas();
    soft::render(
        &list,
        (atlas.size(), atlas.pixels()),
        &HashMap::new(),
        &mut target,
    );
    Some(SplashPicture {
        width: cut[0],
        height: cut[1],
        rgba: soft::to_srgb8(&target),
        at: Some([0, 0]),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The wordmark is drawn (paper-white words on the splash's colour), stands in the
    /// window's top left corner, and its edges are the splash's colour: it joins the window.
    #[test]
    fn the_wordmark_is_drawn_in_the_windows_corner_over_the_splashs_colour() {
        for size in [[1600, 900], [1920, 1080], [2560, 1440], [1280, 720]] {
            let picture = wordmark(size, &Language::english()).expect("the typefaces");
            assert_eq!(picture.at, Some([0, 0]));
            assert!(picture.width < size[0] && picture.height < size[1] / 2);
            assert_eq!(
                picture.rgba.len(),
                (picture.width * picture.height * 4) as usize
            );
            let pixel = |x: u32, y: u32| {
                let at = ((y * picture.width + x) * 4) as usize;
                [picture.rgba[at], picture.rgba[at + 1], picture.rgba[at + 2]]
            };
            let (w, h) = (picture.width, picture.height);
            for (x, y) in [(0, 0), (w - 1, 0), (0, h - 1), (w - 1, h - 1)] {
                assert_eq!(pixel(x, y), COLOUR, "{size:?}: the corner ({x}, {y})");
            }
            for x in 0..w {
                assert_eq!(pixel(x, h - 1), COLOUR, "{size:?}: the bottom edge at {x}");
            }
            for y in 0..h {
                assert_eq!(pixel(w - 1, y), COLOUR, "{size:?}: the right edge at {y}");
            }
            let (pixels, _) = picture.rgba.as_chunks::<4>();
            let bright = pixels.iter().filter(|p| p[0] > 200 && p[1] > 200).count();
            assert!(bright > 500, "{size:?}: {bright} paper-white pixels");
        }
    }

    /// The same picture each time: a function of the size and the language.
    #[test]
    fn the_wordmark_is_the_same_each_time() {
        let a = wordmark([1600, 900], &Language::english());
        assert_eq!(a, wordmark([1600, 900], &Language::english()));
    }
}
