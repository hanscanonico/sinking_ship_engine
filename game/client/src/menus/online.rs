//! The Online screen: a quick game, a room made or joined.

use super::parts::{choice, text_field, Typed, BORDER, CHOICE, FIELD_W, MAIN_H, PAD_X, QUIET_H};
use super::wordmark::plate_under_the_mark;
use crate::ui_look::{UiLook, AMBER, FIELD_BORDER, FOCUS, GOLD, LIT, PAPER, WORKING};
use shell::online_menu::{CodeEdit, OnlineInput, OnlineMenu};
use shell::Language;
use shoal_ui::{Align, Color, Column, Id, Rect, TextStyle, Ui, VAlign, Vec2};

fn slot_id(at: usize) -> Id {
    Id::new(&format!("online.slot{at}"))
}

/// `.code-slot-up`.
const TAKEN_UP: Color = Color::rgb(97, 63, 37);
const JOIN: &str = "online.join";

/// The Unity game's CodePicker: a slot pressed is taken up, and up and down then turn its letter.
fn code_slots(
    ui: &mut Ui,
    look: &UiLook,
    rect: Rect,
    menu: &OnlineMenu,
    typed: &Typed,
) -> Vec<CodeEdit> {
    let mut edits = Vec::new();
    let mut focused = None;
    let cells = rect.columns(menu.slots.count(), 6.0);
    for (at, cell) in cells.into_iter().enumerate() {
        let r = ui.interact(slot_id(at), cell, true);
        if r.focused {
            focused = Some(at);
        }
        if r.clicked {
            edits.push(CodeEdit::TakeUp(at));
        }
        let field = cell.inset_xy(0.0, 2.0);
        let taken_up = r.focused && menu.taken_up && menu.slot == at;
        let (border, ink) = if taken_up {
            (LIT, LIT)
        } else if r.focused {
            (FOCUS, PAPER)
        } else if r.hovered {
            (GOLD, PAPER)
        } else {
            (FIELD_BORDER, PAPER)
        };
        look.field(ui, field, border);
        if taken_up {
            ui.panel(field.inset(1.0), TAKEN_UP, LIT, 2.0, 4.0);
        }
        let letter = menu.slots.get(at).map(String::from).unwrap_or_default();
        let words = look.menu(22.0).color(ink).align(Align::Center);
        ui.text_in(cell, &letter, &words, VAlign::Middle);
    }
    let Some(at) = focused else {
        return if menu.taken_up {
            vec![CodeEdit::PutDown]
        } else {
            edits
        };
    };
    if edits.is_empty() && menu.slot != at {
        edits.push(CodeEdit::Slot(at));
    } else if edits.is_empty() && menu.taken_up {
        let nav = ui.input().nav;
        let moves = [
            (nav.up, CodeEdit::Turn(1)),
            (nav.down, CodeEdit::Turn(-1)),
            (nav.left, CodeEdit::Beside(-1)),
            (nav.right, CodeEdit::Beside(1)),
        ];
        edits.extend(moves.into_iter().filter(|m| m.0).map(|m| m.1));
    }
    if typed.backspace {
        edits.push(CodeEdit::Erase);
    }
    edits.extend(typed.text.chars().map(CodeEdit::Type));
    follow(ui, menu, &edits);
    edits
}

/// The focus goes where the code's edits leave it: on the next slot, past the last on Join.
fn follow(ui: &mut Ui, menu: &OnlineMenu, edits: &[CodeEdit]) {
    if menu.busy {
        return;
    }
    let mut after = menu.clone();
    for edit in edits {
        after.edit(edit.clone());
    }
    let id = if after.slot < after.slots.count() {
        slot_id(after.slot)
    } else {
        Id::new(JOIN)
    };
    if ui.focused() != Some(id) {
        ui.move_focus_to(id);
    }
    if after.taken_up {
        ui.keep_up_and_down(id);
    }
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
    let inner = plate_under_the_mark(ui, look, lang, Vec2::new(inner_w, inner_h));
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
    let join = ui.button(JOIN, col.next(MAIN_H), &lang.t("Join"), &plain);
    if join.clicked {
        out.push(OnlineInput::Join);
    } else if join.focused && view.typed.backspace {
        // A letter typed too many: the last one goes, from where the typing led.
        let edits = [CodeEdit::Slot(menu.slots.count() - 1), CodeEdit::Erase];
        follow(ui, menu, &edits);
        out.extend(edits.map(OnlineInput::Code));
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
    {
        out.push(OnlineInput::Back);
    } else if ui.input().nav.back {
        out.push(if menu.taken_up {
            OnlineInput::Code(CodeEdit::PutDown)
        } else {
            OnlineInput::Back
        });
    }
    out
}
