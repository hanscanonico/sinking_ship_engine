//! The main menu.

use super::parts::{
    choice, fitted, pick_selector, plate, plate_size, text_field, Typed, BORDER, CHOICE, FIELD_W,
    MAIN_H, PAD_X, QUIET_H,
};
use super::tiles::{fleet, fleet_h, tile_row};
use super::wordmark::under_the_mark;
use crate::ui_look::{UiLook, AMBER, FOCUS, GOLD, LIT, PAPER, SAND, WORKING};
use shell::main_menu::{MainMenu, MenuInput};
use shell::Language;
use shoal_ui::{Align, Column, Id, Rect, TextStyle, Ui, VAlign, Vec2};

/// What the main menu shows that its model does not hold.
#[derive(Clone, Debug, Default)]
pub struct MenuView {
    pub version: String,
    pub typed: Typed,
    /// The day's sinking's button, said whole (`Flow::daily_words`).
    pub daily: String,
}

/// The main menu's plate, and the room's match's.
pub(super) const MENU_W: f32 = 560.0;

/// `.fold`: the line that opens and shuts the custom match; whether it was pressed.
fn fold_line(ui: &mut Ui, look: &UiLook, row: Rect, words: &str) -> bool {
    let style = TextStyle::new(look.serif, 18.0, SAND);
    let w = ui.measure(words, &style, None).x;
    let r = Rect::new(row.x, row.y, w + 4.0, row.h);
    let resp = ui.interact(Id::new("menu.fold"), r, true);
    let focused = resp.focused && ui.show_focus();
    let colour = if resp.hovered || focused { LIT } else { SAND };
    ui.text_in(r, words, &style.color(colour), VAlign::Middle);
    if focused {
        ui.rect(Rect::new(r.x, r.bottom() - 4.0, w, 1.0), FOCUS, 0.0);
    }
    resp.clicked
}

/// The two rules' rows, one under the other.
const RULES_H: f32 = 2.0 * 32.0 + 4.0;

/// What the fold opens: the seed, the rules and the time of day.
fn custom_match(
    ui: &mut Ui,
    look: &UiLook,
    lang: &Language,
    (menu, typed): (&MainMenu, &Typed),
    col: &mut Column,
    out: &mut Vec<MenuInput>,
) {
    let (left, top) = (col.x, col.y);
    let indent = |r: Rect| Rect::new(r.x + 16.0, r.y, r.w - 16.0, r.h);
    let r = indent(col.next(CHOICE));
    let r = choice(ui, look, r, &lang.t("Seed"), FIELD_W);
    let seed = (menu.seed.as_str(), "random");
    if let Some(seed) = text_field(ui, look, "menu.seed", r, seed, typed) {
        out.push(MenuInput::Seed(seed));
    }
    let r = indent(col.next(RULES_H));
    let r = Rect::new(r.x, r.y, r.w, 32.0);
    let r = choice(ui, look, r, &lang.t("Rules"), FIELD_W);
    let mut fast = menu.fast;
    let words = lang.t("Fast sinking");
    if ui
        .toggle("menu.fast", r, &mut fast, &words, &look.toggle())
        .changed
    {
        out.push(MenuInput::Fast(fast));
    }
    let r = r.translate(Vec2::new(0.0, 36.0));
    let mut bonuses = menu.bonuses;
    let words = lang.t("Bonuses");
    if ui
        .toggle("menu.bonuses", r, &mut bonuses, &words, &look.toggle())
        .changed
    {
        out.push(MenuInput::Bonuses(bonuses));
    }
    let r = indent(col.next(CHOICE));
    let r = choice(ui, look, r, &lang.t("Time of day"), FIELD_W);
    if let Some(at) = pick_selector(ui, look, "menu.time", r, &menu.times(lang)) {
        out.push(MenuInput::Time(at));
    }
    let line = Rect::new(left, top + 4.0, 2.0, col.y - top - 8.0);
    ui.rect(line, GOLD.fade(0.4), 0.0);
}

/// The ways into a match, all dead while one is made.
fn starts(
    ui: &mut Ui,
    look: &UiLook,
    lang: &Language,
    (menu, daily): (&MainMenu, &str),
    col: &mut Column,
    out: &mut Vec<MenuInput>,
) {
    let [main, plain, quiet] = if menu.baking {
        [21.0, 21.0, 17.0].map(|size| look.button_off(size))
    } else {
        [look.button_main(), look.button(21.0), look.button(17.0)]
    };
    let cells = col.next(MAIN_H).columns(3, 6.0);
    col.next(8.0);
    let ways = [
        ("menu.play", cells[0], lang.t("Play"), &main),
        ("menu.watch", cells[1], lang.t("Watch"), &plain),
        ("menu.online", cells[2], lang.t("Play online"), &plain),
        ("menu.daily", col.next(QUIET_H), daily.to_owned(), &quiet),
    ];
    let inputs = [
        MenuInput::Play,
        MenuInput::Watch,
        MenuInput::Online,
        MenuInput::Daily,
    ];
    for ((id, cell, words, style), input) in ways.into_iter().zip(inputs) {
        if ui.button(id, cell, &words, style).clicked && !menu.baking {
            out.push(input);
        }
    }
}

