//! The credits and the logbook, one page that scrolls.

use super::parts::{plate, MAIN_H};
use crate::ui_look::{UiLook, FIELD, GOLD, PAPER, SAND};
use shell::credits::Kind;
use shell::Language;
use shoal_ui::{Rect, TextStyle, Ui, VAlign, Vec2};

/// `CreditsMenu.uxml`, under `title`; `scroll` in logical pixels, kept by the caller. True on Back.
pub fn draw_credits(
    ui: &mut Ui,
    look: &UiLook,
    lang: &Language,
    (title, lines): (&str, &[(Kind, String)]),
    scroll: &mut f32,
) -> bool {
    let screen = ui.screen();
    let size = Vec2::new(820.0, 560.0);
    let outer = Rect::new(64.0, screen.h - 48.0 - size.y, size.x, size.y);
    let inner = plate(ui, look, outer);
    let title_h = 30.0 * 1.4;
    ui.text(
        Vec2::new(inner.x, inner.y),
        &lang.t(title),
        &look.plate_title(),
    );
    let register = Rect::new(
        inner.x,
        inner.y + title_h + 12.0,
        inner.w,
        inner.h - title_h - 12.0 - 16.0 - MAIN_H,
    );

    let heading = TextStyle::new(look.serif_bold, 22.0, SAND);
    let paragraph = TextStyle::new(look.serif, 16.0, PAPER);
    let row = TextStyle::new(look.serif, 15.0, PAPER.fade(0.8));
    let text_w = register.w - 16.0;
    let mut laid = Vec::with_capacity(lines.len());
    let mut total = 0.0f32;
    for (kind, text) in lines {
        let (style, above, below, words) = match kind {
            Kind::Heading => (heading, 12.0, 6.0, text.clone()),
            Kind::Paragraph => (paragraph, 0.0, 6.0, text.clone()),
            Kind::Item => (paragraph, 0.0, 6.0, format!("•  {text}")),
            Kind::Row => (row, 0.0, 3.0, text.clone()),
        };
        let h = ui.measure(&words, &style, Some(text_w)).y;
        laid.push((style, above, h, words));
        total += above + h + below;
        let _ = below;
    }
    let nav = ui.input().nav;
    let max_scroll = (total - register.h).max(0.0);
    if nav.down {
        *scroll += 60.0;
    }
    if nav.up {
        *scroll -= 60.0;
    }
    *scroll = scroll.clamp(0.0, max_scroll);
    ui.clip(register, |ui| {
        let mut y = register.y - *scroll;
        for ((style, above, h, words), (kind, _)) in laid.iter().zip(lines) {
            y += above;
            if y + h >= register.y && y <= register.bottom() {
                ui.text_in(
                    Rect::new(register.x, y, text_w, *h),
                    words,
                    style,
                    VAlign::Top,
                );
            }
            y += h + if *kind == Kind::Row { 3.0 } else { 6.0 };
        }
    });
    if max_scroll > 0.0 {
        let track = Rect::new(register.right() - 4.0, register.y, 4.0, register.h);
        ui.rect(track, FIELD, 2.0);
        let share = register.h / total;
        let thumb_h = (track.h * share).max(24.0);
        let ty = track.y + (track.h - thumb_h) * (*scroll / max_scroll);
        ui.rect(Rect::new(track.x, ty, track.w, thumb_h), GOLD, 2.0);
    }
    let back = Rect::new(inner.x, inner.bottom() - MAIN_H, inner.w, MAIN_H);
    let pressed = ui
        .button("credits.back", back, &lang.t("Back"), &look.button_main())
        .clicked;
    pressed || nav.back
}
