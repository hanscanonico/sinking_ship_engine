//! The settings: a page's rows, each control and the keys.

use super::parts::{
    one_line, plate, plate_size, selector, BORDER, CHOICE, FIELD_W, MAIN_H, PAD_X, QUIET_H, SCRIM,
    SELECTOR_ROOM,
};
use crate::ui_look::{UiLook, BOOT, FIELD, FOCUS, GOLD, LIT, PAPER};
use shell::settings_menu::{Control, Setting, SettingsInput, SettingsMenu};
use shell::{settings_menu, Language};
use shoal_ui::{Align, Id, Rect, TextStyle, Ui, VAlign, Vec2};

/// KeyBindings.Titles, in English: the key the language finds them by.
pub fn key_title(action: &str) -> &'static str {
    match action {
        "move_up" => "Forward",
        "move_down" => "Backward",
        "move_left" => "Left",
        "move_right" => "Right",
        "jump" => "Jump",
        "shove" => "Shove",
        "brace" => "Brace",
        "grab" => "Grab",
        "pause" => "Pause",
        "spectate_previous" => "Previous view",
        "spectate_next" => "Next view",
        "spectate_free" => "Free camera",
        "spectate_follow" => "Follow",
        "spectate_ghost" => "Ghost",
        _ => "",
    }
}

pub(super) fn setting_id(setting: Setting) -> Id {
    Id::new(&format!("settings.{setting:?}"))
}

/// A list's field: as wide as its longest word, in any language, within `room`.
pub(super) fn list_field_w(ui: &mut Ui, look: &UiLook, shown: &[String], room: f32) -> f32 {
    let words = look.menu(18.0);
    let widest = shown
        .iter()
        .map(|word| ui.measure(word, &words, None).x)
        .fold(0.0, f32::max);
    (widest + SELECTOR_ROOM).clamp(FIELD_W, room.max(FIELD_W))
}

const KEY_W: f32 = 150.0;
pub(super) const KEY_WORD: f32 = 17.0;
/// Between a key's word and its field's edges, both sides together.
pub(super) const KEY_ROOM: f32 = 16.0;

/// A page of keys' fields: one width, its longest word's, in what its longest name leaves.
pub(super) fn key_field_w(
    ui: &mut Ui,
    look: &UiLook,
    lang: &Language,
    page: &[Control],
    half: f32,
) -> f32 {
    let words = look.button(KEY_WORD).text;
    let waits = ["Press a key…", "Press a button…", "Replay's key"].map(|word| lang.t(word));
    let rows = page.iter().filter_map(|control| match control {
        Control::Key {
            title,
            said,
            waiting,
            ..
        } => Some((title, (!waiting).then_some(said))),
        _ => None,
    });
    let (mut named, mut widest) = (0.0, 0.0);
    for (title, said) in rows {
        named = f32::max(named, ui.measure(title, &look.choice_name(), None).x);
        if let Some(said) = said {
            widest = f32::max(widest, ui.measure(said, &words, None).x);
        }
    }
    for wait in &waits {
        widest = f32::max(widest, ui.measure(wait, &words, None).x);
    }
    (widest + KEY_ROOM).clamp(KEY_W, (half - named - 8.0).max(KEY_W))
}

/// A word too long for its field is said smaller, whole: the French for "Press a key…".
pub(super) fn key_word_size(ui: &mut Ui, look: &UiLook, said: &str, field: f32) -> f32 {
    let wide = ui.measure(said, &look.button(KEY_WORD).text, None).x;
    KEY_WORD * ((field - KEY_ROOM) / wide.max(1.0)).min(1.0)
}

pub(super) const NAME_W: f32 = 240.0;

/// A title too long for its column is said smaller, on one line: it wrapped onto the row below.
pub(super) fn row_name_style(ui: &mut Ui, look: &UiLook, name: &str) -> TextStyle {
    one_line(ui, look.choice_name(), name, NAME_W)
}

fn row_name(ui: &mut Ui, look: &UiLook, r: Rect, name: &str) {
    let style = row_name_style(ui, look, name);
    ui.text_in(r, name, &style, VAlign::Middle);
}