/// Returns this frame's presses and changed fields, in order, for [`MainMenu::input`].
pub fn draw_main_menu(
    ui: &mut Ui,
    look: &UiLook,
    lang: &Language,
    menu: &MainMenu,
    view: &MenuView,
) -> Vec<MenuInput> {
    let screen = ui.screen();
    let mut out = Vec::new();
    let inner_w = MENU_W - 2.0 * (PAD_X + BORDER);
    let cards_h = fleet_h(menu.ship_names().len());
    let fleet_block = cards_h + 8.0;
    let title_h = 30.0 * 1.4;
    let fold_h = 18.0 * 1.4 + 8.0;
    let custom_h = if menu.custom_open {
        CHOICE + RULES_H + CHOICE
    } else {
        0.0
    };
    let problem_style = look
        .menu(19.0)
        .color(if menu.baking { WORKING } else { AMBER });
    let problem_h = if menu.problem.is_empty() {
        0.0
    } else {
        8.0 + ui.measure(&menu.problem, &problem_style, Some(inner_w)).y
    };
    let inner_h = title_h
        + 12.0
        + fleet_block
        + 2.0 * CHOICE
        + 14.0
        + fold_h
        + custom_h
        + problem_h
        + 16.0
        + MAIN_H
        + 8.0
        + QUIET_H
        + 16.0
        + QUIET_H;
    let size = plate_size(Vec2::new(inner_w, inner_h));
    let top = under_the_mark(ui, look, lang, size.y);
    let outer = Rect::new(64.0, top, size.x, size.y);
    let inner = plate(ui, look, outer);
    let mut y = inner.y;
    ui.text(
        Vec2::new(inner.x, y),
        &lang.t("Play vs bots"),
        &look.plate_title(),
    );
    look.rule(ui, Rect::new(inner.x, y + title_h, inner.w, 8.0));
    y += title_h + 12.0;
    let mut col = Column::new(inner.x, y, inner.w, 0.0);

    let r = col.next(cards_h);
    if let Some(at) = fleet(ui, look, lang, "menu.ship", r, menu) {
        out.push(MenuInput::Ship(at));
    }
    col.next(8.0);
    let r = choice(ui, look, col.next(CHOICE), &lang.t("Seats"), FIELD_W);
    if let Some(at) = pick_selector(ui, look, "menu.seats", r, &menu.seat_list()) {
        out.push(MenuInput::Seats(at));
    }
    let r = choice(ui, look, col.next(CHOICE), &lang.t("Bots"), FIELD_W);
    if let Some(at) = tile_row(ui, look, "menu.tier", r, &menu.tiers(lang)) {
        out.push(MenuInput::Tier(at));
    }
    col.next(10.0);
    if fold_line(ui, look, col.next(fold_h), &menu.fold(lang)) {
        out.push(MenuInput::Fold);
    }
    col.next(4.0);
    if menu.custom_open {
        custom_match(ui, look, lang, (menu, &view.typed), &mut col, &mut out);
    }

    if !menu.problem.is_empty() {
        col.next(8.0);
        let h = problem_h - 8.0;
        ui.text_in(col.next(h), &menu.problem, &problem_style, VAlign::Top);
    }

    col.next(16.0);
    starts(ui, look, lang, (menu, &view.daily), &mut col, &mut out);
    col.next(16.0);
    let quiet = [
        ("menu.replays", "Replays", MenuInput::Replays),
        ("menu.logbook", "Logbook", MenuInput::Logbook),
        ("menu.settings", "Settings", MenuInput::Settings),
        ("menu.credits", "Credits", MenuInput::Credits),
        ("menu.quit", "Quit", MenuInput::Quit),
    ];
    let words: Vec<String> = quiet.iter().map(|(_, label, _)| lang.t(label)).collect();
    let (style, cells) = fitted(ui, look, col.next(QUIET_H), &words);
    for ((id, _, input), (cell, said)) in quiet.into_iter().zip(cells.into_iter().zip(&words)) {
        if ui.button(id, cell, said, &style).clicked {
            out.push(input);
        }
    }

    if !view.version.is_empty() {
        let style = TextStyle::new(look.serif, 15.0, PAPER.fade(0.55)).align(Align::Right);
        ui.text_in(
            Rect::new(screen.w - 22.0 - 400.0, screen.h - 16.0 - 24.0, 400.0, 24.0),
            &view.version,
            &style,
            VAlign::Bottom,
        );
    }
    out
}
