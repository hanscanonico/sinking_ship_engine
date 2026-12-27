//! What the menus are made of: plates, selectors, fields and a page that scrolls.

use crate::ui_look::{UiLook, FIELD, FIELD_BORDER, FOCUS, GOLD, LIT, PAPER};
use shell::main_menu::Pick;
use shoal_ui::{ButtonStyle, Color, Id, Rect, TextStyle, Ui, VAlign, Vec2};

/// Text typed this frame, for the field with the focus.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Typed {
    pub text: String,
    pub backspace: bool,
}

/// `.screen`'s scrim behind a plate over the world (pause, settings).
pub(super) const SCRIM: Color = Color::rgba(34, 37, 43, 140);

/// `.plate`'s border and padding.
pub(super) const BORDER: f32 = 2.0;
pub(super) const PAD_X: f32 = 28.0;
pub(super) const TILE_TEXT_MIN: f32 = 11.0;
pub(super) const PAD_Y: f32 = 22.0;
/// `.choice`'s least height.
pub(super) const CHOICE: f32 = 40.0;
/// `.field`'s width.
pub(super) const FIELD_W: f32 = 230.0;
/// 21 px words and 9 px padding; a quiet button 18 px and 6 px.
pub(super) const MAIN_H: f32 = 46.0;
pub(super) const QUIET_H: f32 = 36.0;

/// Returns the box inside its border and padding.
pub(super) fn plate(ui: &mut Ui, look: &UiLook, r: Rect) -> Rect {
    look.plaque(ui, r);
    r.inset_xy(PAD_X + BORDER, PAD_Y + BORDER)
}

pub(super) fn plate_size(inner: Vec2) -> Vec2 {
    inner + Vec2::new(2.0 * (PAD_X + BORDER), 2.0 * (PAD_Y + BORDER))
}

fn field_border(focused: bool, hovered: bool) -> Color {
    if focused {
        FOCUS
    } else if hovered {
        GOLD
    } else {
        FIELD_BORDER
    }
}

/// A page's plate, its title drawn: the box inside it, and what is left for its list.
pub(super) fn listing(ui: &mut Ui, look: &UiLook, title: &str) -> (Rect, Rect) {
    let screen = ui.screen();
    let size = Vec2::new(820.0, 560.0);
    let outer = Rect::new(64.0, screen.h - 48.0 - size.y, size.x, size.y);
    let inner = plate(ui, look, outer);
    let title_h = 30.0 * 1.4;
    ui.text(Vec2::new(inner.x, inner.y), title, &look.plate_title());
    let list = Rect::new(
        inner.x,
        inner.y + title_h + 12.0,
        inner.w,
        inner.h - title_h - 12.0 - 16.0 - MAIN_H,
    );
    (inner, list)
}

/// Down the right of `area`, for `total` of height scrolled by `at`; none if it all fits.
pub(super) fn scroll_bar(ui: &mut Ui, area: Rect, total: f32, at: f32) {
    let most = total - area.h;
    if most <= 0.0 {
        return;
    }
    let track = Rect::new(area.right() - 4.0, area.y, 4.0, area.h);
    ui.rect(track, FIELD, 2.0);
    let thumb_h = (track.h * area.h / total).max(24.0);
    let y = track.y + (track.h - thumb_h) * (at / most);
    ui.rect(Rect::new(track.x, y, track.w, thumb_h), GOLD, 2.0);
}

/// Of a selector's width its word cannot use: its edge, its chevrons, a hair for rounding.
pub(super) const SELECTOR_ROOM: f32 = 74.0;

/// The menus' dropdowns: a click on the left chevron steps back, anywhere else forward.
pub(super) fn selector(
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
    let border = field_border(r.focused && ui.show_focus(), r.hovered);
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

/// `style` made small enough for `text` to stand on one line `room` wide.
pub(super) fn one_line(ui: &mut Ui, style: TextStyle, text: &str, room: f32) -> TextStyle {
    let wide = ui.measure(text, &style, None).x;
    if wide > room {
        style.size((style.size * room / wide).floor().max(TILE_TEXT_MIN))
    } else {
        style
    }
}

/// Returns the box for its control, right-aligned, `w` wide.
pub(super) fn choice(ui: &mut Ui, look: &UiLook, row: Rect, name: &str, w: f32) -> Rect {
    ui.text_in(
        Rect::new(row.x, row.y, row.w - w - 8.0, row.h),
        name,
        &look.choice_name(),
        VAlign::Middle,
    );
    Rect::new(row.right() - w, row.y, w, row.h)
}

pub(super) fn pick_selector(
    ui: &mut Ui,
    look: &UiLook,
    id: &str,
    rect: Rect,
    pick: &Pick,
) -> Option<usize> {
    selector(
        ui,
        look,
        Id::new(id),
        rect,
        &pick.shown,
        pick.index.max(0) as usize,
    )
}

/// Returns the text as changed this frame; typing goes in while it has the focus.
pub(super) fn text_field(
    ui: &mut Ui,
    look: &UiLook,
    id: &str,
    rect: Rect,
    (text, placeholder): (&str, &str),
    typed: &Typed,
) -> Option<String> {
    let r = ui.interact(Id::new(id), rect, true);
    let field = rect.inset_xy(0.0, 2.0);
    let border = field_border(r.focused, r.hovered);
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

/// A row's buttons, each as wide as its words and a like share of the rest.
pub(super) fn fitted(
    ui: &mut Ui,
    look: &UiLook,
    row: Rect,
    words: &[String],
) -> (ButtonStyle, Vec<Rect>) {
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
