//! The menus drawn from the shell's models, giving back this frame's presses as its inputs.

use shell::credits::Kind;
use shell::main_menu::{MainMenu, MenuInput, Pick};
use shell::online_menu::{CodeEdit, OnlineInput, OnlineMenu};
use shell::pause_menu::{PauseChoice, PauseModel};
use shell::replays::{ReplaysChoice, ReplaysMenu};
use shell::room_screen::{RoomInput, RoomModel};
use shell::settings_menu::{self, Control, Setting, SettingsInput, SettingsMenu};
use shell::{KeyWords, Language, Seats, Words};
use shoal_ui::{Align, ButtonStyle, Color, Column, Id, Rect, TextStyle, Ui, VAlign, Vec2};
use sim::match_transcript::MatchTranscript;
use sim::replay_file::ReplayFile;

use crate::ui_look::{
    pack, UiLook, AMBER, BOOT, FIELD, FIELD_BORDER, FOCUS, GOLD, LIT, PAPER, SAND, WORKING,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Screen {
    MainMenu,
    Settings,
    Pause,
    Credits,
    Online,
    Room,
}

/// Focused as a screen opens, so keys and a pad work at once.
pub fn first_focus(screen: Screen) -> Id {
    Id::new(match screen {
        Screen::MainMenu => "menu.play",
        Screen::Settings => "settings.back",
        Screen::Pause => "pause.resume",
        Screen::Credits => "credits.back",
        Screen::Online => "online.quick",
        Screen::Room => "room.start",
    })
}

/// Text typed this frame, for the field with the focus.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Typed {
    pub text: String,
    pub backspace: bool,
}

/// What the main menu shows that its model does not hold.
#[derive(Clone, Debug, Default)]
pub struct MenuView {
    pub version: String,
    pub typed: Typed,
    /// The day's sinking's button, said whole (`Flow::daily_words`).
    pub daily: String,
}

/// `.screen`'s scrim behind a plate over the world (pause, settings).
const SCRIM: Color = Color::rgba(34, 37, 43, 140);

/// `.plate`'s border and padding.
const BORDER: f32 = 2.0;
const PAD_X: f32 = 28.0;
const PAD_Y: f32 = 22.0;
/// `.choice`'s least height.
const CHOICE: f32 = 40.0;
/// `.field`'s width.
const FIELD_W: f32 = 230.0;
/// 21 px words and 9 px padding; a quiet button 18 px and 6 px.
const MAIN_H: f32 = 46.0;
const QUIET_H: f32 = 36.0;

/// Returns the box inside its border and padding.
fn plate(ui: &mut Ui, look: &UiLook, r: Rect) -> Rect {
    look.plaque(ui, r);
    r.inset_xy(PAD_X + BORDER, PAD_Y + BORDER)
}

fn plate_size(inner: Vec2) -> Vec2 {
    inner + Vec2::new(2.0 * (PAD_X + BORDER), 2.0 * (PAD_Y + BORDER))
}

/// Of a selector's width its word cannot use: its edge, its chevrons, a hair for rounding.
const SELECTOR_ROOM: f32 = 74.0;

/// The menus' dropdowns: a click on the left chevron steps back, anywhere else forward.
fn selector(
    ui: &mut Ui,
    look: &UiLook,
    id: Id,
    rect: Rect,
    shown: &[String],
    index: usize,
) -> Option<usize> {
    let r = ui.interact(id, rect, true);
    let n = shown.len();
    let field = rect.inset_xy(0.0, 2.0);
    let border = if r.focused && ui.show_focus() {
        FOCUS
    } else if r.hovered {
        GOLD
    } else {
        FIELD_BORDER
    };
    look.field(ui, field, border);
    let value = shown.get(index).map_or("", String::as_str);
    let lit = r.hovered || (r.focused && ui.show_focus());
    let words = look.menu(18.0).color(if lit { LIT } else { PAPER });
    ui.clip(field.inset_xy(10.0, 0.0), |ui| {
        ui.text_in(
            Rect::new(field.x + 10.0, field.y, field.w - 70.0, field.h),
            value,
            &words,
            VAlign::Middle,
        );
    });
    let cy = field.center().y;
    let back = Vec2::new(field.right() - 44.0, cy);
    let fore = Vec2::new(field.right() - 18.0, cy);
    let ink = if n > 1 { GOLD } else { GOLD.fade(0.35) };
    ui.line(
        back + Vec2::new(3.0, -5.0),
        back + Vec2::new(-2.0, 0.0),
        2.0,
        ink,
    );
    ui.line(
        back + Vec2::new(-2.0, 0.0),
        back + Vec2::new(3.0, 5.0),
        2.0,
        ink,
    );
    ui.line(
        fore + Vec2::new(-3.0, -5.0),
        fore + Vec2::new(2.0, 0.0),
        2.0,
        ink,
    );
    ui.line(
        fore + Vec2::new(2.0, 0.0),
        fore + Vec2::new(-3.0, 5.0),
        2.0,
        ink,
    );
    if n < 2 {
        return None;
    }
    let nav = ui.input().nav;
    let mut step = 0i32;
    if r.focused && nav.left {
        step = -1;
    } else if r.focused && nav.right {
        step = 1;
    } else if r.clicked {
        let on_back = ui
            .input()
            .mouse
            .is_some_and(|p| !nav.activate && p.x >= back.x - 14.0 && p.x < back.x + 13.0);
        step = if on_back { -1 } else { 1 };
    }
    (step != 0).then(|| (index as i32 + step).rem_euclid(n as i32) as usize)
}

const TILE_H: f32 = 34.0;
const TILE_GAP: f32 = 6.0;
const TILE_TEXT: f32 = 17.0;
const TILE_TEXT_MIN: f32 = 11.0;
const TILE_PAD: f32 = 8.0;
const FLEET_COLUMNS: usize = 4;
const CARD_H: f32 = 68.0;
/// Under her name, at her card's foot.
const CARD_NAME_H: f32 = 24.0;
/// The main menu's plate, and the room's match's.
const MENU_W: f32 = 560.0;

fn fleet_h(ships: usize) -> f32 {
    let rows = ships.div_ceil(FLEET_COLUMNS).max(1) as f32;
    rows * CARD_H + (rows - 1.0) * TILE_GAP
}

fn tile_w(w: f32, columns: usize) -> f32 {
    let columns = columns.max(1);
    (w - (columns - 1) as f32 * TILE_GAP) / columns as f32
}

/// One line always: a name wider than its tile ("Trois-mâts barque") is set smaller.
fn tile_words(ui: &mut Ui, look: &UiLook, name: &str, w: f32) -> TextStyle {
    let words = look.menu(TILE_TEXT).align(Align::Center);
    one_line(ui, words, name, w - 2.0 * TILE_PAD)
}

/// `style` made small enough for `text` to stand on one line `room` wide.
fn one_line(ui: &mut Ui, style: TextStyle, text: &str, room: f32) -> TextStyle {
    let wide = ui.measure(text, &style, None).x;
    if wide > room {
        style.size((style.size * room / wide).floor().max(TILE_TEXT_MIN))
    } else {
        style
    }
}

/// Where entry `at` of `n` stands, a last row that is not full set in the middle.
fn tile_at(rect: Rect, at: usize, n: usize, columns: usize, h: f32) -> Rect {
    let w = tile_w(rect.w, columns);
    let (row, column) = (at / columns, at % columns);
    let in_row = (n - row * columns).min(columns);
    let spare = (columns - in_row) as f32 * (w + TILE_GAP) * 0.5;
    Rect::new(
        rect.x + spare + column as f32 * (w + TILE_GAP),
        rect.y + row as f32 * (h + TILE_GAP),
        w,
        h,
    )
}

struct Tile {
    rect: Rect,
    picked: bool,
    hovered: bool,
    focus: bool,
}

/// Only the picked tile takes the focus, so the keys pass the list in one step.
fn tiles(
    ui: &mut Ui,
    id: &str,
    places: &[Rect],
    pick: &Pick,
    mut draw: impl FnMut(&mut Ui, usize, &str, &Tile),
) -> Option<usize> {
    let n = pick.shown.len();
    let picked = pick.index.max(0) as usize;
    let mut out = None;
    for (at, (name, &rect)) in pick.shown.iter().zip(places).enumerate() {
        let is_picked = at == picked;
        let tile = if is_picked {
            Id::new(id)
        } else {
            Id::new(id).with(at as u64 + 1)
        };
        let resp = ui.interact(tile, rect, is_picked);
        let tile = Tile {
            rect,
            picked: is_picked,
            hovered: resp.hovered,
            focus: resp.focused && ui.show_focus(),
        };
        draw(ui, at, name, &tile);
        if is_picked && resp.focused && n > 1 {
            let nav = ui.input().nav;
            let step = i32::from(nav.right) - i32::from(nav.left);
            if step != 0 {
                out = Some((at as i32 + step).rem_euclid(n as i32) as usize);
            }
        } else if resp.clicked && !is_picked {
            out = Some(at);
        }
    }
    out
}

fn draw_tile(ui: &mut Ui, look: &UiLook, name: &str, tile: &Tile) {
    let (fill, border) = if tile.picked {
        (BOOT, if tile.focus { FOCUS } else { GOLD })
    } else if tile.hovered {
        (Color::rgb(97, 63, 37), GOLD)
    } else {
        (FIELD, FIELD_BORDER)
    };
    let edge = (if tile.focus { 2.0 } else { 1.0 }, 3.0);
    let skin = look.art.map(|art| art.enamel);
    ui.skinned(tile.rect, fill, border, edge, skin.as_ref());
    let lit = tile.hovered || tile.focus;
    let words = tile_words(ui, look, name, tile.rect.w).color(if lit { LIT } else { PAPER });
    // Laid out over the whole tile, so the margin's slack keeps a fitted name from wrapping.
    ui.clip(tile.rect.inset_xy(4.0, 0.0), |ui| {
        ui.text_in(tile.rect, name, &words, VAlign::Middle);
    });
}