/// A list's hint goes under its row; returns the height taken. `key_w`: a key's field.
fn control_row(
    ui: &mut Ui,
    look: &UiLook,
    (at, w, key_w): (Vec2, f32, f32),
    control: &Control,
    out: &mut Option<SettingsInput>,
) -> f32 {
    let row = Rect::new(at.x, at.y, w, CHOICE);
    let name_w = NAME_W;
    match control {
        Control::Slider {
            setting,
            name,
            low,
            high,
            value,
            said,
        } => {
            row_name(ui, look, Rect::new(row.x, row.y, name_w, row.h), name);
            let (_, rest) = row.split_left(name_w);
            let (bar, number) = rest.split_left(rest.w - 64.0);
            let mut v = *value;
            let step = if *setting == Setting::Fov { 1.0 } else { 0.0 };
            if ui
                .slider(
                    setting_id(*setting),
                    bar.inset_xy(12.0, 0.0),
                    &mut v,
                    *low..=*high,
                    step,
                    &look.slider(),
                )
                .changed
            {
                *out = Some(SettingsInput::Slider(*setting, v));
            }
            ui.text_in(
                number,
                said,
                &look.menu(19.0).align(Align::Right),
                VAlign::Middle,
            );
            CHOICE
        }
        Control::Toggle { setting, name, on } => {
            row_name(ui, look, Rect::new(row.x, row.y, name_w, row.h), name);
            let mut v = *on;
            let r = Rect::new(row.x + name_w + 12.0, row.y, 60.0, row.h);
            if ui
                .toggle(setting_id(*setting), r, &mut v, "", &look.toggle())
                .changed
            {
                *out = Some(SettingsInput::Toggle(*setting, v));
            }
            CHOICE
        }
        Control::List {
            setting,
            name,
            shown,
            index,
            hint,
        } => {
            let fw = list_field_w(ui, look, shown, row.w - name_w - 12.0);
            row_name(ui, look, Rect::new(row.x, row.y, name_w, row.h), name);
            let r = Rect::new(row.x + name_w + 12.0, row.y + 2.0, fw, row.h - 4.0);
            if let Some(at) = selector(ui, look, setting_id(*setting), r, shown, *index) {
                *out = Some(SettingsInput::List(*setting, at));
            }
            if hint.is_empty() {
                CHOICE
            } else {
                let style = TextStyle::new(look.serif, 15.0, PAPER.fade(0.8));
                let lay = ui.text_in(
                    Rect::new(row.x, row.bottom(), w, 60.0),
                    hint,
                    &style,
                    VAlign::Top,
                );
                CHOICE + lay.height + 8.0
            }
        }
        Control::Key {
            action,
            title,
            said,
            waiting,
        } => {
            let cell = Rect::new(at.x, at.y, w, 36.0);
            ui.text_in(
                Rect::new(cell.x, cell.y, cell.w - key_w - 8.0, cell.h),
                title,
                &look.choice_name(),
                VAlign::Middle,
            );
            let r = Rect::new(cell.right() - key_w, cell.y + 2.0, key_w, cell.h - 4.0);
            let mut style = look.button(key_word_size(ui, look, said, key_w));
            if *waiting {
                style.text = style.text.color(LIT);
                style.border = FOCUS;
            }
            if ui
                .button(Id::new(&format!("settings.key.{action}")), r, said, &style)
                .clicked
            {
                *out = Some(SettingsInput::Listen(action.clone()));
            }
            36.0
        }
    }
}

/// The language's row stands under every page, apart.
pub(super) fn language_apart(controls: &[Control]) -> (&[Control], Option<&Control>) {
    match controls.split_last() {
        Some((last, rest))
            if matches!(
                last,
                Control::List {
                    setting: Setting::Language,
                    ..
                }
            ) =>
        {
            (rest, Some(last))
        }
        _ => (controls, None),
    }
}

/// Between the settings plate and the screen's top and bottom, at the least.
pub(super) const SETTINGS_EDGE: f32 = 8.0;

pub(super) fn control_id(control: &Control) -> Option<Id> {
    match control {
        Control::Slider { setting, .. }
        | Control::Toggle { setting, .. }
        | Control::List { setting, .. } => Some(setting_id(*setting)),
        Control::Key { .. } => None,
    }
}

/// The settings plate's heights, found before it is drawn so that it can be centred.
pub(super) struct SettingsRoom {
    title_h: f32,
    tab_h: f32,
    /// Of its rows, what is shown at once.
    pub page_h: f32,
    pub rows_h: f32,
    pub keys: bool,
    /// The whole plate, its moulding in.
    pub outer: Vec2,
}

