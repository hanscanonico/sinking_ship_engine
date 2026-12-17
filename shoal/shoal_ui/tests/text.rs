//! Text on the CPU with the repo's fonts: metrics, kerning, wrapping, alignment, rasterizing.

use shoal_ui::glyphs::{rasterize, Effect, GlyphKey};
use shoal_ui::*;

fn fonts() -> (Fonts, FontId, FontId, FontId) {
    let dir = fonts_dir();
    let mut f = Fonts::new();
    let inter = f.load(dir.join("inter.ttf"), Some(400.0)).expect("inter");
    let inter_bold = f
        .load(dir.join("inter.ttf"), Some(700.0))
        .expect("inter bold");
    let serif = f
        .load(dir.join("playfair_display.ttf"), Some(400.0))
        .expect("playfair");
    (f, inter, inter_bold, serif)
}

#[test]
fn fonts_load_with_names_and_sane_metrics() {
    let (f, inter, _, serif) = fonts();
    assert!(f.name(inter).contains("Inter"), "{}", f.name(inter));
    assert!(f.name(serif).contains("Playfair"), "{}", f.name(serif));
    let m = f.metrics(inter, 20.0);
    assert!(m.ascent > 15.0 && m.ascent < 22.0, "{m:?}");
    assert!(m.descent < -3.0 && m.descent > -8.0, "{m:?}");
    assert!((m.line_height() - 24.2).abs() < 1.5, "{m:?}");
}

#[test]
fn an_lfs_pointer_is_refused_with_a_hint() {
    let dir = std::env::temp_dir().join("shoal_ui_lfs_pointer.ttf");
    std::fs::write(
        &dir,
        b"version https://git-lfs.github.com/spec/v1\noid sha256:00\n",
    )
    .unwrap();
    let err = Fonts::new().load(&dir, None).unwrap_err().to_string();
    assert!(err.contains("git lfs pull"), "{err}");
}

#[test]
fn bold_is_wider_and_inkier_than_regular() {
    let (mut f, inter, bold, _) = fonts();
    let s = TextStyle::new(inter, 20.0, Color::WHITE);
    let a = layout_width(&mut f, "Seats left 7 / 8", &s);
    let b = layout_width(&mut f, "Seats left 7 / 8", &s.font(bold));
    assert!(b > a + 1.0, "regular {a}, bold {b}");
    let ink = |font| {
        let key = GlyphKey {
            font,
            glyph: f.glyph(font, 'l'),
            size: 40 * 16,
            subpixel: 0,
            effect: Effect::None,
        };
        rasterize(&f, &key).3.iter().map(|&c| c as u32).sum::<u32>()
    };
    let (ri, bi) = (ink(inter), ink(bold));
    assert!(bi as f32 > ri as f32 * 1.4, "ink regular {ri}, bold {bi}");
}

fn layout_width(f: &mut Fonts, t: &str, s: &TextStyle) -> f32 {
    shoal_ui::text::layout(f, t, s, None).width
}

#[test]
fn kerning_pulls_av_together() {
    let (mut f, inter, _, serif) = fonts();
    for font in [inter, serif] {
        let a = f.glyph(font, 'A');
        let v = f.glyph(font, 'V');
        let k = f.kern(font, a, v, 100.0);
        assert!(k < -1.0, "{}: AV kern {k}", f.name(font));
        // Laid out, AV is narrower than A and V apart.
        let s = TextStyle::new(font, 100.0, Color::WHITE);
        let av = layout_width(&mut f, "AV", &s);
        let apart = f.advance(font, a, 100.0) + f.advance(font, v, 100.0);
        assert!(av < apart - 1.0, "{av} vs {apart}");
    }
}

#[test]
fn wraps_at_spaces_and_measures_each_line() {
    let (mut f, inter, _, _) = fonts();
    let s = TextStyle::new(inter, 16.0, Color::WHITE);
    let text = "Be the last one dry. Shove rivals into the sea.";
    let full = shoal_ui::text::layout(&mut f, text, &s, None);
    assert_eq!(full.lines.len(), 1);
    let max = full.width * 0.55;
    let wrapped = shoal_ui::text::layout(&mut f, text, &s, Some(max));
    let lines = wrapped.line_strings();
    assert_eq!(
        lines,
        vec!["Be the last one dry. ", "Shove rivals into the ", "sea."]
    );
    for l in &wrapped.lines {
        assert!(l.width <= max + 0.01, "{} > {max}", l.width);
    }
    // Every word survives the wrap.
    let joined: String = lines.concat();
    assert_eq!(
        joined.split_whitespace().collect::<Vec<_>>(),
        text.split_whitespace().collect::<Vec<_>>()
    );
    assert!((wrapped.height - 3.0 * wrapped.line_height).abs() < 1e-3);
    assert_eq!(wrapped.box_width, max);
}

#[test]
fn a_word_longer_than_the_width_is_broken() {
    let (mut f, inter, _, _) = fonts();
    let s = TextStyle::new(inter, 16.0, Color::WHITE);
    let lay = shoal_ui::text::layout(&mut f, "Unsinkable", &s, Some(30.0));
    assert!(lay.lines.len() >= 3, "{:?}", lay.line_strings());
    assert_eq!(lay.line_strings().concat(), "Unsinkable");
    // A single glyph wider than the width still gets a line of its own.
    let lay = shoal_ui::text::layout(&mut f, "WW", &s, Some(1.0));
    assert_eq!(lay.line_strings(), vec!["W", "W"]);
}