/// Her portrait, her name at its foot; a plain tile where she has none.
fn draw_card(ui: &mut Ui, look: &UiLook, ship: &str, name: &str, tile: &Tile) {
    let drawn = look
        .art
        .and_then(|art| Some((art.card(ship)?, art.enamel.rim)));
    let Some((card, rim)) = drawn else {
        return draw_tile(ui, look, name, tile);
    };
    let lit = tile.hovered || tile.focus;
    let inside = tile.rect.inset(1.5);
    // The card is 16 by 9: cut above and below to its tile.
    let cut = ((1.0 - inside.h / inside.w * 16.0 / 9.0) * 0.5).max(0.0);
    let tint = if tile.picked || lit {
        Color::WHITE
    } else {
        Color::rgb(214, 214, 218)
    };
    ui.image_rounded(inside, card, [0.0, cut, 1.0, 1.0 - cut], tint, 4.0);
    let foot = Rect::new(
        inside.x,
        inside.bottom() - CARD_NAME_H,
        inside.w,
        CARD_NAME_H,
    );
    let band = if tile.picked {
        BOOT.with_alpha(0.92)
    } else {
        Color::rgba_f(10, 12, 16, 0.62)
    };
    ui.rect(foot, band, 3.0);
    let words = tile_words(ui, look, name, tile.rect.w).color(if lit { LIT } else { PAPER });
    // The rim stands over the foot's last pixels.
    let clear = foot.translate(Vec2::new(0.0, -2.0));
    ui.clip(clear.inset_xy(2.0, 0.0), |ui| {
        ui.text_in(clear, name, &words, VAlign::Middle);
    });
    let border = match (tile.focus, tile.picked || tile.hovered) {
        (true, _) => LIT,
        (_, true) => FOCUS,
        _ => FIELD_BORDER,
    };
    ui.slice(tile.rect, &rim, border);
}

fn fleet(
    ui: &mut Ui,
    look: &UiLook,
    lang: &Language,
    id: &str,
    rect: Rect,
    menu: &MainMenu,
) -> Option<usize> {
    let pick = menu.ships(lang);
    let n = pick.shown.len();
    let places: Vec<Rect> = (0..n)
        .map(|at| tile_at(rect, at, n, FLEET_COLUMNS, CARD_H))
        .collect();
    let ships = menu.ship_names();
    tiles(ui, id, &places, &pick, |ui, at, name, tile| {
        draw_card(ui, look, &ships[at], name, tile);
    })
}

fn tile_row(ui: &mut Ui, look: &UiLook, id: &str, row: Rect, pick: &Pick) -> Option<usize> {
    let n = pick.shown.len();
    let row = Rect::new(row.x, row.center().y - TILE_H * 0.5, row.w, TILE_H);
    let places: Vec<Rect> = (0..n).map(|at| tile_at(row, at, n, n, TILE_H)).collect();
    tiles(ui, id, &places, pick, |ui, _, name, tile| {
        draw_tile(ui, look, name, tile);
    })
}

/// Returns the box for its control, right-aligned, `w` wide.
fn choice(ui: &mut Ui, look: &UiLook, row: Rect, name: &str, w: f32) -> Rect {
    ui.text_in(
        Rect::new(row.x, row.y, row.w - w - 8.0, row.h),
        name,
        &look.choice_name(),
        VAlign::Middle,
    );
    Rect::new(row.right() - w, row.y, w, row.h)
}

fn pick_selector(ui: &mut Ui, look: &UiLook, id: &str, rect: Rect, pick: &Pick) -> Option<usize> {
    selector(
        ui,
        look,
        Id::new(id),
        rect,
        &pick.shown,
        pick.index.max(0) as usize,
    )
}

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

