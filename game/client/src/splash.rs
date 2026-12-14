//! The first picture (ADR 0091), drawn on the CPU (`shoal_ui::soft`): no renderer exists yet.

use crate::menus;
use crate::ui_look::{self, UiLook, GOLD, PAPER};
use shell::language::Language;
use shoal_render::{Splash, SplashBar, SplashPicture};
use shoal_ui::geom::srgb_to_linear;
use shoal_ui::{soft, Input, Rect, Ui, Vec2};
use std::collections::HashMap;
use std::sync::Arc;

pub const COLOUR: [u8; 3] = [9, 13, 19];

/// Logical pixels round the wordmark, for its words' shadows.
const MARGIN: f32 = 16.0;

/// Logical pixels: from the tagline to the loader's word, from that to its bar, the bar's height.
const LOADER_GAP: f32 = 40.0;
const BAR_GAP: f32 = 10.0;
const BAR_H: f32 = 3.0;

/// The gold's share in the bar's unlit track, the rest the splash's colour.
const TRACK: f32 = 0.22;

pub fn splash(lang: &Language) -> Splash {
    let lang = lang.clone();
    Splash {
        colour: COLOUR,
        picture: Some(Arc::new(move |width, height| {
            wordmark([width, height], &lang)
        })),
    }
}

/// The wordmark and the loader's word under it; the box its bar sweeps, in logical pixels.
fn drawn(ui: &mut Ui, look: &UiLook, lang: &Language) -> (Rect, Rect) {
    let mark = menus::wordmark(ui, look, lang);
    let style = look.menu(18.0).color(PAPER.fade(0.7));
    let words = ui.text(
        Vec2::new(64.0, mark.bottom() + LOADER_GAP),
        &lang.t("Loading"),
        &style,
    );
    let bar = Rect::new(64.0, words.bottom() + BAR_GAP, mark.right() - 64.0, BAR_H);
    let right = mark.right().max(words.right());
    (
        Rect::new(mark.x, mark.y, right - mark.x, words.bottom() - mark.y),
        bar,
    )
}

/// The window's top left corner as the menu draws it, cut to the wordmark, a loader under it.
pub fn wordmark(size: [u32; 2], lang: &Language) -> Option<SplashPicture> {
    let (mut ctx, look) = UiLook::context().ok()?;
    let scale = ui_look::ui_scale(size);
    // A first frame for where it stands, then one of that corner alone.
    let mut ui = ctx.begin(size, scale, Input::default());
    let (bounds, bar) = drawn(&mut ui, &look, lang);
    ui.finish();
    let cut = |logical: f32, most: u32| (((logical + MARGIN) * scale).ceil() as u32).clamp(1, most);
    let cut = [
        cut(bounds.right(), size[0].max(1)),
        cut(bounds.bottom(), size[1].max(1)),
    ];
    let mut ui = ctx.begin(cut, scale, Input::default());
    drawn(&mut ui, &look, lang);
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
    let px = |logical: f32| (logical * scale).round().max(0.0) as u32;
    let gold = [GOLD.r, GOLD.g, GOLD.b];
    let track = std::array::from_fn(|i| {
        let (from, to) = (f32::from(COLOUR[i]), f32::from(gold[i]));
        (from + (to - from) * TRACK).round() as u8
    });
    Some(SplashPicture {
        width: cut[0],
        height: cut[1],
        rgba: soft::to_srgb8(&target),
        at: Some([0, 0]),
        bar: Some(SplashBar {
            at: [px(bar.x), px(bar.y), px(bar.w), px(bar.h).max(2)],
            track,
            sweep: gold,
        }),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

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

    #[test]
    fn the_loader_sweeps_under_the_wordmark_as_wide_as_its_rules() {
        for size in [[1600, 900], [1920, 1080], [2560, 1440], [1280, 720]] {
            let picture = wordmark(size, &Language::english()).expect("the typefaces");
            let bar = picture.bar.expect("a loader");
            let [x, y, w, h] = bar.at;
            let scale = ui_look::ui_scale(size);
            assert_eq!(x, (64.0 * scale).round() as u32, "{size:?}");
            assert!(
                y > picture.height / 2 && y < size[1] / 2,
                "{size:?}: at {y}"
            );
            assert!(
                w > picture.width / 2 && x + w < picture.width,
                "{size:?}: {w} wide"
            );
            assert!((2..=8).contains(&h), "{size:?}: {h} high");
            let sum = |c: [u8; 3]| c.iter().map(|&v| u32::from(v)).sum::<u32>();
            assert!(sum(COLOUR) < sum(bar.track) && sum(bar.track) < sum(bar.sweep));
        }
    }

    #[test]
    fn the_wordmark_is_the_same_each_time() {
        let a = wordmark([1600, 900], &Language::english());
        assert_eq!(a, wordmark([1600, 900], &Language::english()));
    }
}
