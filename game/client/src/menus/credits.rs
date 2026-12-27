//! The credits and the logbook, one page that scrolls.

use super::parts::{listing, scroll_bar, MAIN_H};
use crate::ui_look::{UiLook, PAPER, SAND};
use shell::credits::Kind;
use shell::Language;
use shoal_ui::{Rect, TextStyle, Ui, VAlign};

/// `CreditsMenu.uxml`, under `title`; `scroll` in logical pixels, kept by the caller. True on Back.
pub fn draw_credits(
    ui: &mut Ui,
    look: &UiLook,
    lang: &Language,
    (title, lines): (&str, &[(Kind, String)]),
    scroll: &mut f32,
) -> bool {
    let (inner, register) = listing(ui, look, &lang.t(title));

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
        laid.push((style, above, h, below, words));
        total += above + h + below;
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
        for (style, above, h, below, words) in &laid {
            y += above;
            if y + h >= register.y && y <= register.bottom() {
                ui.text_in(
                    Rect::new(register.x, y, text_w, *h),
                    words,
                    style,
                    VAlign::Top,
                );
            }
            y += h + below;
        }
    });
    scroll_bar(ui, register, total, *scroll);
    let back = Rect::new(inner.x, inner.bottom() - MAIN_H, inner.w, MAIN_H);
    let pressed = ui
        .button("credits.back", back, &lang.t("Back"), &look.button_main())
        .clicked;
    pressed || nav.back
}