fn seed_field(ui: &mut Ui, look: &UiLook, rect: Rect, seed: &str, typed: &Typed) -> Option<String> {
    let id = Id::new("menu.seed");
    let r = ui.interact(id, rect, true);
    let field = rect.inset_xy(0.0, 2.0);
    let border = if r.focused {
        FOCUS
    } else if r.hovered {
        GOLD
    } else {
        FIELD_BORDER
    };
    look.field(ui, field, border);
    let inside = field.inset_xy(10.0, 0.0);
    let words = look.menu(18.0);
    let lay = if seed.is_empty() {
        ui.text_in(
            inside,
            "random",
            &words.color(PAPER.fade(0.4)),
            VAlign::Middle,
        );
        None
    } else {
        Some(ui.text_in(inside, seed, &words, VAlign::Middle))
    };
    if r.focused {
        let x = inside.x + lay.map_or(0.0, |l| l.width) + 2.0;
        let cy = field.center().y;
        ui.line(Vec2::new(x, cy - 10.0), Vec2::new(x, cy + 10.0), 1.5, LIT);
        if typed.backspace || !typed.text.is_empty() {
            let mut text = seed.to_string();
            if typed.backspace {
                text.pop();
            }
            text.push_str(&typed.text);
            if text != seed {
                return Some(text);
            }
        }
    }
    None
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
        CHOICE + 2.0 * 32.0 + 4.0 + CHOICE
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
    // .fold
    col.next(10.0);
    let fold_rect = col.next(fold_h);
    let fold = menu.fold(lang);
    let fold_style = TextStyle::new(look.serif, 18.0, SAND);
    let fold_w = ui.measure(&fold, &fold_style, None).x;
    let fr = Rect::new(fold_rect.x, fold_rect.y, fold_w + 4.0, fold_rect.h);
    let resp = ui.interact(Id::new("menu.fold"), fr, true);
    let lit = resp.hovered || (resp.focused && ui.show_focus());
    ui.text_in(
        fr,
        &fold,
        &fold_style.color(if lit { LIT } else { SAND }),
        VAlign::Middle,
    );
    if resp.focused && ui.show_focus() {
        ui.rect(Rect::new(fr.x, fr.bottom() - 4.0, fold_w, 1.0), FOCUS, 0.0);
    }
    if resp.clicked {
        out.push(MenuInput::Fold);
    }
    col.next(4.0);

    if menu.custom_open {
        let top = col.y;
        let indent = |r: Rect| Rect::new(r.x + 16.0, r.y, r.w - 16.0, r.h);
        let r = choice(ui, look, indent(col.next(CHOICE)), &lang.t("Seed"), FIELD_W);
        if let Some(seed) = seed_field(ui, look, r, &menu.seed, &view.typed) {
            out.push(MenuInput::Seed(seed));
        }
        let rules = indent(col.next(2.0 * 32.0 + 4.0));
        let f = choice(
            ui,
            look,
            Rect::new(rules.x, rules.y, rules.w, 32.0),
            &lang.t("Rules"),
            FIELD_W,
        );
        let mut fast = menu.fast;
        if ui
            .toggle(
                "menu.fast",
                f,
                &mut fast,
                &lang.t("Fast sinking"),
                &look.toggle(),
            )
            .changed
        {
            out.push(MenuInput::Fast(fast));
        }
        let mut bonuses = menu.bonuses;
        if ui
            .toggle(
                "menu.bonuses",
                f.translate(Vec2::new(0.0, 36.0)),
                &mut bonuses,
                &lang.t("Bonuses"),
                &look.toggle(),
            )
            .changed
        {
            out.push(MenuInput::Bonuses(bonuses));
        }
        let r = choice(
            ui,
            look,
            indent(col.next(CHOICE)),
            &lang.t("Time of day"),
            FIELD_W,
        );
        if let Some(at) = pick_selector(ui, look, "menu.time", r, &menu.times(lang)) {
            out.push(MenuInput::Time(at));
        }
        ui.rect(
            Rect::new(inner.x, top + 4.0, 2.0, col.y - top - 8.0),
            GOLD.fade(0.4),
            0.0,
        );
    }

    if !menu.problem.is_empty() {
        col.next(8.0);
        let h = problem_h - 8.0;
        ui.text_in(col.next(h), &menu.problem, &problem_style, VAlign::Top);
    }

    col.next(16.0);
    let cells = col.next(MAIN_H).columns(3, 6.0);
    let main = if menu.baking {
        look.button_off(21.0)
    } else {
        look.button_main()
    };
    let plain = if menu.baking {
        look.button_off(21.0)
    } else {
        look.button(21.0)
    };
    if ui
        .button("menu.play", cells[0], &lang.t("Play"), &main)
        .clicked
        && !menu.baking
    {
        out.push(MenuInput::Play);
    }
    if ui
        .button("menu.watch", cells[1], &lang.t("Watch"), &plain)
        .clicked
        && !menu.baking
    {
        out.push(MenuInput::Watch);
    }
    if ui
        .button("menu.online", cells[2], &lang.t("Play online"), &plain)
        .clicked
        && !menu.baking
    {
        out.push(MenuInput::Online);
    }
    col.next(8.0);
    let daily = if menu.baking {
        look.button_off(17.0)
    } else {
        look.button(17.0)
    };
    if ui
        .button("menu.daily", col.next(QUIET_H), &view.daily, &daily)
        .clicked
        && !menu.baking
    {
        out.push(MenuInput::Daily);
    }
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
    let rows = if model.photo { 5.0 } else { 4.0 };
    let inner_h = title_h + 12.0 + rows * (MAIN_H + 12.0) + 12.0 + controls_h;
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
    let offered = buttons
        .into_iter()
        .filter(|button| model.photo || button.2 != PauseChoice::Photo);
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

/// Returns the text as changed this frame; typing goes in while it has the focus.
fn text_field(
    ui: &mut Ui,
    look: &UiLook,
    id: &str,
    rect: Rect,
    (text, placeholder): (&str, &str),
    typed: &Typed,
) -> Option<String> {
    let r = ui.interact(Id::new(id), rect, true);
    let field = rect.inset_xy(0.0, 2.0);
    let border = if r.focused {
        FOCUS
    } else if r.hovered {
        GOLD
    } else {
        FIELD_BORDER
    };
    look.field(ui, field, border);
    let inside = field.inset_xy(10.0, 0.0);
    let words = one_line(ui, look.menu(18.0), text, inside.w - 4.0);
    let width = if text.is_empty() {
        let grey = words.color(PAPER.fade(0.4));
        ui.text_in(inside, placeholder, &grey, VAlign::Middle);
        0.0
    } else {
        ui.text_in(inside, text, &words, VAlign::Middle).width
    };
    if !r.focused {
        return None;
    }
    let x = inside.x + width + 2.0;
    let cy = field.center().y;
    ui.line(Vec2::new(x, cy - 10.0), Vec2::new(x, cy + 10.0), 1.5, LIT);
    let mut changed = text.to_string();
    if typed.backspace {
        changed.pop();
    }
    changed.extend(typed.text.chars().filter(|c| !c.is_control()));
    (changed != text).then_some(changed)
}

/// The Unity game's CodePicker.
fn code_slots(
    ui: &mut Ui,
    look: &UiLook,
    rect: Rect,
    menu: &OnlineMenu,
    typed: &Typed,
) -> Vec<CodeEdit> {
    let mut edits = Vec::new();
    let count = menu.slots.count();
    let cells = rect.columns(count, 6.0);
    for (at, cell) in cells.into_iter().enumerate() {
        let r = ui.interact(Id::new(&format!("online.slot{at}")), cell, true);
        if r.clicked || (r.focused && menu.slot != at && !typed.text.is_empty()) {
            edits.push(CodeEdit::Slot(at));
        }
        let taking = r.focused || (menu.slot == at && !ui.show_focus());
        let border = if taking {
            FOCUS
        } else if r.hovered {
            GOLD
        } else {
            FIELD_BORDER
        };
        look.field(ui, cell.inset_xy(0.0, 2.0), border);
        let letter = menu.slots.get(at).map(String::from).unwrap_or_default();
        let words = look.menu(22.0).align(Align::Center);
        ui.text_in(cell, &letter, &words, VAlign::Middle);
        if r.focused {
            let nav = ui.input().nav;
            if nav.up {
                edits.push(CodeEdit::Turn(1));
            } else if nav.down {
                edits.push(CodeEdit::Turn(-1));
            }
            if typed.backspace {
                edits.push(CodeEdit::Erase);
            }
            edits.extend(typed.text.chars().map(CodeEdit::Type));
        }
    }
    edits
}

/// What the Online screen shows that its model does not hold.
#[derive(Clone, Debug, Default)]
pub struct OnlineView {
    /// The name's rule, under its field.
    pub rule: String,
    pub typed: Typed,
}

/// OnlineMenu.uxml, in the menu plate's place.
pub fn draw_online(
    ui: &mut Ui,
    look: &UiLook,
    lang: &Language,
    menu: &OnlineMenu,
    view: &OnlineView,
) -> Vec<OnlineInput> {
    let mut out = Vec::new();
    let width = 460.0;
    let inner_w = width - 2.0 * (PAD_X + BORDER);
    let small = TextStyle::new(look.serif, 15.0, PAPER.fade(0.6));
    let status_style = look
        .menu(19.0)
        .color(if menu.problem { AMBER } else { WORKING });
    let quick_hint = lang.t("Plays with everyone else waiting for one, bots on the empty seats.");
    let measure = |ui: &mut Ui, text: &str, style: &TextStyle| {
        if text.is_empty() {
            0.0
        } else {
            ui.measure(text, style, Some(inner_w)).y
        }
    };
    let rule_h = measure(ui, &view.rule, &small);
    let hint_h = measure(ui, &quick_hint, &small);
    let status_h = measure(ui, &menu.status, &status_style);
    let rejoin = !menu.rejoin.is_empty();
    let title_h = 30.0 * 1.4;
    let inner_h = title_h
        + 12.0
        + CHOICE
        + CHOICE
        + rule_h
        + 14.0
        + MAIN_H
        + 4.0
        + hint_h
        + 10.0
        + MAIN_H
        + 14.0
        + CHOICE
        + 6.0
        + MAIN_H
        + if rejoin { 6.0 + MAIN_H } else { 0.0 }
        + if status_h > 0.0 { 10.0 + status_h } else { 0.0 }
        + 16.0
        + QUIET_H;
    let size = plate_size(Vec2::new(inner_w, inner_h));
    let top = under_the_mark(ui, look, lang, size.y);
    let outer = Rect::new(64.0, top, size.x, size.y);
    let inner = plate(ui, look, outer);
    ui.text(
        Vec2::new(inner.x, inner.y),
        &lang.t("Play online"),
        &look.plate_title(),
    );
    let mut col = Column::new(inner.x, inner.y + title_h + 12.0, inner.w, 0.0);
    // The server typed (OnlineMenu's onlineServer): a LAN's needs no command line.
    let r = choice(ui, look, col.next(CHOICE), &lang.t("Server"), FIELD_W);
    let server = (menu.server.as_str(), "ws://…");
    if let Some(typed) = text_field(ui, look, "online.server", r, server, &view.typed) {
        out.push(OnlineInput::Server(typed));
    }
    let r = choice(ui, look, col.next(CHOICE), &lang.t("Name"), FIELD_W);
    let name = (menu.name.as_str(), lang.t("your name"));
    if let Some(typed) = text_field(ui, look, "online.name", r, (name.0, &name.1), &view.typed) {
        out.push(OnlineInput::Name(typed));
    }
    ui.text_in(col.next(rule_h), &view.rule, &small, VAlign::Top);
    col.next(14.0);
    let (main, plain) = if menu.busy {
        (look.button_off(21.0), look.button_off(21.0))
    } else {
        (look.button_main(), look.button(21.0))
    };
    if ui
        .button(
            "online.quick",
            col.next(MAIN_H),
            &lang.t("Quick game"),
            &main,
        )
        .clicked
    {
        out.push(OnlineInput::Quick);
    }
    col.next(4.0);
    ui.text_in(col.next(hint_h), &quick_hint, &small, VAlign::Top);
    col.next(10.0);
    if ui
        .button(
            "online.create",
            col.next(MAIN_H),
            &lang.t("Create a room"),
            &plain,
        )
        .clicked
    {
        out.push(OnlineInput::Create);
    }
    col.next(14.0);
    let r = choice(ui, look, col.next(CHOICE), &lang.t("Room code"), FIELD_W);
    out.extend(
        code_slots(ui, look, r, menu, &view.typed)
            .into_iter()
            .map(OnlineInput::Code),
    );
    col.next(6.0);
    if ui
        .button("online.join", col.next(MAIN_H), &lang.t("Join"), &plain)
        .clicked
    {
        out.push(OnlineInput::Join);
    }
    if rejoin {
        col.next(6.0);
        let words = format!("{} · {}", lang.t("Rejoin"), menu.rejoin);
        if ui
            .button("online.rejoin", col.next(MAIN_H), &words, &plain)
            .clicked
        {
            out.push(OnlineInput::Rejoin);
        }
    }
    if status_h > 0.0 {
        col.next(10.0);
        ui.text_in(col.next(status_h), &menu.status, &status_style, VAlign::Top);
    }
    col.next(16.0);
    let back = col.next(QUIET_H).columns(2, 6.0)[0];
    if ui
        .button("online.back", back, &lang.t("Back"), &look.button_quiet())
        .clicked
        || ui.input().nav.back
    {
        out.push(OnlineInput::Back);
    }
    out
}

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

fn setting_id(setting: Setting) -> Id {
    Id::new(&format!("settings.{setting:?}"))
}

/// A list's field: as wide as its longest word, in any language, within `room`.
fn list_field_w(ui: &mut Ui, look: &UiLook, shown: &[String], room: f32) -> f32 {
    let words = look.menu(18.0);
    let widest = shown
        .iter()
        .map(|word| ui.measure(word, &words, None).x)
        .fold(0.0, f32::max);
    (widest + SELECTOR_ROOM).clamp(FIELD_W, room.max(FIELD_W))
}

const KEY_W: f32 = 150.0;
const KEY_WORD: f32 = 17.0;
/// Between a key's word and its field's edges, both sides together.
const KEY_ROOM: f32 = 16.0;

/// A page of keys' fields: one width, its longest word's, in what its longest name leaves.
fn key_field_w(ui: &mut Ui, look: &UiLook, lang: &Language, page: &[Control], half: f32) -> f32 {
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
fn key_word_size(ui: &mut Ui, look: &UiLook, said: &str, field: f32) -> f32 {
    let wide = ui.measure(said, &look.button(KEY_WORD).text, None).x;
    KEY_WORD * ((field - KEY_ROOM) / wide.max(1.0)).min(1.0)
}

const NAME_W: f32 = 240.0;

/// A title too long for its column is said smaller, on one line: it wrapped onto the row below.
fn row_name_style(ui: &mut Ui, look: &UiLook, name: &str) -> TextStyle {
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
fn language_apart(controls: &[Control]) -> (&[Control], Option<&Control>) {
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
const SETTINGS_EDGE: f32 = 8.0;

/// Where a settings page stands scrolled (ADR 0220), kept by the caller between frames.
#[derive(Default)]
pub struct PageScroll {
    at: f32,
    page: usize,
    followed: Option<Id>,
}

/// `at` moved the least that shows `top..bottom` in a view `tall` high.
fn into_view(at: f32, (top, bottom): (f32, f32), tall: f32) -> f32 {
    if top < at {
        top
    } else if bottom > at + tall {
        bottom - tall
    } else {
        at
    }
}

fn control_id(control: &Control) -> Option<Id> {
    match control {
        Control::Slider { setting, .. }
        | Control::Toggle { setting, .. }
        | Control::List { setting, .. } => Some(setting_id(*setting)),
        Control::Key { .. } => None,
    }
}

/// The settings plate's heights, found before it is drawn so that it can be centred.
struct SettingsRoom {
    title_h: f32,
    tab_h: f32,
    /// Of its rows, what is shown at once.
    page_h: f32,
    rows_h: f32,
    keys: bool,
    /// The whole plate, its moulding in.
    outer: Vec2,
}

fn settings_room(ui: &mut Ui, look: &UiLook, page: &[Control], foot: bool) -> SettingsRoom {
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
    let mut out = None;
    let mut y = inner.y;
    ui.text(
        Vec2::new(inner.x, y),
        &lang.t("Settings"),
        &look.plate_title(),
    );
    y += title_h + 12.0;

    // .tabs
    ui.rect(
        Rect::new(inner.x, y + tab_h - 1.0, inner.w, 1.0),
        GOLD.fade(0.5),
        0.0,
    );
    let mut x = inner.x;
    let tab_text = TextStyle::new(look.serif, 19.0, PAPER);
    for (at, name) in settings_menu::PAGE_TITLES.iter().enumerate() {
        let words = lang.t(name);
        let w = ui.measure(&words, &tab_text, None).x + 32.0;
        let r = Rect::new(x, y, w, tab_h);
        let resp = ui.interact(Id::new("settings.tab").with(at as u64), r, true);
        let on = at == menu.page;
        let lit = resp.hovered || (resp.focused && ui.show_focus());
        let colour = if lit {
            LIT
        } else if on {
            PAPER
        } else {
            PAPER.fade(0.65)
        };
        ui.text_in(
            r,
            &words,
            &tab_text.color(colour).align(Align::Center),
            VAlign::Middle,
        );
        if on {
            ui.rect(Rect::new(r.x, r.bottom() - 3.0, r.w, 3.0), BOOT, 0.0);
        } else if resp.focused && ui.show_focus() {
            ui.rect(Rect::new(r.x, r.bottom() - 2.0, r.w, 2.0), FOCUS, 0.0);
        }
        if resp.clicked && !on {
            out = Some(SettingsInput::Page(at));
        }
        x += w + 4.0;
    }
    y += tab_h + 14.0;

    let page_top = y;
    if keys {
        let half = (inner.w - 18.0) * 0.5;
        let key_w = key_field_w(ui, look, lang, page, half);
        for (at, control) in page.iter().enumerate() {
            let cx = inner.x + (at % 2) as f32 * (half + 18.0);
            let cy = page_top + (at / 2) as f32 * 36.0;
            control_row(
                ui,
                look,
                (Vec2::new(cx, cy), half, key_w),
                control,
                &mut out,
            );
        }
        let reset = if menu.hears_pad() {
            lang.t("Reset buttons")
        } else {
            lang.t("Reset keys")
        };
        let quiet = look.button_quiet();
        let w = ui.measure(&reset, &quiet.text, None).x + 32.0;
        let r = Rect::new(
            inner.center().x - w * 0.5,
            page_top + page.len().div_ceil(2) as f32 * 36.0 + 12.0,
            w,
            QUIET_H,
        );
        if ui.button("settings.reset_keys", r, &reset, &quiet).clicked {
            out = Some(SettingsInput::ResetKeys);
        }
    } else {
        if scroll.page != menu.page {
            *scroll = PageScroll {
                page: menu.page,
                ..PageScroll::default()
            };
        }
        let most = (rows_h - page_h).max(0.0);
        let scrolls = most > 0.0;
        scroll.at = (scroll.at - wheel * CHOICE).clamp(0.0, most);
        let focus = ui.focused();
        let mut focused = None;
        // A page that scrolls leaves its thumb's width free; the focus's ring shows past a row.
        let row_w = if scrolls { inner.w - 12.0 } else { inner.w };
        if scrolls {
            ui.push_clip(Rect::new(inner.x - 6.0, page_top, inner.w + 12.0, page_h));
        }
        let mut top = 0.0;
        for control in page {
            let at = Vec2::new(inner.x, page_top + top - scroll.at);
            let h = control_row(ui, look, (at, row_w, KEY_W), control, &mut out);
            if focus.is_some() && control_id(control) == focus {
                focused = Some((top, top + h));
            }
            top += h;
        }
        if scrolls {
            ui.pop_clip();
            let track = Rect::new(inner.right() - 4.0, page_top, 4.0, page_h);
            ui.rect(track, FIELD, 2.0);
            let thumb_h = (track.h * page_h / rows_h).max(24.0);
            let ty = track.y + (track.h - thumb_h) * (scroll.at / most);
            ui.rect(Rect::new(track.x, ty, track.w, thumb_h), GOLD, 2.0);
        }
        // The focus reached by the keys or a pad is brought into view, once: the wheel is free after.
        if let Some(row) = focused.filter(|_| scroll.followed != focus) {
            scroll.at = into_view(scroll.at, row, page_h).clamp(0.0, most);
        }
        scroll.followed = focus;
    }
    y = page_top + page_h;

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

/// A row's buttons, each as wide as its words and a like share of the rest.
fn fitted(ui: &mut Ui, look: &UiLook, row: Rect, words: &[String]) -> (ButtonStyle, Vec<Rect>) {
    const GAP: f32 = 6.0;
    /// Logical pixels a word keeps round it.
    const ROOM: f32 = 14.0;
    let count = words.len().max(1) as f32;
    let free = row.w - GAP * (count - 1.0);
    let mut laid = None;
    for size in [18.0, 16.0, 14.0] {
        let style = look.button(size);
        let wide: Vec<f32> = words
            .iter()
            .map(|said| ui.measure(said, &style.text, None).x)
            .collect();
        let spare = (free - wide.iter().sum::<f32>()) / count;
        laid = Some((style, wide, spare));
        if spare >= ROOM {
            break;
        }
    }
    let (style, wide, spare) = laid.expect("a size tried");
    let mut x = row.x;
    let cells = wide
        .iter()
        .map(|w| {
            let cell = Rect::new(x, row.y, w + spare, row.h);
            x += w + spare + GAP;
            cell
        })
        .collect();
    (style, cells)
}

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

/// By its keys (Space, Escape) or its plate's buttons.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReplayPress {
    /// Toggles.
    Pause,
    /// The next of its paces, then its own again.
    Pace,
    /// The next frame kept as a picture, the plate not in it (ADR 0186).
    Photo,
    Leave,
    /// To `tick` of its match, the eyes kept in `seat` (ADR 0199).
    Seek {
        tick: i32,
        seat: i32,
    },
}

/// Ticks Left and Right step a replay by: ten seconds.
pub const REPLAY_STEP: i32 = 10 * sim::ticks::Ticks::RATE;

const REPLAY_ROW: f32 = 64.0;

pub fn replays_focus(rows: usize) -> Id {
    if rows > 0 {
        Id::new("replays.watch").with(0)
    } else {
        Id::new("replays.back")
    }
}

/// Newest first; `scroll` in logical pixels, kept by the caller, follows the focus.
pub fn draw_replays(
    ui: &mut Ui,
    look: &UiLook,
    lang: &Language,
    menu: &ReplaysMenu,
    scroll: &mut f32,
    wheel: f32,
) -> Option<ReplaysChoice> {
    let screen = ui.screen();
    let size = Vec2::new(820.0, 560.0);
    let outer = Rect::new(64.0, screen.h - 48.0 - size.y, size.x, size.y);
    let inner = plate(ui, look, outer);
    let title_h = 30.0 * 1.4;
    ui.text(
        Vec2::new(inner.x, inner.y),
        &lang.t("Replays"),
        &look.plate_title(),
    );
    let list = Rect::new(
        inner.x,
        inner.y + title_h + 12.0,
        inner.w,
        inner.h - title_h - 12.0 - 16.0 - MAIN_H,
    );
    let head = TextStyle::new(look.serif, 17.0, PAPER);
    let sub = TextStyle::new(look.serif, 14.0, PAPER.fade(0.65));
    let mut chosen = None;
    if menu.rows.is_empty() {
        ui.text_in(list, &menu.empty, &sub.size(16.0), VAlign::Top);
    }

    let total = REPLAY_ROW * menu.rows.len() as f32;
    let max_scroll = (total - list.h).max(0.0);
    *scroll = (*scroll - wheel * REPLAY_ROW).clamp(0.0, max_scroll);
    let mut focused = None;
    let (watch_w, delete_w, button_h) = (120.0, 110.0, QUIET_H);
    ui.clip(list, |ui| {
        for (at, row) in menu.rows.iter().enumerate() {
            let y = list.y + at as f32 * REPLAY_ROW - *scroll;
            let r = Rect::new(list.x, y, list.w - 10.0, REPLAY_ROW);
            if at % 2 == 1 {
                ui.rect(r, FIELD.fade(0.35), 2.0);
            }
            let words_w = r.w - watch_w - delete_w - 3.0 * 8.0;
            let head_h = ui.measure("Ag", &head, None).y;
            ui.text_in(
                Rect::new(r.x + 8.0, y + 8.0, words_w, head_h),
                &row.head,
                &head,
                VAlign::Top,
            );
            ui.text_in(
                Rect::new(
                    r.x + 8.0,
                    y + 10.0 + head_h,
                    words_w,
                    REPLAY_ROW - head_h - 12.0,
                ),
                &row.sub,
                &sub,
                VAlign::Top,
            );
            let button_y = y + (REPLAY_ROW - button_h) * 0.5;
            let watch = Rect::new(
                r.right() - delete_w - 8.0 - watch_w,
                button_y,
                watch_w,
                button_h,
            );
            let style = if row.watchable {
                look.button(18.0)
            } else {
                look.button_off(18.0)
            };
            let pressed = ui.button(
                Id::new("replays.watch").with(at as u64),
                watch,
                &lang.t("Watch"),
                &style,
            );
            if pressed.clicked && row.watchable {
                chosen = Some(ReplaysChoice::Watch(at));
            }
            let delete = Rect::new(r.right() - delete_w, button_y, delete_w, button_h);
            let gone = ui.button(
                Id::new("replays.delete").with(at as u64),
                delete,
                &lang.t("Delete"),
                &look.button_quiet(),
            );
            if gone.clicked {
                chosen = Some(ReplaysChoice::Delete(at));
            }
            if pressed.focused || gone.focused {
                focused = Some(at);
            }
        }
    });
    // Scrolled into view from the next frame.
    if let Some(at) = focused {
        let top = at as f32 * REPLAY_ROW;
        if top < *scroll {
            *scroll = top;
        } else if top + REPLAY_ROW > *scroll + list.h {
            *scroll = top + REPLAY_ROW - list.h;
        }
    }
    if max_scroll > 0.0 {
        let track = Rect::new(list.right() - 4.0, list.y, 4.0, list.h);
        ui.rect(track, FIELD, 2.0);
        let thumb_h = (track.h * list.h / total).max(24.0);
        let ty = track.y + (track.h - thumb_h) * (*scroll / max_scroll);
        ui.rect(Rect::new(track.x, ty, track.w, thumb_h), GOLD, 2.0);
    }

    let back = Rect::new(inner.x, inner.bottom() - MAIN_H, inner.w, MAIN_H);
    if ui
        .button("replays.back", back, &lang.t("Back"), &look.button_main())
        .clicked
        || ui.input().nav.back
    {
        chosen = Some(ReplaysChoice::Back);
    }
    chosen
}

/// The Unity game's ReplayPlate.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReplayPlate {
    /// "01:02.3 / 03:10.0".
    pub clock: String,
    pub seat: String,
    /// "" until the end of a match that ended.
    pub result: String,
    pub hints: String,
    pub play: String,
    /// "1×", "2×", "4×".
    pub pace: String,
    /// Shown, and its match's last.
    pub ticks: (i32, i32),
    /// The seat whose eyes it is in, or was before the eye flew free.
    pub eyes: i32,
    /// Left and Right step it: not while they fly a free eye.
    pub stepped: bool,
}

impl ReplayPlate {
    /// `to_list`: Escape goes back to the replays' list, not the menu.
    pub fn of(
        lang: &Language,
        keys: &KeyWords,
        replay: &ReplayFile,
        tick: i32,
        (eyes, free): (i32, bool),
        (paused, pace): (bool, f64),
        to_list: bool,
    ) -> ReplayPlate {
        let last = replay.log.as_ref().map_or(0, |log| log.last_tick() + 1);
        let at_end = tick >= last;
        let watched = replay.choices.as_ref().is_some_and(|c| c.watch);
        let seats = if watched {
            Seats::watching()
        } else {
            Seats::offline()
        };
        let words = Words::new(lang, keys, &seats);
        let seat = if eyes < 0 {
            String::new()
        } else if watched {
            shell::language::capital(&lang.f(
                "through %s's eyes",
                &[words.results_name(eyes, true).into()],
            ))
        } else {
            shell::language::capital(&words.whose_view(eyes))
        };
        let result = if at_end && replay.ended {
            shell::replays::winner(lang, replay.winner, replay.ended, watched)
        } else {
            String::new()
        };
        let hint = |keys: &str, action: &str| format!("{keys} {}", lang.t(action));
        let (pause, leave) = if keys.pad {
            let word = |action| keys.word(action).to_string();
            (word("replay_pause"), word("back"))
        } else {
            (lang.key("Space"), lang.key("Esc"))
        };
        let mut hints = vec![
            hint(&pause, "pause"),
            hint(
                &format!(
                    "{} {}",
                    keys.word("spectate_previous"),
                    keys.word("spectate_next")
                ),
                "seat",
            ),
        ];
        let stepped = eyes >= 0 && !free;
        if stepped {
            hints.push("← → 10 s".to_string());
        }
        hints.push(hint(&leave, if to_list { "back" } else { "menu" }));
        let hints = hints.join(crate::ui_look::SEPARATOR);
        ReplayPlate {
            clock: format!(
                "{} / {}",
                MatchTranscript::clock(tick.min(last)),
                MatchTranscript::clock(last)
            ),
            seat,
            result,
            hints,
            play: if paused || at_end {
                lang.t_in("Play", "replay")
            } else {
                lang.t("Pause")
            },
            pace: format!("{pace}×"),
            ticks: (tick.min(last), last),
            eyes,
            stepped,
        }
    }
}

/// The replay's plate, its timeline's row included.
pub const REPLAY_PLATE_H: f32 = 130.0 + REPLAY_LINE_H;
const REPLAY_LINE_H: f32 = 16.0;

/// The timeline: its match from the left edge to the right, a click anywhere on it a moment.
fn replay_timeline(inner: Rect) -> Rect {
    Rect::new(inner.x, inner.y + QUIET_H + 10.0, inner.w, 4.0)
}

pub fn draw_replay_plate(
    ui: &mut Ui,
    look: &UiLook,
    lang: &Language,
    plate: &ReplayPlate,
) -> Option<ReplayPress> {
    let screen = ui.screen();
    let size = Vec2::new(660.0, REPLAY_PLATE_H);
    let outer = Rect::new(
        (screen.w - size.x) * 0.5,
        screen.h - 20.0 - size.y,
        size.x,
        size.y,
    );
    look.plaque(ui, outer);
    let inner = outer.inset_xy(28.0, 16.0);
    let mut pressed = None;
    let (tick, last) = plate.ticks;
    let line = replay_timeline(inner);
    // Wider than it is drawn: a click just past an end is that end.
    let over = ui.interact(Id::new("replay.timeline"), line.inset_xy(-6.0, -6.0), false);
    let share = if last > 0 {
        (tick as f32 / last as f32).clamp(0.0, 1.0)
    } else {
        0.0
    };
    ui.rect(line, FIELD_BORDER, 2.0);
    ui.rect(Rect::new(line.x, line.y, line.w * share, line.h), GOLD, 2.0);
    let knob = Rect::new(line.x + line.w * share - 5.0, line.y - 3.0, 10.0, 10.0);
    ui.rect(knob, if over.hovered { LIT } else { GOLD }, 5.0);
    if let (true, Some(mouse)) = (over.clicked && last > 0, ui.input().mouse) {
        let share = ((mouse.x - line.x) / line.w).clamp(0.0, 1.0);
        pressed = Some(ReplayPress::Seek {
            tick: (share * last as f32).round() as i32,
            seat: plate.eyes,
        });
    }
    let button_w = 110.0;
    let play = Rect::new(inner.x, inner.y, button_w, QUIET_H);
    if ui
        .button("replay.play", play, &plate.play, &look.button(18.0))
        .clicked
    {
        pressed = Some(ReplayPress::Pause);
    }
    let pace = Rect::new(play.right() + 8.0, inner.y, 56.0, QUIET_H);
    if ui
        .button("replay.pace", pace, &plate.pace, &look.button_quiet())
        .clicked
    {
        pressed = Some(ReplayPress::Pace);
    }
    let back = Rect::new(inner.right() - button_w, inner.y, button_w, QUIET_H);
    if ui
        .button("replay.back", back, &lang.t("Back"), &look.button_quiet())
        .clicked
    {
        pressed = Some(ReplayPress::Leave);
    }
    let photo = Rect::new(back.x - 8.0 - 90.0, inner.y, 90.0, QUIET_H);
    if ui
        .button(
            "replay.photo",
            photo,
            &lang.t("Photo"),
            &look.button_quiet(),
        )
        .clicked
    {
        pressed = Some(ReplayPress::Photo);
    }
    let middle = Rect::new(inner.x, inner.y, inner.w, QUIET_H);
    let clock = TextStyle::new(look.serif_bold, 20.0, PAPER).align(Align::Center);
    ui.text_in(middle, &plate.clock, &clock, VAlign::Middle);
    let line = TextStyle::new(look.serif, 16.0, SAND).align(Align::Center);
    let mut y = inner.y + QUIET_H + 6.0 + REPLAY_LINE_H;
    let said = if plate.result.is_empty() {
        plate.seat.clone()
    } else {
        format!(
            "{}{}{}",
            plate.result,
            crate::ui_look::SEPARATOR,
            plate.seat
        )
    };
    ui.text_in(
        Rect::new(inner.x, y, inner.w, 22.0),
        &said,
        &line,
        VAlign::Top,
    );
    y += 26.0;
    let hints = TextStyle::new(look.serif, 14.0, PAPER.fade(0.65)).align(Align::Center);
    ui.text_in(
        Rect::new(inner.x, y, inner.w, 20.0),
        &plate.hints,
        &hints,
        VAlign::Top,
    );
    pressed
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;
    use std::sync::Arc;

    use drawing::dusk::TimeOfDay;
    use shell::game_settings::GameSettings;
    use shell::main_menu::MenuAction;
    use shell::pause_menu::{self, PauseAction};
    use shell::settings_menu::SettingsAction;
    use shell::{KeyWords, Seats, Words};
    use shoal_ui::{Input, Nav, UiContext};
    use sim::match_choices::MatchChoices;
    use sim::match_rules::MatchRules;

    use super::*;

    const SIZE: [u32; 2] = [1920, 1080];

    fn rules() -> Arc<MatchRules> {
        Arc::new(
            MatchRules::load(&bots::data_root(), MatchRules::DEFAULT_PATH)
                .expect("the match rules"),
        )
    }

    fn main_menu() -> MainMenu {
        MainMenu::new(
            &PathBuf::from(bots::data_root()),
            &rules(),
            &MatchChoices::new(),
            TimeOfDay::Afternoon,
        )
    }

    fn enter() -> Input {
        Input {
            nav: Nav {
                activate: true,
                ..Nav::default()
            },
            ..Input::default()
        }
    }

    fn menu_frame(
        ctx: &mut UiContext,
        look: &UiLook,
        menu: &MainMenu,
        input: Input,
    ) -> Vec<MenuInput> {
        let lang = Language::english();
        let mut ui = ctx.begin(SIZE, 1.0, input);
        let inputs = draw_main_menu(&mut ui, look, &lang, menu, &MenuView::default());
        ui.finish();
        inputs
    }

    /// The inputs of the release's frame.
    fn click(ctx: &mut UiContext, look: &UiLook, menu: &MainMenu, at: Vec2) -> Vec<MenuInput> {
        let over = |down| Input {
            mouse: Some(at),
            mouse_down: down,
            ..Input::default()
        };
        assert!(menu_frame(ctx, look, menu, over(false)).is_empty());
        assert!(menu_frame(ctx, look, menu, over(true)).is_empty());
        menu_frame(ctx, look, menu, over(false))
    }

    fn play_and_quit() -> (Vec2, Vec2) {
        let inner_x = 64.0 + BORDER + PAD_X;
        let inner_w = MENU_W - 2.0 * (PAD_X + BORDER);
        let bottom = SIZE[1] as f32 - 64.0 - BORDER - PAD_Y;
        let quiet_y = bottom - QUIET_H * 0.5;
        let play_y = bottom - QUIET_H - 16.0 - QUIET_H - 8.0 - MAIN_H * 0.5;
        let quiet_w = (inner_w - 3.0 * 6.0) / 4.0;
        (
            Vec2::new(inner_x + 20.0, play_y),
            Vec2::new(inner_x + 3.0 * (quiet_w + 6.0) + quiet_w * 0.5, quiet_y),
        )
    }

    #[test]
    fn every_tiles_name_is_one_line() {
        let (mut ctx, look) = UiLook::context().expect("fonts");
        let menu = main_menu();
        let mut ui = ctx.begin(SIZE, 1.0, Input::default());
        let fleet_w = tile_w(MENU_W - 2.0 * (PAD_X + BORDER), FLEET_COLUMNS);
        for code in shell::language::codes() {
            let lang = Language::load(code, &PathBuf::from(bots::data_root()));
            let tiers = menu.tiers(&lang);
            let tier_w = tile_w(FIELD_W, tiers.shown.len());
            let ships = menu.ships(&lang);
            let names = ships.shown.iter().map(|n| (n, fleet_w));
            for (name, w) in names.chain(tiers.shown.iter().map(|n| (n, tier_w))) {
                let words = tile_words(&mut ui, &look, name, w);
                let lines = ui.layout(name, &words, Some(w)).lines.len();
                assert_eq!(lines, 1, "{code}: {name:?} on a tile {w} wide");
                assert!(words.size >= TILE_TEXT_MIN, "{code}: {name:?}");
            }
        }
        ui.finish();
    }

    #[test]
    fn enter_on_play_starts_a_match_of_the_menus_choices() {
        let (mut ctx, look) = UiLook::context().expect("fonts");
        let mut menu = main_menu();
        ctx.set_focus(Some(first_focus(Screen::MainMenu)));
        assert!(menu_frame(&mut ctx, &look, &menu, Input::default()).is_empty());
        let inputs = menu_frame(&mut ctx, &look, &menu, enter());
        assert_eq!(inputs, [MenuInput::Play]);
        match menu.input(&rules(), MenuInput::Play) {
            Some(MenuAction::Play(choices)) => {
                assert_eq!(choices.ship, menu.picked_ship());
                assert!(!choices.watch);
            }
            other => panic!("Play gave {other:?}"),
        }
    }

    #[test]
    fn a_click_on_play_or_quit_is_that_press() {
        let (mut ctx, look) = UiLook::context().expect("fonts");
        let mut menu = main_menu();
        let (play, quit) = play_and_quit();
        assert_eq!(click(&mut ctx, &look, &menu, play), [MenuInput::Play]);
        assert_eq!(click(&mut ctx, &look, &menu, quit), [MenuInput::Quit]);
        // The day's sinking, the whole row under Play.
        let daily = Vec2::new(play.x, play.y + MAIN_H * 0.5 + 8.0 + QUIET_H * 0.5);
        assert_eq!(click(&mut ctx, &look, &menu, daily), [MenuInput::Daily]);
        assert!(matches!(
            menu.input(&rules(), MenuInput::Daily),
            Some(MenuAction::PlayDaily)
        ));
        let online = Vec2::new(64.0 + MENU_W - BORDER - PAD_X - 20.0, play.y);
        assert_eq!(click(&mut ctx, &look, &menu, online), [MenuInput::Online]);
        assert!(matches!(
            menu.input(&rules(), MenuInput::Quit),
            Some(MenuAction::Quit)
        ));
    }

    #[test]
    fn nothing_plays_while_her_sinking_is_worked_out() {
        let (mut ctx, look) = UiLook::context().expect("fonts");
        let mut menu = main_menu();
        menu.set_baking(&Language::english(), true);
        let (play, _) = play_and_quit();
        assert!(click(&mut ctx, &look, &menu, play).is_empty());
    }

    fn nav(left: bool, right: bool) -> Input {
        Input {
            nav: Nav {
                left,
                right,
                ..Nav::default()
            },
            ..Input::default()
        }
    }

    #[test]
    fn a_selector_steps_its_list_with_left_and_right() {
        let (mut ctx, look) = UiLook::context().expect("fonts");
        let mut menu = main_menu();
        let counts = menu.seat_list().shown.len();
        assert!(counts > 1, "the ship takes more than one seat count");
        ctx.set_focus(Some(Id::new("menu.seats")));
        menu_frame(&mut ctx, &look, &menu, Input::default());
        let next = (menu.seats + 1) % counts;
        assert_eq!(
            menu_frame(&mut ctx, &look, &menu, nav(false, true)),
            [MenuInput::Seats(next)]
        );
        menu.input(&rules(), MenuInput::Seats(next));
        assert_eq!(menu.seats, next);
        let back = (next + counts - 1) % counts;
        assert_eq!(
            menu_frame(&mut ctx, &look, &menu, nav(true, false)),
            [MenuInput::Seats(back)]
        );
    }

    #[test]
    fn the_whole_fleet_is_shown_and_a_click_picks_a_ship_outright() {
        let (mut ctx, look) = UiLook::context().expect("fonts");
        let mut menu = main_menu();
        let lang = Language::english();
        let ships = menu.ships(&lang).shown;
        assert!(ships.len() > 2, "the fleet has ships to pick");
        // The labels are the frame before last's.
        menu_frame(&mut ctx, &look, &menu, Input::default());
        menu_frame(&mut ctx, &look, &menu, Input::default());
        let labels = ctx.labels();
        let tile = |name: &str| {
            labels
                .iter()
                .find(|l| l.text == name)
                .unwrap_or_else(|| panic!("{name} shown"))
                .clone()
        };
        for name in &ships {
            assert!(tile(name).pressable, "{name} can be pressed");
        }
        // A ship two steps away, picked in one click.
        let far = (menu.ship + 2) % ships.len();
        let at = tile(&ships[far]).rect.center();
        assert_eq!(click(&mut ctx, &look, &menu, at), [MenuInput::Ship(far)]);
        menu.input(&rules(), MenuInput::Ship(far));
        assert_eq!(menu.ship, far);
        // The one picked, clicked again: nothing.
        assert!(click(&mut ctx, &look, &menu, at).is_empty());
    }

    #[test]
    fn the_fleet_is_one_stop_for_the_keys_and_left_and_right_step_it() {
        let (mut ctx, look) = UiLook::context().expect("fonts");
        let mut menu = main_menu();
        let ships = menu.ships(&Language::english()).shown.len();
        ctx.set_focus(Some(Id::new("menu.ship")));
        menu_frame(&mut ctx, &look, &menu, Input::default());
        let next = (menu.ship + 1) % ships;
        assert_eq!(
            menu_frame(&mut ctx, &look, &menu, nav(false, true)),
            [MenuInput::Ship(next)]
        );
        menu.input(&rules(), MenuInput::Ship(next));
        // The focus follows the pick, so left steps back from where it went.
        menu_frame(&mut ctx, &look, &menu, Input::default());
        assert_eq!(ctx.focused(), Some(Id::new("menu.ship")));
        let back = (next + ships - 1) % ships;
        assert_eq!(
            menu_frame(&mut ctx, &look, &menu, nav(true, false)),
            [MenuInput::Ship(back)]
        );
        // Down from the fleet: the seats, past every other ship.
        let down = Input {
            nav: Nav {
                down: true,
                ..Nav::default()
            },
            ..Input::default()
        };
        menu_frame(&mut ctx, &look, &menu, down);
        assert_eq!(ctx.focused(), Some(Id::new("menu.seats")));
    }

    #[test]
    fn a_click_picks_a_bot_tier() {
        let (mut ctx, look) = UiLook::context().expect("fonts");
        let menu = main_menu();
        let tiers = menu.tiers(&Language::english()).shown;
        let other = (menu.tier + 1) % tiers.len();
        menu_frame(&mut ctx, &look, &menu, Input::default());
        menu_frame(&mut ctx, &look, &menu, Input::default());
        let at = ctx
            .labels()
            .into_iter()
            .find(|l| l.text == tiers[other])
            .expect("the tier shown")
            .rect
            .center();
        assert_eq!(click(&mut ctx, &look, &menu, at), [MenuInput::Tier(other)]);
    }

    #[test]
    fn the_rooms_match_is_the_hosts_to_change_and_the_guests_to_read() {
        use net::room_choices::RoomChoices;
        use net::room_roster::Player;
        use shell::room_screen::{RoomScreen, RoomShown};
        let (mut ctx, look) = UiLook::context().expect("fonts");
        let lang = Language::english();
        let menu = main_menu();
        let mut roster = net::RoomRoster {
            code: "KXRT".into(),
            players: vec![Player::new("Ada", true, false, false)],
            you: 0,
            choices: RoomChoices {
                ship: menu.picked_ship().to_string(),
                bot_tier: "normal".into(),
                seats: 4,
                ..RoomChoices::default()
            },
            ..net::RoomRoster::default()
        };
        let model = |roster: &net::RoomRoster| {
            let shown = RoomShown {
                roster,
                serial: 1,
                note: "",
                just_ended: false,
                beginning: false,
                heard_ms: 0,
                now_ms: 0,
            };
            RoomScreen::new().show(&shown, &lang).0
        };
        let host = model(&roster);
        let frame = |ctx: &mut UiContext, menu: Option<&MainMenu>, input: Input| {
            let mut ui = ctx.begin(SIZE, 1.0, input);
            let chosen = draw_room(&mut ui, &look, &lang, &host, menu);
            ui.finish();
            chosen
        };
        frame(&mut ctx, Some(&menu), Input::default());
        frame(&mut ctx, Some(&menu), Input::default());
        let screen = Rect::new(0.0, 0.0, SIZE[0] as f32, SIZE[1] as f32);
        for label in ctx.labels() {
            assert!(
                screen.contains(label.rect.center()),
                "{:?} off screen",
                label.text
            );
        }
        let tiers = menu.tiers(&lang).shown;
        let other = (menu.tier + 1) % tiers.len();
        let at = ctx
            .labels()
            .into_iter()
            .find(|l| l.text == tiers[other])
            .expect("the tier shown")
            .rect
            .center();
        let over = |down| Input {
            mouse: Some(at),
            mouse_down: down,
            ..Input::default()
        };
        assert!(frame(&mut ctx, Some(&menu), over(false)).is_none());
        assert!(frame(&mut ctx, Some(&menu), over(true)).is_none());
        assert_eq!(
            frame(&mut ctx, Some(&menu), over(false)),
            Some(RoomInput::Choose(MenuInput::Tier(other)))
        );

        roster.you = 1;
        roster.players.push(Player::new("Bea", false, false, false));
        let guest = model(&roster);
        assert!(!guest.choosing);
        for _ in 0..2 {
            let mut ui = ctx.begin(SIZE, 1.0, Input::default());
            draw_room(&mut ui, &look, &lang, &guest, None);
            ui.finish();
        }
        let labels: Vec<String> = ctx.labels().into_iter().map(|l| l.text).collect();
        for (name, value) in &guest.choices {
            assert!(
                labels.contains(name) && labels.contains(value),
                "{name}: {value}"
            );
        }
        assert!(!labels.contains(&tiers[other]), "no fields for a guest");
    }

    #[test]
    fn the_fold_is_an_input() {
        let (mut ctx, look) = UiLook::context().expect("fonts");
        let mut menu = main_menu();
        ctx.set_focus(Some(Id::new("menu.fold")));
        menu_frame(&mut ctx, &look, &menu, Input::default());
        assert_eq!(
            menu_frame(&mut ctx, &look, &menu, enter()),
            [MenuInput::Fold]
        );
        menu.input(&rules(), MenuInput::Fold);
        assert!(menu.custom_open);
    }

    #[test]
    fn the_seed_takes_what_is_typed_while_it_has_the_focus() {
        let (mut ctx, look) = UiLook::context().expect("fonts");
        let mut menu = main_menu();
        menu.custom_open = true;
        menu.seed = "17".into();
        let lang = Language::english();
        let typed = |text: &str, backspace| MenuView {
            typed: Typed {
                text: text.into(),
                backspace,
            },
            ..MenuView::default()
        };
        let frame = |ctx: &mut UiContext, view: &MenuView| {
            let mut ui = ctx.begin(SIZE, 1.0, Input::default());
            let inputs = draw_main_menu(&mut ui, &look, &lang, &menu, view);
            ui.finish();
            inputs
        };
        assert!(
            frame(&mut ctx, &typed("0", false)).is_empty(),
            "nothing typed in without the focus"
        );
        ctx.set_focus(Some(Id::new("menu.seed")));
        assert_eq!(
            frame(&mut ctx, &typed("01", false)),
            [MenuInput::Seed("1701".into())]
        );
        assert_eq!(
            frame(&mut ctx, &typed("", true)),
            [MenuInput::Seed("1".into())]
        );
    }

    fn pause_frame(ctx: &mut UiContext, look: &UiLook, input: Input) -> Option<PauseChoice> {
        let lang = Language::english();
        let keys = KeyWords::keyboard(&lang);
        let seats = Seats::offline();
        let model = pause_menu::model(&Words::new(&lang, &keys, &seats));
        let mut ui = ctx.begin(SIZE, 1.0, input);
        let choice = draw_pause(&mut ui, look, &lang, &model);
        ui.finish();
        choice
    }

    #[test]
    fn the_pause_resumes_on_enter_or_back_and_goes_down_its_buttons() {
        let (mut ctx, look) = UiLook::context().expect("fonts");
        ctx.set_focus(Some(first_focus(Screen::Pause)));
        assert_eq!(pause_frame(&mut ctx, &look, Input::default()), None);
        let choice = pause_frame(&mut ctx, &look, enter());
        assert_eq!(choice, Some(PauseChoice::Resume));
        assert_eq!(pause_menu::choose(PauseChoice::Resume), PauseAction::Resume);
        let back = Input {
            nav: Nav {
                back: true,
                ..Nav::default()
            },
            ..Input::default()
        };
        assert_eq!(
            pause_frame(&mut ctx, &look, back),
            Some(PauseChoice::Resume)
        );
        // Down to Settings, then Enter.
        let down = Input {
            nav: Nav {
                down: true,
                ..Nav::default()
            },
            ..Input::default()
        };
        assert_eq!(pause_frame(&mut ctx, &look, down), None);
        assert_eq!(
            pause_frame(&mut ctx, &look, enter()),
            Some(PauseChoice::Settings)
        );
        assert_eq!(
            pause_menu::choose(PauseChoice::Settings),
            PauseAction::OpenSettings
        );
    }

    fn settings_frame(
        ctx: &mut UiContext,
        look: &UiLook,
        menu: &SettingsMenu,
        settings: &GameSettings,
        input: Input,
    ) -> Option<SettingsInput> {
        let lang = Language::english();
        let controls = menu.controls(
            &lang,
            settings,
            &|a| a.to_uppercase(),
            &|a| key_title(a).to_string(),
            &|a| a.to_uppercase(),
        );
        let mut ui = ctx.begin(SIZE, 1.0, input);
        let scroll = (&mut PageScroll::default(), 0.0);
        let change = draw_settings(&mut ui, look, &lang, menu, &controls, scroll);
        ui.finish();
        change
    }

    #[test]
    fn the_settings_answer_back_tabs_and_toggles() {
        let (mut ctx, look) = UiLook::context().expect("fonts");
        let mut settings = GameSettings::default();
        let mut menu = SettingsMenu::open(0);
        ctx.set_focus(Some(first_focus(Screen::Settings)));
        assert_eq!(
            settings_frame(&mut ctx, &look, &menu, &settings, Input::default()),
            None
        );
        let back = settings_frame(&mut ctx, &look, &menu, &settings, enter());
        assert_eq!(back, Some(SettingsInput::Back));
        assert_eq!(
            menu.input(&mut settings, SettingsInput::Back),
            Some(SettingsAction::Close)
        );

        ctx.set_focus(Some(Id::new("settings.tab").with(4)));
        settings_frame(&mut ctx, &look, &menu, &settings, Input::default());
        let page = settings_frame(&mut ctx, &look, &menu, &settings, enter());
        assert_eq!(page, Some(SettingsInput::Page(4)));
        menu.input(&mut settings, SettingsInput::Page(4));
        assert_eq!(menu.page, 4);

        ctx.set_focus(Some(setting_id(Setting::Vsync)));
        settings_frame(&mut ctx, &look, &menu, &settings, Input::default());
        let flip = settings_frame(&mut ctx, &look, &menu, &settings, enter());
        assert_eq!(
            flip,
            Some(SettingsInput::Toggle(Setting::Vsync, !settings.vsync))
        );
        let was = settings.vsync;
        menu.input(&mut settings, flip.unwrap());
        assert_eq!(settings.vsync, !was);

        ctx.set_focus(Some(setting_id(Setting::Window)));
        settings_frame(&mut ctx, &look, &menu, &settings, Input::default());
        let right = Input {
            nav: Nav {
                right: true,
                ..Nav::default()
            },
            ..Input::default()
        };
        let window = settings_frame(&mut ctx, &look, &menu, &settings, right);
        assert!(matches!(
            window,
            Some(SettingsInput::List(Setting::Window, _))
        ));
        assert_eq!(
            menu.input(&mut settings, window.unwrap()),
            Some(SettingsAction::Apply { window: true })
        );
    }

    #[test]
    fn a_key_row_pressed_listens_for_its_key() {
        let (mut ctx, look) = UiLook::context().expect("fonts");
        let mut settings = GameSettings::default();
        let mut menu = SettingsMenu::open(2);
        ctx.set_focus(Some(Id::new("settings.key.jump")));
        settings_frame(&mut ctx, &look, &menu, &settings, Input::default());
        let listen = settings_frame(&mut ctx, &look, &menu, &settings, enter());
        assert_eq!(listen, Some(SettingsInput::Listen("jump".into())));
        assert_eq!(
            menu.input(&mut settings, listen.unwrap()),
            Some(SettingsAction::Listen("jump".into()))
        );
        assert_eq!(menu.rebinding.as_deref(), Some("jump"));
    }

    #[test]
    fn every_key_and_button_is_said_whole_in_its_field_beside_its_name_in_every_language() {
        let (mut ctx, look) = UiLook::context().expect("fonts");
        let root = std::path::PathBuf::from(bots::data_root());
        let settings = GameSettings::default();
        let half = (700.0 - 2.0 * (PAD_X + BORDER) - 18.0) * 0.5;
        let mut ui = ctx.begin(SIZE, 1.0, Input::default());
        let mut rows = 0;
        for code in shell::language::codes() {
            let lang = Language::load(code, &root);
            let keys = crate::bindings::KeyBindings::new().words(&lang);
            for family in [
                shoal_app::PadFamily::Xbox,
                shoal_app::PadFamily::PlayStation,
            ] {
                let buttons = crate::pad::PadBindings::default().words(&lang, family);
                for page in [2, 3] {
                    let mut menu = SettingsMenu::open(page);
                    menu.rebinding = Some("jump".into());
                    let controls = menu.controls(
                        &lang,
                        &settings,
                        &|a| keys.both(a).to_string(),
                        &|a| lang.t(key_title(a)),
                        &|a| buttons.both(a).to_string(),
                    );
                    let field = key_field_w(&mut ui, &look, &lang, &controls, half);
                    for control in &controls {
                        let Control::Key {
                            title,
                            said,
                            waiting,
                            ..
                        } = control
                        else {
                            continue;
                        };
                        rows += 1;
                        let size = key_word_size(&mut ui, &look, said, field);
                        let wide = ui.measure(said, &look.button(size).text, None).x;
                        assert!(
                            wide <= field - KEY_ROOM + 0.5,
                            "{code}: {said:?} is {wide} in a field of {field}"
                        );
                        // Only a row's wait or its two ways in are ever said smaller, and never small.
                        let least = match (*waiting, said.contains(" / ")) {
                            (true, _) => 13.0,
                            (false, true) => 14.0,
                            (false, false) => KEY_WORD,
                        };
                        assert!(size >= least, "{code}: {said:?} at {size} in {field}");
                        let named = ui.measure(title, &look.choice_name(), None).x;
                        assert!(
                            named <= half - field - 8.0 + 0.5,
                            "{code}: {title:?} is {named} beside a field of {field}"
                        );
                    }
                }
            }
        }
        assert!(rows > 150, "{rows} rows");
        ui.finish();
    }

    #[test]
    fn every_settings_page_stands_inside_the_smallest_screen_in_every_language() {
        let (mut ctx, look) = UiLook::context().expect("fonts");
        let root = std::path::PathBuf::from(bots::data_root());
        let [wide, tall] = crate::ui_look::ROOM;
        let mut ui = ctx.begin([wide as u32, tall as u32], 1.0, Input::default());
        let mut pages = 0;
        for code in shell::language::codes() {
            let lang = Language::load(code, &root);
            // Each preset says itself in a hint of its own length under its row.
            for quality in 0..drawing::graphics_quality::ROWS.len() as i32 {
                let settings = GameSettings {
                    quality,
                    ..GameSettings::default()
                };
                for page in 0..settings_menu::PAGES.len() {
                    let controls = SettingsMenu::open(page).controls(
                        &lang,
                        &settings,
                        &|_| String::new(),
                        &|_| String::new(),
                        &|_| String::new(),
                    );
                    let (rows, foot) = language_apart(&controls);
                    let room = settings_room(&mut ui, &look, rows, foot.is_some());
                    pages += 1;
                    assert!(
                        room.outer.y <= tall - 2.0 * SETTINGS_EDGE && room.outer.x <= wide,
                        "{code}, preset {quality}, page {page}: {:?} in {wide} by {tall}",
                        room.outer
                    );
                    // The keys' two columns do not scroll: all of them are shown.
                    assert!(
                        !room.keys || room.page_h == room.rows_h,
                        "{code}, page {page}"
                    );
                    assert!(
                        room.page_h >= room.rows_h.min(3.0 * CHOICE),
                        "{code}, page {page}"
                    );
                }
            }
        }
        assert!(pages >= 75, "{pages} pages");
        ui.finish();
    }

    #[test]
    fn a_settings_page_taller_than_the_screen_scrolls_by_the_wheel_and_after_the_focus() {
        let (mut ctx, look) = UiLook::context().expect("fonts");
        let lang = Language::english();
        let settings = GameSettings::default();
        let menu = SettingsMenu::open(1);
        let controls = menu.controls(
            &lang,
            &settings,
            &|_| String::new(),
            &|_| String::new(),
            &|_| String::new(),
        );
        let (rows, foot) = language_apart(&controls);
        // Lower than the smallest screen, as a page with rows to come would be on it.
        const LOW: [u32; 2] = [1280, 560];
        let mut scroll = PageScroll::default();
        let frame = |ctx: &mut UiContext, scroll: &mut PageScroll, wheel: f32| {
            let mut ui = ctx.begin(LOW, 1.0, Input::default());
            let room = settings_room(&mut ui, &look, rows, foot.is_some());
            draw_settings(&mut ui, &look, &lang, &menu, &controls, (scroll, wheel));
            ui.finish();
            room
        };
        let room = frame(&mut ctx, &mut scroll, 0.0);
        let most = room.rows_h - room.page_h;
        assert!(
            most > CHOICE,
            "the page is {} of {}",
            room.page_h,
            room.rows_h
        );
        assert!(
            room.outer.y <= LOW[1] as f32 - 2.0 * SETTINGS_EDGE,
            "{:?}",
            room.outer
        );
        assert_eq!(scroll.at, 0.0);

        frame(&mut ctx, &mut scroll, -1.0);
        assert_eq!(scroll.at, CHOICE, "a notch of the wheel is a row");
        frame(&mut ctx, &mut scroll, -100.0);
        assert_eq!(scroll.at, most, "and it stops at the last row");
        frame(&mut ctx, &mut scroll, 100.0);
        assert_eq!(scroll.at, 0.0);

        // The focus on the last row brings it into view, and the wheel is free again after.
        ctx.set_focus(control_id(rows.last().expect("rows")));
        frame(&mut ctx, &mut scroll, 0.0);
        assert_eq!(scroll.at, most);
        frame(&mut ctx, &mut scroll, 1.0);
        assert_eq!(
            scroll.at,
            most - CHOICE,
            "the focus does not hold the wheel"
        );
        ctx.set_focus(control_id(&rows[0]));
        frame(&mut ctx, &mut scroll, 0.0);
        assert_eq!(scroll.at, 0.0);

        // Another page starts from its top.
        scroll.at = 30.0;
        let other = SettingsMenu::open(4);
        let controls = other.controls(
            &lang,
            &settings,
            &|_| String::new(),
            &|_| String::new(),
            &|_| String::new(),
        );
        let mut ui = ctx.begin(LOW, 1.0, Input::default());
        draw_settings(&mut ui, &look, &lang, &other, &controls, (&mut scroll, 0.0));
        ui.finish();
        assert_eq!((scroll.at, scroll.page), (0.0, 4));
    }

    #[test]
    fn a_scrolled_view_moves_the_least_that_shows_a_row() {
        assert_eq!(into_view(0.0, (0.0, 40.0), 200.0), 0.0);
        assert_eq!(into_view(0.0, (180.0, 220.0), 200.0), 20.0);
        assert_eq!(into_view(120.0, (80.0, 120.0), 200.0), 80.0);
        assert_eq!(into_view(120.0, (160.0, 200.0), 200.0), 120.0);
    }

    #[test]
    fn every_settings_title_is_said_on_one_line_in_its_column_in_every_language() {
        let (mut ctx, look) = UiLook::context().expect("fonts");
        let root = std::path::PathBuf::from(bots::data_root());
        let settings = GameSettings::default();
        let mut ui = ctx.begin(SIZE, 1.0, Input::default());
        let (mut rows, mut smaller) = (0, 0);
        for code in shell::language::codes() {
            let lang = Language::load(code, &root);
            for page in [0, 1, 4] {
                let controls = SettingsMenu::open(page).controls(
                    &lang,
                    &settings,
                    &|_| String::new(),
                    &|_| String::new(),
                    &|_| String::new(),
                );
                for control in &controls {
                    let (Control::Slider { name, .. }
                    | Control::Toggle { name, .. }
                    | Control::List { name, .. }) = control
                    else {
                        continue;
                    };
                    rows += 1;
                    let style = row_name_style(&mut ui, &look, name);
                    let wide = ui.measure(name, &style, None).x;
                    assert!(wide <= NAME_W + 0.5, "{code}: {name:?} is {wide}");
                    assert!(style.size >= 15.0, "{code}: {name:?} at {}", style.size);
                    smaller += usize::from(style.size < look.choice_name().size);
                }
            }
        }
        assert!(rows > 100, "{rows} rows");
        assert!(smaller > 0, "none was too long: the test measures nothing");
        ui.finish();
    }

    #[test]
    fn every_settings_list_holds_its_longest_word_on_one_line_in_every_language() {
        let (mut ctx, look) = UiLook::context().expect("fonts");
        let root = std::path::PathBuf::from(bots::data_root());
        let settings = GameSettings::default();
        let room = 700.0 - 2.0 * (PAD_X + BORDER) - 240.0 - 12.0;
        let mut ui = ctx.begin(SIZE, 1.0, Input::default());
        let mut lists = 0;
        for code in shell::language::codes() {
            let lang = Language::load(code, &root);
            for page in 0..shell::settings_menu::PAGES.len() {
                let menu = SettingsMenu::open(page);
                let said = |a: &str| a.to_string();
                let controls = menu.controls(&lang, &settings, &said, &said, &said);
                for control in &controls {
                    let Control::List { name, shown, .. } = control else {
                        continue;
                    };
                    lists += 1;
                    let field = list_field_w(&mut ui, &look, shown, room);
                    for word in shown {
                        let wide = ui.measure(word, &look.menu(18.0), None).x;
                        assert!(
                            wide <= field - 70.0,
                            "{code}: {name}: {word:?} is {wide} in a field of {field}"
                        );
                    }
                }
            }
        }
        ui.finish();
        assert!(lists >= 5 * 6, "{lists} lists");
    }

    #[test]
    fn a_click_on_the_replays_timeline_asks_for_its_moment() {
        let (mut ctx, look) = UiLook::context().expect("fonts");
        let lang = Language::english();
        let plate = ReplayPlate {
            clock: "00:10.0 / 01:40.0".into(),
            seat: "Through your own eyes".into(),
            result: String::new(),
            hints: String::new(),
            play: "Pause".into(),
            pace: "1×".into(),
            ticks: (300, 3000),
            eyes: 3,
            stepped: true,
        };
        let (w, h) = (SIZE[0] as f32, SIZE[1] as f32);
        let outer = Rect::new(
            (w - 660.0) * 0.5,
            h - 20.0 - REPLAY_PLATE_H,
            660.0,
            REPLAY_PLATE_H,
        );
        let line = replay_timeline(outer.inset_xy(28.0, 16.0));
        let mut click = |x: f32| {
            let at = Vec2::new(x, line.y + 2.0);
            let mut pressed = None;
            for down in [false, true, false] {
                let input = Input {
                    mouse: Some(at),
                    mouse_down: down,
                    ..Input::default()
                };
                let mut ui = ctx.begin(SIZE, 1.0, input);
                pressed = pressed.or(draw_replay_plate(&mut ui, &look, &lang, &plate));
                ui.finish();
            }
            pressed
        };
        let wanted = |tick| Some(ReplayPress::Seek { tick, seat: 3 });
        assert_eq!(click(line.x + line.w * 0.75), wanted(2250));
        assert_eq!(click(line.x - 3.0), wanted(0));
        assert_eq!(click(line.right() + 3.0), wanted(3000));
    }

    #[test]
    fn the_menus_quiet_buttons_hold_their_words_in_every_language() {
        let (mut ctx, look) = UiLook::context().expect("fonts");
        let root = std::path::PathBuf::from(bots::data_root());
        let row = Rect::new(80.0, 800.0, 414.0, 34.0);
        for code in ["en", "fr", "es", "de", "it"] {
            let lang = Language::load(code, &root);
            let said = ["Replays", "Logbook", "Settings", "Credits", "Quit"].map(|w| lang.t(w));
            let mut ui = ctx.begin(SIZE, 1.0, Input::default());
            let (style, cells) = fitted(&mut ui, &look, row, &said);
            for (cell, word) in cells.iter().zip(&said) {
                let wide = ui.measure(word, &style.text, None).x;
                assert!(
                    cell.w >= wide + 12.0,
                    "{code}: {word} in {} of {wide}",
                    cell.w
                );
            }
            ui.finish();
            let last = cells.last().unwrap();
            assert!(
                (last.right() - row.right()).abs() < 0.01,
                "{code}: the row is filled"
            );
            assert!(cells.windows(2).all(|pair| pair[1].x > pair[0].right()));
        }
    }

    #[test]
    fn the_credits_scroll_and_go_back() {
        let (mut ctx, look) = UiLook::context().expect("fonts");
        let lang = Language::english();
        let lines: Vec<(Kind, String)> = (0..80)
            .map(|i| (Kind::Paragraph, format!("Line {i} of the register")))
            .collect();
        let mut scroll = 0.0;
        let down = Input {
            nav: Nav {
                down: true,
                ..Nav::default()
            },
            ..Input::default()
        };
        let mut ui = ctx.begin(SIZE, 1.0, down);
        assert!(!draw_credits(
            &mut ui,
            &look,
            &lang,
            ("Credits", &lines),
            &mut scroll
        ));
        ui.finish();
        assert!(scroll > 0.0);
        let back = Input {
            nav: Nav {
                back: true,
                ..Nav::default()
            },
            ..Input::default()
        };
        let mut ui = ctx.begin(SIZE, 1.0, back);
        assert!(draw_credits(
            &mut ui,
            &look,
            &lang,
            ("Credits", &lines),
            &mut scroll
        ));
        ui.finish();
    }

    #[test]
    fn every_key_has_a_title() {
        for action in shell::keys::ACTIONS {
            assert!(!key_title(action).is_empty(), "{action}");
        }
    }
}
