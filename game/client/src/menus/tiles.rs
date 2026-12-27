//! The rows of tiles and the fleet's cards a match is chosen by.

use super::parts::one_line;
use crate::ui_look::{UiLook, BOOT, FIELD, FIELD_BORDER, FOCUS, GOLD, LIT, PAPER};
use shell::main_menu::{MainMenu, Pick};
use shell::Language;
use shoal_ui::{Align, Color, Id, Rect, TextStyle, Ui, VAlign, Vec2};

const TILE_H: f32 = 34.0;
const TILE_GAP: f32 = 6.0;
const TILE_TEXT: f32 = 17.0;
pub(super) const TILE_TEXT_MIN: f32 = 11.0;
const TILE_PAD: f32 = 8.0;
pub(super) const FLEET_COLUMNS: usize = 4;
const CARD_H: f32 = 68.0;
/// Under her name, at her card's foot.
const CARD_NAME_H: f32 = 24.0;

pub(super) fn fleet_h(ships: usize) -> f32 {
    let rows = ships.div_ceil(FLEET_COLUMNS).max(1) as f32;
    rows * CARD_H + (rows - 1.0) * TILE_GAP
}

pub(super) fn tile_w(w: f32, columns: usize) -> f32 {
    let columns = columns.max(1);
    (w - (columns - 1) as f32 * TILE_GAP) / columns as f32
}

/// One line always: a name wider than its tile ("Trois-mâts barque") is set smaller.
pub(super) fn tile_words(ui: &mut Ui, look: &UiLook, name: &str, w: f32) -> TextStyle {
    let words = look.menu(TILE_TEXT).align(Align::Center);
    one_line(ui, words, name, w - 2.0 * TILE_PAD)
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

pub(super) fn fleet(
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

pub(super) fn tile_row(
    ui: &mut Ui,
    look: &UiLook,
    id: &str,
    row: Rect,
    pick: &Pick,
) -> Option<usize> {
    let n = pick.shown.len();
    let row = Rect::new(row.x, row.center().y - TILE_H * 0.5, row.w, TILE_H);
    let places: Vec<Rect> = (0..n).map(|at| tile_at(row, at, n, n, TILE_H)).collect();
    tiles(ui, id, &places, pick, |ui, _, name, tile| {
        draw_tile(ui, look, name, tile);
    })
}
