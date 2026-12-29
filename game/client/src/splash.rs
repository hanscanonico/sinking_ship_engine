//! The first picture (ADR 0091, 0282), drawn on the CPU (`shoal_ui::soft`): no renderer exists yet.

use crate::menus;
use crate::ui_look::{UiLook, GOLD, PAPER};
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

/// The most of the window's width and height the wordmark and its loader take.
const WIDTH: f32 = 0.5;
const HEIGHT: f32 = 0.5;

/// The share of the room left over that stands above them: a little over the middle.
const RISE: f32 = 0.42;

/// The gold's share in the bar's unlit track, the rest the splash's colour.
pub const TRACK: f32 = 0.22;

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

/// The wordmark and its loader, fit to the window and stood in its middle (ADR 0282).
pub fn wordmark(size: [u32; 2], lang: &Language) -> Option<SplashPicture> {
    let (mut ctx, look) = UiLook::context().ok()?;
    let size = [size[0].max(1), size[1].max(1)];
    // A first frame for its size in logical pixels, then one at the scale that fits it.
    let mut ui = ctx.begin(size, 1.0, Input::default());
    let (bounds, _) = drawn(&mut ui, &look, lang);
    ui.finish();
    let lockup = bounds.inset_xy(-MARGIN, -MARGIN);
    let scale = (WIDTH * size[0] as f32 / lockup.w).min(HEIGHT * size[1] as f32 / lockup.h);
    let px = |logical: f32| (logical * scale).round().max(0.0) as u32;
    let (left, top) = (px(lockup.x), px(lockup.y));
    let full = [
        (px(lockup.right()) + 1).min(size[0] + left),
        (px(lockup.bottom()) + 1).min(size[1] + top),
    ];
    let mut ui = ctx.begin(full, scale, Input::default());
    let (_, bar) = drawn(&mut ui, &look, lang);
    let list = ui.finish();
    let [r, g, b] = COLOUR.map(srgb_to_linear);
    let mut target = vec![[r, g, b, 1.0]; (full[0] * full[1]) as usize];
    let atlas = ctx.atlas();
    soft::render(
        &list,
        (atlas.size(), atlas.pixels()),
        &HashMap::new(),
        &mut target,
    );
    let cut = [full[0] - left, full[1] - top];
    let target: Vec<[f32; 4]> = (top..full[1])
        .flat_map(|y| {
            let row = (y * full[0]) as usize;
            target[row + left as usize..row + full[0] as usize].to_vec()
        })
        .collect();
    let at = [
        size[0].saturating_sub(cut[0]) / 2,
        (size[1].saturating_sub(cut[1]) as f32 * RISE) as u32,
    ];
    let gold = [GOLD.r, GOLD.g, GOLD.b];
    let track = std::array::from_fn(|i| {
        let (from, to) = (f32::from(COLOUR[i]), f32::from(gold[i]));
        (from + (to - from) * TRACK).round() as u8
    });
    Some(SplashPicture {
        width: cut[0],
        height: cut[1],
        rgba: soft::to_srgb8(&target),
        at: Some(at),
        bar: Some(SplashBar {
            at: [
                at[0] + px(bar.x) - left,
                at[1] + px(bar.y) - top,
                px(bar.w),
                px(bar.h).max(2),
            ],
            track,
            sweep: gold,
        }),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_wordmark_stands_in_the_middle_of_the_window_over_the_splashs_colour() {
        for size in [
            [1600, 900],
            [1920, 1080],
            [2560, 1440],
            [1280, 720],
            [1912, 1022],
            [1080, 1920],
        ] {
            let picture = wordmark(size, &Language::english()).expect("the typefaces");
            let [x, y] = picture.at.expect("placed");
            let (w, h) = (picture.width, picture.height);
            assert!(
                w <= size[0] / 2 + 1 && h <= size[1] / 2 + 1,
                "{size:?}: {w}x{h}"
            );
            assert!(
                w >= size[0] * 2 / 5 || h >= size[1] * 2 / 5,
                "{size:?}: {w}x{h}, too small"
            );
            assert!(
                x.abs_diff(size[0] - x - w) <= 1,
                "{size:?}: {x} from the left"
            );
            assert!(y > 0 && y < size[1] - y - h, "{size:?}: {y} from the top");
            assert_eq!(
                picture.rgba.len(),
                (picture.width * picture.height * 4) as usize
            );
            let pixel = |x: u32, y: u32| {
                let at = ((y * picture.width + x) * 4) as usize;
                [picture.rgba[at], picture.rgba[at + 1], picture.rgba[at + 2]]
            };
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
            let [left, top] = picture.at.expect("placed");
            assert!(
                x > left && x + w < left + picture.width,
                "{size:?}: {x}, {w} wide"
            );
            assert!(w > picture.width / 2, "{size:?}: {w} wide");
            assert!(
                y > top + picture.height / 2 && y + h < top + picture.height,
                "{size:?}: at {y}"
            );
            assert!((2..=12).contains(&h), "{size:?}: {h} high");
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
