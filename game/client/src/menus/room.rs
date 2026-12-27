//! A room: its roster and the match its host chooses.

use super::main_menu::MENU_W;
use super::parts::{
    choice, pick_selector, plate, plate_size, BORDER, CHOICE, FIELD_W, MAIN_H, PAD_X, SCRIM,
};
use super::tiles::{fleet, fleet_h, tile_row};
use crate::ui_look::{UiLook, AMBER, GOLD, LIT, PAPER, SAND};
use shell::main_menu::{MainMenu, MenuInput};
use shell::room_screen::{RoomInput, RoomModel};
use shell::Language;
use shoal_ui::{Align, Column, Rect, TextStyle, Ui, VAlign, Vec2};

/// RoomScreen.uxml, its match beside it (`draw_room_match`).
pub fn draw_room(
    ui: &mut Ui,
    look: &UiLook,
    lang: &Language,
    model: &RoomModel,
    menu: Option<&MainMenu>,
) -> Option<RoomInput> {
    let screen = ui.screen();
    ui.rect(screen, SCRIM, 0.0);
    let width = 560.0;
    let inner_w = width - 2.0 * (PAD_X + BORDER);
    let code_style = TextStyle::new(look.serif_bold, 56.0, GOLD).align(Align::Center);
    let small = TextStyle::new(look.serif, 15.0, PAPER.fade(0.6)).align(Align::Center);
    let line = look.menu(18.0);
    let note_style = look.menu(17.0).color(AMBER);
    let row_h = 30.0;
    let title_h = 30.0 * 1.4;
    let code_h = 56.0 * 1.3;
    let status_h = ui.measure(&model.status, &line, Some(inner_w)).y;
    let note_h = if model.note.is_empty() {
        0.0
    } else {
        6.0 + ui.measure(&model.note, &note_style, Some(inner_w)).y
    };
    let rows_h = model.rows.len() as f32 * row_h;
    let inner_h = title_h
        + code_h
        + 20.0
        + 12.0
        + status_h
        + note_h
        + 14.0
        + 24.0
        + ROSTER_RULE
        + rows_h
        + 16.0
        + 32.0
        + 12.0
        + MAIN_H;
    let size = plate_size(Vec2::new(inner_w, inner_h));
    let beside = room_match_size(model, menu);
    let left = screen.center().x - (size.x + ROOM_GAP + beside.x) * 0.5;
    let outer = Rect::new(left, screen.center().y - size.y * 0.5, size.x, size.y);
    let chose = draw_room_match(
        ui,
        look,
        lang,
        model,
        menu,
        Rect::new(
            outer.right() + ROOM_GAP,
            screen.center().y - beside.y * 0.5,
            beside.x,
            beside.y,
        ),
    );
    let inner = plate(ui, look, outer);
    let mut col = Column::new(inner.x, inner.y, inner.w, 0.0);
    ui.text_in(
        col.next(title_h),
        &model.title,
        &look.plate_title().align(Align::Center),
        VAlign::Top,
    );
    ui.text_in(col.next(code_h), &model.code, &code_style, VAlign::Middle);
    ui.text_in(col.next(20.0), &model.code_hint, &small, VAlign::Top);
    col.next(12.0);
    ui.text_in(col.next(status_h), &model.status, &line, VAlign::Top);
    if note_h > 0.0 {
        col.next(6.0);
        ui.text_in(
            col.next(note_h - 6.0),
            &model.note,
            &note_style,
            VAlign::Top,
        );
    }
    col.next(14.0);
    ui.text_in(
        col.next(24.0),
        &model.aboard,
        &look.choice_name(),
        VAlign::Top,
    );
    let rule = col.next(ROSTER_RULE);
    ui.rect(
        Rect::new(rule.x, rule.y + 3.0, rule.w, 1.0),
        GOLD.fade(0.35),
        0.0,
    );
    for row in &model.rows {
        let r = col.next(row_h);
        if row.you {
            let band = Rect::new(r.x - 8.0, r.y + 1.0, r.w + 16.0, r.h - 2.0);
            ui.rect(band, GOLD.fade(0.12), 4.0);
        }
        let ink = if row.bot {
            PAPER.fade(0.45)
        } else if row.you {
            LIT
        } else {
            PAPER
        };
        ui.text_in(
            Rect::new(r.x, r.y, 32.0, r.h),
            &row.lead,
            &look.menu(17.0).color(GOLD),
            VAlign::Middle,
        );
        let name = ui.text_in(
            Rect::new(r.x + 36.0, r.y, r.w - 36.0, r.h),
            &row.name,
            &look.menu(18.0).color(ink),
            VAlign::Middle,
        );
        let mut x = r.x + 36.0 + name.width + 10.0;
        for (tag, gold) in &row.tags {
            let style = TextStyle::new(look.serif_italic, 15.0, if *gold { GOLD } else { SAND });
            let lay = ui.text_in(
                Rect::new(x, r.y, r.right() - x, r.h),
                tag,
                &style,
                VAlign::Middle,
            );
            x += lay.width + 10.0;
        }
    }
    col.next(16.0);
    let mut chosen = None;
    let mut watching = model.watching;
    let watch = col.next(32.0);
    if ui
        .toggle(
            "room.watch",
            watch,
            &mut watching,
            &lang.t("Watch without a seat"),
            &look.toggle(),
        )
        .changed
        && model.watch_enabled
    {
        chosen = Some(RoomInput::Watch(watching));
    }
    col.next(12.0);
    let cells = col.next(MAIN_H).columns(2, 8.0);
    let start = if model.start_enabled {
        look.button_main()
    } else {
        look.button_off(21.0)
    };
    if ui
        .button("room.start", cells[0], &model.start, &start)
        .clicked
        && model.start_enabled
    {
        chosen = Some(RoomInput::Start);
    }
    if ui
        .button(
            "room.leave",
            cells[1],
            &lang.t("Leave room"),
            &look.button(21.0),
        )
        .clicked
    {
        chosen = Some(RoomInput::Leave);
    }
    chosen.or(chose.map(RoomInput::Choose))
}