pub(super) fn settings_room(
    ui: &mut Ui,
    look: &UiLook,
    page: &[Control],
    foot: bool,
) -> SettingsRoom {
    let tall = ui.screen().h;
    let inner_w = 700.0 - 2.0 * (PAD_X + BORDER);
    let title_h = 30.0 * 1.4;
    let tab_h = 19.0 * 1.4 + 12.0;
    let keys = page.iter().any(|c| matches!(c, Control::Key { .. }));
    let hint_style = TextStyle::new(look.serif, 15.0, PAPER.fade(0.8));
    let page_h = if keys {
        page.len().div_ceil(2) as f32 * 36.0 + 12.0 + QUIET_H
    } else {
        page.iter()
            .map(|c| match c {
                Control::List { hint, .. } if !hint.is_empty() => {
                    CHOICE + ui.measure(hint, &hint_style, Some(inner_w)).y + 8.0
                }
                _ => CHOICE,
            })
            .sum::<f32>()
    }
    .max(150.0);
    let foot_h = if foot { 10.0 + 7.0 + CHOICE } else { 0.0 };
    let rest_h = title_h + 12.0 + tab_h + 14.0 + foot_h + 16.0 + MAIN_H;
    let rows_h = page_h;
    // The keys stand in two columns and are not scrolled: a test holds them to the screen.
    let page_h = if keys {
        rows_h
    } else {
        let most = tall - 2.0 * SETTINGS_EDGE - plate_size(Vec2::ZERO).y - rest_h;
        rows_h.min(most.max(3.0 * CHOICE))
    };
    let inner_h = rest_h + page_h;
    SettingsRoom {
        title_h,
        tab_h,
        page_h,
        rows_h,
        keys,
        outer: plate_size(Vec2::new(inner_w, inner_h)),
    }
}

/// Where a settings page stands scrolled (ADR 0220), kept by the caller between frames.
#[derive(Default)]
pub struct PageScroll {
    pub(super) at: f32,
    pub(super) page: usize,
    followed: Option<Id>,
}

/// `at` moved the least that shows `top..bottom` in a view `tall` high.
pub(super) fn into_view(at: f32, (top, bottom): (f32, f32), tall: f32) -> f32 {
    if top < at {
        top
    } else if bottom > at + tall {
        bottom - tall
    } else {
        at
    }
}

/// The page pressed, if it is another.
fn tabs(
    ui: &mut Ui,
    look: &UiLook,
    lang: &Language,
    row: Rect,
    page: usize,
) -> Option<SettingsInput> {
    let line = Rect::new(row.x, row.bottom() - 1.0, row.w, 1.0);
    ui.rect(line, GOLD.fade(0.5), 0.0);
    let mut turned = None;
    let mut x = row.x;
    let tab_text = TextStyle::new(look.serif, 19.0, PAPER);
    for (at, name) in settings_menu::PAGE_TITLES.iter().enumerate() {
        let words = lang.t(name);
        let w = ui.measure(&words, &tab_text, None).x + 32.0;
        let r = Rect::new(x, row.y, w, row.h);
        let resp = ui.interact(Id::new("settings.tab").with(at as u64), r, true);
        let on = at == page;
        let lit = resp.hovered || (resp.focused && ui.show_focus());
        let colour = if lit {
            LIT
        } else if on {
            PAPER
        } else {
            PAPER.fade(0.65)
        };
        let style = tab_text.color(colour).align(Align::Center);
        ui.text_in(r, &words, &style, VAlign::Middle);
        if on {
            ui.rect(Rect::new(r.x, r.bottom() - 3.0, r.w, 3.0), BOOT, 0.0);
        } else if resp.focused && ui.show_focus() {
            ui.rect(Rect::new(r.x, r.bottom() - 2.0, r.w, 2.0), FOCUS, 0.0);
        }
        if resp.clicked && !on {
            turned = Some(SettingsInput::Page(at));
        }
        x += w + 4.0;
    }
    turned
}

/// A page of keys, in two columns, and what sets them back.
fn key_page(
    ui: &mut Ui,
    look: &UiLook,
    lang: &Language,
    (page, pads): (&[Control], bool),
    area: Rect,
    out: &mut Option<SettingsInput>,
) {
    let half = (area.w - 18.0) * 0.5;
    let key_w = key_field_w(ui, look, lang, page, half);
    for (at, control) in page.iter().enumerate() {
        let x = area.x + (at % 2) as f32 * (half + 18.0);
        let y = area.y + (at / 2) as f32 * 36.0;
        control_row(ui, look, (Vec2::new(x, y), half, key_w), control, out);
    }
    let reset = lang.t(if pads { "Reset buttons" } else { "Reset keys" });
    let quiet = look.button_quiet();
    let w = ui.measure(&reset, &quiet.text, None).x + 32.0;
    let y = area.y + page.len().div_ceil(2) as f32 * 36.0 + 12.0;
    let r = Rect::new(area.center().x - w * 0.5, y, w, QUIET_H);
    if ui.button("settings.reset_keys", r, &reset, &quiet).clicked {
        *out = Some(SettingsInput::ResetKeys);
    }
}

