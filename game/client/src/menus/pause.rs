//! The pause, and its question before a match is left.

use super::parts::{one_line, plate, plate_size, BORDER, MAIN_H, PAD_X, SCRIM};
use crate::ui_look::{pack, UiLook, PAPER};
use shell::pause_menu::{PauseChoice, PauseModel};
use shell::Language;
use shoal_ui::{Align, Id, Rect, TextStyle, Ui, VAlign, Vec2};

/// `PauseMenu.uxml`; Back (Escape, a pad's B) is Resume.
pub fn draw_pause(
    ui: &mut Ui,
    look: &UiLook,
    lang: &Language,
    model: &PauseModel,
) -> Option<PauseChoice> {
    let screen = ui.screen();
    ui.rect(screen, SCRIM, 0.0);
    let width = 380.0;
    let inner_w = width - 2.0 * (PAD_X + BORDER);
    let controls = TextStyle::new(look.serif, 15.0, PAPER.fade(0.65)).align(Align::Center);
    let keys = pack(ui, &model.controls, &controls, inner_w);
    let controls_h = ui.measure(&keys, &controls, Some(inner_w)).y;
    let title_h = 30.0 * 1.4;
    let rows = 4 + usize::from(model.photo) + usize::from(model.skip);
    let inner_h = title_h + 12.0 + rows as f32 * (MAIN_H + 12.0) + 12.0 + controls_h;
    let outer = Rect::centered(screen.center(), plate_size(Vec2::new(inner_w, inner_h)));
    let inner = plate(ui, look, outer);
    let mut y = inner.y;
    let title = one_line(
        ui,
        look.plate_title().align(Align::Center),
        &model.title,
        inner.w,
    );
    ui.text_in(
        Rect::new(inner.x, y, inner.w, title_h),
        &model.title,
        &title,
        VAlign::Top,
    );
    y += title_h + 12.0;
    let mut chosen = None;
    // The leave's words are the model's: Menu, or online Leave match.
    let buttons = [
        (
            "pause.resume",
            lang.t("Resume"),
            PauseChoice::Resume,
            look.button_main(),
        ),
        (
            "pause.skip",
            lang.t("Skip to result"),
            PauseChoice::Skip,
            look.button(21.0),
        ),
        (
            "pause.settings",
            lang.t("Settings"),
            PauseChoice::Settings,
            look.button(21.0),
        ),
        (
            "pause.photo",
            lang.t("Photo mode"),
            PauseChoice::Photo,
            look.button(21.0),
        ),
        (
            "pause.menu",
            model.leave.clone(),
            PauseChoice::Menu,
            look.button(21.0),
        ),
        (
            "pause.quit",
            lang.t("Quit"),
            PauseChoice::Quit,
            look.button(21.0),
        ),
    ];
    let offered = buttons.into_iter().filter(|button| match button.2 {
        PauseChoice::Photo => model.photo,
        PauseChoice::Skip => model.skip,
        _ => true,
    });
    for (id, words, choice, style) in offered {
        y += 6.0;
        let r = Rect::new(inner.x, y, inner.w, MAIN_H);
        if ui.button(id, r, &words, &style).clicked {
            chosen = Some(choice);
        }
        y += MAIN_H + 6.0;
    }
    y += 12.0;
    ui.text_in(
        Rect::new(inner.x, y, inner.w, controls_h),
        &keys,
        &controls,
        VAlign::Top,
    );
    if ui.input().nav.back {
        chosen = Some(PauseChoice::Resume);
    }
    chosen
}

/// The safe answer has the focus first.
pub fn leave_focus() -> Id {
    Id::new("leave.stay")
}

/// The pause's Menu or Quit asked again (ADR 0214): true to go, false to stay.
pub fn draw_leave(
    ui: &mut Ui,
    look: &UiLook,
    lang: &Language,
    choice: PauseChoice,
) -> Option<bool> {
    let screen = ui.screen();
    ui.rect(screen, SCRIM, 0.0);
    let (question, yes) = match choice {
        PauseChoice::Quit => (lang.t("Quit the game?"), lang.t("Quit")),
        _ => (lang.t("Leave the match?"), lang.t("Leave match")),
    };
    let width = 380.0;
    let inner_w = width - 2.0 * (PAD_X + BORDER);
    let title_h = 30.0 * 1.4;
    let inner_h = title_h + 12.0 + 2.0 * (MAIN_H + 12.0);
    let outer = Rect::centered(screen.center(), plate_size(Vec2::new(inner_w, inner_h)));
    let inner = plate(ui, look, outer);
    let title = one_line(
        ui,
        look.plate_title().align(Align::Center),
        &question,
        inner.w,
    );
    ui.text_in(
        Rect::new(inner.x, inner.y, inner.w, title_h),
        &question,
        &title,
        VAlign::Top,
    );
    let mut y = inner.y + title_h + 12.0;
    let mut answer = None;
    let buttons = [
        ("leave.stay", lang.t("Stay"), false, look.button_main()),
        ("leave.yes", yes, true, look.button(21.0)),
    ];
    for (id, words, goes, style) in buttons {
        y += 6.0;
        let r = Rect::new(inner.x, y, inner.w, MAIN_H);
        if ui.button(id, r, &words, &style).clicked {
            answer = Some(goes);
        }
        y += MAIN_H + 6.0;
    }
    if ui.input().nav.back {
        answer = Some(false);
    }
    answer
}