#[test]
fn newlines_and_hyphens_break() {
    let (mut f, inter, _, _) = fonts();
    let s = TextStyle::new(inter, 15.0, Color::WHITE);
    let lay = shoal_ui::text::layout(&mut f, "Heel +3.1°\nstarboard low", &s, None);
    assert_eq!(lay.line_strings(), vec!["Heel +3.1°", "starboard low"]);
    let w = shoal_ui::text::layout(&mut f, "first-class", &s, None).width;
    let lay = shoal_ui::text::layout(&mut f, "first-class", &s, Some(w * 0.7));
    assert_eq!(lay.line_strings(), vec!["first-", "class"]);
}

#[test]
fn alignment_places_lines_in_the_box() {
    let (mut f, inter, _, _) = fonts();
    let s = TextStyle::new(inter, 20.0, Color::WHITE);
    let w = 300.0;
    let left = shoal_ui::text::layout(&mut f, "Go!", &s, Some(w));
    let centre = shoal_ui::text::layout(&mut f, "Go!", &s.align(Align::Center), Some(w));
    let right = shoal_ui::text::layout(&mut f, "Go!", &s.align(Align::Right), Some(w));
    let lw = left.lines[0].width;
    assert_eq!(left.lines[0].x, 0.0);
    assert!((centre.lines[0].x - (w - lw) / 2.0).abs() < 1e-3);
    assert!((right.lines[0].x + lw - w).abs() < 1e-3);
    assert!((right.glyphs[0].x - left.glyphs[0].x - (w - lw)).abs() < 1e-3);
}

#[test]
fn tabular_digits_keep_numbers_the_same_width() {
    let (mut f, inter, _, _) = fonts();
    let s = TextStyle::new(inter, 24.0, Color::WHITE).tabular();
    let a = layout_width(&mut f, "11:11", &s);
    let b = layout_width(&mut f, "08:48", &s);
    assert!((a - b).abs() < 1e-3, "{a} vs {b}");
    let p = TextStyle::new(inter, 24.0, Color::WHITE);
    assert!(layout_width(&mut f, "11:11", &p) < layout_width(&mut f, "08:48", &p));
}

#[test]
fn letter_spacing_widens_and_trailing_spaces_do_not_count() {
    let (mut f, inter, _, _) = fonts();
    let s = TextStyle::new(inter, 44.0, Color::WHITE);
    let a = layout_width(&mut f, "KQX", &s);
    let b = layout_width(&mut f, "KQX", &s.letter_spacing(12.0));
    assert!((b - a - 24.0).abs() < 1e-3, "{a} {b}");
    assert_eq!(layout_width(&mut f, "KQX   ", &s), a);
}

#[test]
fn rasterized_glyphs_have_ink_and_effects_grow_them() {
    let (f, inter, _, serif) = fonts();
    let key = |font, c, effect| GlyphKey {
        font,
        glyph: f.glyph(font, c),
        size: 84 * 16,
        subpixel: 0,
        effect,
    };
    let (w, h, off, data) = rasterize(&f, &key(serif, 'L', Effect::None));
    assert!(w > 20 && h > 40, "{w}x{h}");
    // Above the baseline: the top-left offset is negative y.
    assert!(off.1 < -40);
    let full = data.iter().filter(|&&c| c == 255).count();
    assert!(full > 100, "solid pixels: {full}");
    let (wb, hb, offb, _) = rasterize(&f, &key(serif, 'L', Effect::blur(3.0)));
    assert!(wb > w && hb > h && offb.0 < off.0);
    let (wd, hd, _, dd) = rasterize(&f, &key(serif, 'L', Effect::dilate(2.0)));
    assert_eq!((wd, hd), (w + 6, h + 6));
    assert!(dd.iter().filter(|&&c| c == 255).count() > full);
    // A space has no outline.
    let (ws, hs, _, _) = rasterize(&f, &key(inter, ' ', Effect::None));
    assert_eq!((ws, hs), (0, 0));
}

#[test]
fn no_letter_comes_out_inked_in_its_gaps_at_any_size() {
    let (mut f, inter, bold, serif) = fonts();
    let serif_bold = f
        .load(fonts_dir().join("playfair_display.ttf"), Some(700.0))
        .expect("playfair bold");
    let mut wrong = Vec::new();
    for font in [inter, bold, serif, serif_bold] {
        for letter in ('a'..='z').chain('A'..='Z') {
            let ink = |size: u32, subpixel| {
                let key = GlyphKey {
                    font,
                    glyph: f.glyph(font, letter),
                    size,
                    subpixel,
                    effect: Effect::None,
                };
                let sum: f32 = rasterize(&f, &key).3.iter().map(|&c| c as f32).sum();
                sum / 255.0 / (size as f32 / 16.0).powi(2)
            };
            let large = ink(200 * 16, 0);
            for size in 12 * 16..40 * 16 {
                for subpixel in 0..4 {
                    let small = ink(size, subpixel);
                    if (small / large - 1.0).abs() > 0.15 {
                        wrong.push((font, letter, size as f32 / 16.0, subpixel, small / large));
                    }
                }
            }
        }
    }
    assert!(
        wrong.is_empty(),
        "{} wrong: {:?}",
        wrong.len(),
        &wrong[..wrong.len().min(8)]
    );
}