/// A page of rows `rows_h` tall, scrolled where its area shows less.
fn row_page(
    ui: &mut Ui,
    look: &UiLook,
    page: &[Control],
    (area, rows_h): (Rect, f32),
    (scroll, wheel): (&mut PageScroll, f32),
    out: &mut Option<SettingsInput>,
) {
    let most = (rows_h - area.h).max(0.0);
    let scrolls = most > 0.0;
    scroll.at = (scroll.at - wheel * CHOICE).clamp(0.0, most);
    let focus = ui.focused();
    let mut focused = None;
    // A page that scrolls leaves its thumb's width free; the focus's ring shows past a row.
    let row_w = if scrolls { area.w - 12.0 } else { area.w };
    if scrolls {
        ui.push_clip(Rect::new(area.x - 6.0, area.y, area.w + 12.0, area.h));
    }
    let mut top = 0.0;
    for control in page {
        let at = Vec2::new(area.x, area.y + top - scroll.at);
        let h = control_row(ui, look, (at, row_w, KEY_W), control, out);
        if focus.is_some() && control_id(control) == focus {
            focused = Some((top, top + h));
        }
        top += h;
    }
    if scrolls {
        ui.pop_clip();
        let track = Rect::new(area.right() - 4.0, area.y, 4.0, area.h);
        ui.rect(track, FIELD, 2.0);
        let thumb_h = (track.h * area.h / rows_h).max(24.0);
        let ty = track.y + (track.h - thumb_h) * (scroll.at / most);
        ui.rect(Rect::new(track.x, ty, track.w, thumb_h), GOLD, 2.0);
    }
    // The focus reached by the keys or a pad is brought into view, once: the wheel is free after.
    if let Some(row) = focused.filter(|_| scroll.followed != focus) {
        scroll.at = into_view(scroll.at, row, area.h).clamp(0.0, most);
    }
    scroll.followed = focus;
}

/// `controls`: [`SettingsMenu::controls`] for this frame; returns for [`SettingsMenu::input`].
pub fn draw_settings(
    ui: &mut Ui,
    look: &UiLook,
    lang: &Language,
    menu: &SettingsMenu,
    controls: &[Control],
    (scroll, wheel): (&mut PageScroll, f32),
) -> Option<SettingsInput> {
    let screen = ui.screen();
    ui.rect(screen, SCRIM, 0.0);
    let (page, foot) = language_apart(controls);
    let SettingsRoom {
        title_h,
        tab_h,
        page_h,
        rows_h,
        keys,
        outer,
    } = settings_room(ui, look, page, foot.is_some());
    let outer = Rect::centered(screen.center(), outer);
    let inner = plate(ui, look, outer);
    let mut y = inner.y;
    ui.text(
        Vec2::new(inner.x, y),
        &lang.t("Settings"),
        &look.plate_title(),
    );
    y += title_h + 12.0;
    let tab_row = Rect::new(inner.x, y, inner.w, tab_h);
    let mut out = tabs(ui, look, lang, tab_row, menu.page);
    y += tab_h + 14.0;

    let area = Rect::new(inner.x, y, inner.w, page_h);
    if keys {
        let page = (page, menu.hears_pad());
        key_page(ui, look, lang, page, area, &mut out);
    } else {
        if scroll.page != menu.page {
            *scroll = PageScroll {
                page: menu.page,
                ..PageScroll::default()
            };
        }
        let scroll = (scroll, wheel);
        row_page(ui, look, page, (area, rows_h), scroll, &mut out);
    }
    y = area.bottom();

    if let Some(language) = foot {
        y += 10.0;
        ui.rect(Rect::new(inner.x, y, inner.w, 1.0), GOLD.fade(0.5), 0.0);
        y += 7.0;
        y += control_row(
            ui,
            look,
            (Vec2::new(inner.x, y), inner.w, KEY_W),
            language,
            &mut out,
        );
    }

    y += 16.0;
    let reset = lang.t("Reset all settings");
    let quiet = look.button_quiet();
    let reset_w = ui.measure(&reset, &quiet.text, None).x + 32.0;
    let reset_rect = Rect::new(inner.x, y + (MAIN_H - QUIET_H) * 0.5, reset_w, QUIET_H);
    if ui
        .button("settings.defaults", reset_rect, &reset, &quiet)
        .clicked
    {
        out = Some(SettingsInput::Defaults);
    }
    let back = Rect::new(inner.x + reset_w + 6.0, y, inner.w - reset_w - 6.0, MAIN_H);
    if ui
        .button("settings.back", back, &lang.t("Back"), &look.button_main())
        .clicked
    {
        out = Some(SettingsInput::Back);
    }
    if ui.input().nav.back {
        out = Some(SettingsInput::Back);
    }
    out
}
