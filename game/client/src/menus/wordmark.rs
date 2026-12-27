//! The game's name over its menus.

use super::parts::{plate, plate_size};
use crate::ui_look::{UiLook, BOOT, GOLD, PAPER, SAND};
use shell::Language;
use shoal_ui::{Color, Rect, TextStyle, Ui, Vec2};

/// Returns where it stands, shadows apart: the window's first picture is it alone (`splash.rs`).
pub(crate) fn wordmark(ui: &mut Ui, look: &UiLook, lang: &Language) -> Rect {
    wordmark_at(ui, look, lang, 1.0)
}

/// Under this share of its size the title is left out.
const SMALLEST_MARK: f32 = 0.5;

/// The title in the `room` above a plate (ADR 0193): smaller where it is short, none under half.
fn wordmark_in(ui: &mut Ui, look: &UiLook, lang: &Language, room: f32) -> Rect {
    let (title, tag) = mark_styles(look, 1.0);
    let words = ui.measure(shell::credits::NAME, &title, None).y
        + ui.measure(&lang.t("Sink or shove."), &tag, None).y;
    let whole = MARK_TOP + words + MARK_RULES + 10.0 + 4.0;
    let k = (room / whole).min(1.0);
    if k < SMALLEST_MARK {
        return Rect::new(64.0, 0.0, 0.0, 0.0);
    }
    wordmark_at(ui, look, lang, k)
}

/// Draws the title; the top of a plate `high` under it, clear of the tagline if there is room.
fn under_the_mark(ui: &mut Ui, look: &UiLook, lang: &Language, high: f32) -> f32 {
    let screen = ui.screen();
    let tagline = wordmark_in(ui, look, lang, screen.h - 20.0 - high - 16.0);
    (screen.h - 64.0 - high)
        .max(tagline.bottom() + 16.0)
        .min(screen.h - 20.0 - high)
}

/// A plate `inside` it that wide and high, on the left; the box inside its padding.
pub(super) fn plate_under_the_mark(
    ui: &mut Ui,
    look: &UiLook,
    lang: &Language,
    inside: Vec2,
) -> Rect {
    let size = plate_size(inside);
    let top = under_the_mark(ui, look, lang, size.y);
    plate(ui, look, Rect::new(64.0, top, size.x, size.y))
}

const MARK_TOP: f32 = 56.0;
/// Gold, boot red and gold under the title, with the red's margins.
const MARK_RULES: f32 = 18.0;

fn mark_styles(look: &UiLook, k: f32) -> (TextStyle, TextStyle) {
    let title = TextStyle::new(look.serif_bold, 84.0 * k, PAPER).shadow(
        2.0 * k,
        3.0 * k,
        6.0 * k,
        Color::rgba_f(10, 12, 16, 0.75),
    );
    let tag = TextStyle::new(look.serif_italic, 20.0 * k, SAND).shadow(
        1.0,
        2.0,
        4.0,
        Color::rgba_f(10, 12, 16, 0.85),
    );
    (title, tag)
}

fn wordmark_at(ui: &mut Ui, look: &UiLook, lang: &Language, k: f32) -> Rect {
    let (title, tag) = mark_styles(look, k);
    let at = Vec2::new(64.0, MARK_TOP * k);
    if let Some(art) = &look.art {
        // A cloud behind the words is near their own ivory.
        let size = ui.measure(shell::credits::NAME, &title, None);
        ui.nine_slice(
            Rect::new(at.x, at.y, size.x, size.y + 50.0 * k).inset_xy(-110.0 * k, -70.0 * k),
            art.smoke,
            [128, 128],
            [48.0; 4],
            2.6 * k,
            Color::rgba_f(10, 14, 22, 0.5),
        );
    }
    let t = ui.text(at, shell::credits::NAME, &title);
    let mut y = t.bottom();
    for (h, colour, margin) in [(2.0, GOLD, 0.0), (8.0, BOOT, 3.0), (2.0, GOLD, 0.0)] {
        y += margin * k;
        ui.rect(Rect::new(64.0, y, t.w, h * k), colour, 0.0);
        y += (h + margin) * k;
    }
    let words = lang.t("Sink or shove.");
    let size = ui.measure(&words, &tag, None);
    let band = Rect::new(54.0, y + 10.0 * k, size.x + 20.0, size.y + 4.0);
    match &look.art {
        Some(art) => ui.nine_slice(
            band.inset_xy(-18.0, -10.0),
            art.smoke,
            [128, 128],
            [48.0; 4],
            0.35,
            Color::rgba_f(10, 12, 16, 0.6),
        ),
        None => ui.rect(band, Color::rgba_f(10, 12, 16, 0.45), 3.0),
    }
    ui.text(Vec2::new(64.0, band.y + 2.0), &words, &tag);
    let right = t.right().max(band.right());
    Rect::new(band.x, t.y, right - band.x, band.bottom() - t.y)
}