const ROOM_GAP: f32 = 24.0;
/// The hairline between the room's count and its roster, and the air under it.
const ROSTER_RULE: f32 = 9.0;
/// A read-only choice's line.
const ROOM_LINE: f32 = 32.0;

fn room_match_size(model: &RoomModel, menu: Option<&MainMenu>) -> Vec2 {
    let inner_w = MENU_W - 2.0 * (PAD_X + BORDER);
    let body = match menu {
        Some(menu) => {
            fleet_h(menu.ship_names().len()) + 8.0 + 2.0 * CHOICE + 2.0 * 32.0 + 4.0 + CHOICE
        }
        None => model.choices.len() as f32 * ROOM_LINE,
    };
    plate_size(Vec2::new(inner_w, 30.0 * 1.4 + 8.0 + body))
}

/// The offline menu's fields (no seed, no crowd) for the host; a guest sees what was chosen.
fn draw_room_match(
    ui: &mut Ui,
    look: &UiLook,
    lang: &Language,
    model: &RoomModel,
    menu: Option<&MainMenu>,
    outer: Rect,
) -> Option<MenuInput> {
    let inner = plate(ui, look, outer);
    let mut col = Column::new(inner.x, inner.y, inner.w, 0.0);
    ui.text_in(
        col.next(30.0 * 1.4),
        &lang.t(shell::room_text::MATCH),
        &look.plate_title(),
        VAlign::Top,
    );
    col.next(8.0);
    let Some(menu) = menu else {
        for (name, value) in &model.choices {
            let r = choice(ui, look, col.next(ROOM_LINE), name, FIELD_W);
            ui.text_in(
                r,
                value,
                &look.menu(18.0).align(Align::Right),
                VAlign::Middle,
            );
        }
        return None;
    };
    let mut out = None;
    let r = col.next(fleet_h(menu.ship_names().len()));
    if let Some(at) = fleet(ui, look, lang, "room.ship", r, menu) {
        out = Some(MenuInput::Ship(at));
    }
    col.next(8.0);
    let r = choice(ui, look, col.next(CHOICE), &lang.t("Seats"), FIELD_W);
    if let Some(at) = pick_selector(ui, look, "room.seats", r, &menu.seat_list()) {
        out = Some(MenuInput::Seats(at));
    }
    let r = choice(ui, look, col.next(CHOICE), &lang.t("Bots"), FIELD_W);
    if let Some(at) = tile_row(ui, look, "room.tier", r, &menu.tiers(lang)) {
        out = Some(MenuInput::Tier(at));
    }
    let rules = col.next(2.0 * 32.0 + 4.0);
    let f = choice(
        ui,
        look,
        Rect::new(rules.x, rules.y, rules.w, 32.0),
        &lang.t("Rules"),
        FIELD_W,
    );
    let mut fast = menu.fast;
    let words = lang.t("Fast sinking");
    if ui
        .toggle("room.fast", f, &mut fast, &words, &look.toggle())
        .changed
    {
        out = Some(MenuInput::Fast(fast));
    }
    let mut bonuses = menu.bonuses;
    let below = f.translate(Vec2::new(0.0, 36.0));
    let words = lang.t("Bonuses");
    if ui
        .toggle("room.bonuses", below, &mut bonuses, &words, &look.toggle())
        .changed
    {
        out = Some(MenuInput::Bonuses(bonuses));
    }
    let r = choice(ui, look, col.next(CHOICE), &lang.t("Time of day"), FIELD_W);
    if let Some(at) = pick_selector(ui, look, "room.time", r, &menu.times(lang)) {
        out = Some(MenuInput::Time(at));
    }
    out
}
