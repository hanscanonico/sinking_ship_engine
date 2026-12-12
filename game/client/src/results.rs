//! The results once the match has ended, the out plate and the win's plate before it, drawn
//! from the shell's models in the menus' look (ADR 0098), their tables in the HUD's sans. The
//! buttons answer a [`ResultsPress`] for [`shell::match_results::ResultsScreen`].

use shell::language::Arg;
use shell::match_results::{OutModel, ResultsModel, ResultsPress, Row, WinModel};
use shell::Language;
use shoal_ui::{Align, ButtonStyle, Color, Id, Rect, TextStyle, Ui, VAlign, Vec2};

use crate::ui_look::{UiLook, GOLD, LOCAL, MUTED, PAPER, PLATE, SAND};

/// How the results' buttons stand this frame (MatchResults.Update's `SetEnabled`).
#[derive(Clone, Debug, Default)]
pub struct ResultsView {
    /// "Seed 1701" ([`seed_line`]).
    pub seed: String,
    /// The press guard has passed ([`shell::match_results::ResultsScreen::ready`]).
    pub ready: bool,
    /// The next match's sinking is being worked out: no Play again.
    pub baking: bool,
    /// A replay of the match can be watched.
    pub replay_playable: bool,
    /// The match was a server's (ADR 0120): Play again is Back to room, Menu leaves the room.
    pub online: bool,
}

/// The seed's line under the fate, in the language.
pub fn seed_line(lang: &Language, seed: u64) -> String {
    lang.f("Seed %d", &[Arg::from(seed as i64)])
}

/// The results' buttons' labels, in the language.
fn label(lang: &Language, english: &str) -> String {
    lang.t(english)
}

/// The id of a results button (for `UiContext::set_focus`).
pub fn button_id(press: ResultsPress) -> Id {
    Id::new(match press {
        ResultsPress::Again => "results.again",
        ResultsPress::WatchReplay => "results.replay",
        ResultsPress::Menu => "results.menu",
        ResultsPress::Quit => "results.quit",
        ResultsPress::Pause => "results.watch",
        ResultsPress::Skip => "results.skip",
        ResultsPress::Continue => "results.continue",
        ResultsPress::Results => "results.results",
    })
}

/// The id of an out plate button.
pub fn out_button_id(press: ResultsPress) -> Id {
    Id::new(match press {
        ResultsPress::Pause => "out.watch",
        ResultsPress::Skip => "out.skip",
        ResultsPress::Again => "out.rematch",
        _ => "out.menu",
    })
}

/// The id of a win's plate button.
pub fn win_button_id(press: ResultsPress) -> Id {
    Id::new(match press {
        ResultsPress::Results => "won.results",
        _ => "won.continue",
    })
}

/// How the out plate stands this frame.
#[derive(Clone, Debug, Default)]
pub struct OutView {
    /// The press guard has passed.
    pub ready: bool,
    /// The next match's sinking is being worked out: no Rematch.
    pub baking: bool,
    /// How far the match has got while it is skipped to its result (ADR 0108), in the
    /// language; none while it plays at its pace.
    pub skipped: Option<String>,
    /// The match is a server's (ADR 0120): no skip, no rematch, and Menu leaves the room.
    pub online: bool,
}

const SCRIM: Color = Color::rgba(4, 8, 12, 140);
/// The plates' gold rim, and their corners' radius: the menus'.
const RIM: f32 = 2.0;
const CORNER: f32 = 4.0;
/// The size of a button's words.
const BUTTON: f32 = 20.0;

/// A button of a plate's row: the menus', the row's first in boot red, one that cannot be
/// pressed now greyed.
fn button_style(look: &UiLook, enabled: bool, first: bool) -> ButtonStyle {
    if !enabled {
        look.button_off(BUTTON)
    } else if first {
        ButtonStyle {
            text: look.button(BUTTON).text,
            ..look.button_main()
        }
    } else {
        look.button(BUTTON)
    }
}

/// A plate's title, her fate's line under it, and its small words (the seed, the hint).
fn title_style(look: &UiLook, size: f32) -> TextStyle {
    TextStyle::new(look.serif_bold, size, PAPER).align(Align::Center)
}

fn fate_style(look: &UiLook) -> TextStyle {
    TextStyle::new(look.serif_italic, 18.0, SAND).align(Align::Center)
}

fn small_style(look: &UiLook, size: f32) -> TextStyle {
    TextStyle::new(look.serif, size, PAPER.fade(0.65)).align(Align::Center)
}

/// A table's column widths: the second the seat's name.
fn widths(columns: usize, cell: f32, name: f32) -> Vec<f32> {
    (0..columns)
        .map(|at| if at == 1 { name } else { cell })
        .collect()
}

/// A table's height: its heading row and a row a seat (`.row` 3 px above and below).
fn table_height(ui: &mut Ui, look: &UiLook, rows: usize) -> f32 {
    let heading = ui
        .measure("Place", &TextStyle::new(look.sans, 16.0, MUTED), None)
        .y;
    let cell = ui
        .measure("1st", &TextStyle::new(look.sans, 19.0, MUTED), None)
        .y;
    heading + 6.0 + rows as f32 * (cell + 6.0)
}

/// A table at its top-left: headings, then its rows, the local one in gold.
fn table(
    ui: &mut Ui,
    look: &UiLook,
    at: Vec2,
    headings: &[String],
    rows: &[Row],
    widths: &[f32],
) -> f32 {
    let heading = TextStyle::new(look.sans, 16.0, MUTED).align(Align::Center);
    let cell = TextStyle::new(look.sans, 19.0, PAPER).align(Align::Center);
    let mut y = at.y;
    let draw_row = |ui: &mut Ui, y: f32, cells: &[String], style: &TextStyle| {
        let h = ui.measure("Ag", style, None).y;
        let mut x = at.x;
        for (text, w) in cells.iter().zip(widths) {
            ui.text_in(Rect::new(x, y + 3.0, *w, h), text, style, VAlign::Top);
            x += w;
        }
        h + 6.0
    };
    y += draw_row(ui, y, headings, &heading);
    for row in rows {
        let style = if row.local { cell.color(LOCAL) } else { cell };
        y += draw_row(ui, y, &row.cells, &style);
    }
    y - at.y
}

/// The results over a scrim: the title, the table and the session's beside it, her fate
/// and the seed, the buttons and the keys' hint (`MatchResults.uxml`). Returns the button
/// pressed this frame, if it may be.
pub fn draw_results(
    ui: &mut Ui,
    look: &UiLook,
    lang: &Language,
    model: &ResultsModel,
    view: &ResultsView,
) -> Option<ResultsPress> {
    let screen = ui.screen();
    ui.rect(screen, SCRIM, 0.0);

    let title = title_style(look, 34.0);
    let fate = fate_style(look);
    let seed = small_style(look, 15.0);
    let hint = small_style(look, 15.0);
    let session_title = small_style(look, 16.0);

    let main_w = widths(model.headings.len(), 150.0, 200.0);
    let main_width: f32 = main_w.iter().sum();
    let session_w = model
        .session
        .as_ref()
        .map(|(_, headings, _)| widths(headings.len(), 80.0, 160.0));
    let session_width: f32 = session_w.as_ref().map_or(0.0, |w| w.iter().sum());
    let tables_width = main_width
        + if session_w.is_some() {
            56.0 + session_width
        } else {
            0.0
        };

    let presses: Vec<(ResultsPress, &str, bool)> = [
        (
            ResultsPress::Again,
            if view.online {
                "Back to room"
            } else {
                "Play again"
            },
            view.ready && !view.baking,
        ),
        (
            ResultsPress::WatchReplay,
            "Watch replay",
            view.ready && view.replay_playable,
        ),
        (
            ResultsPress::Menu,
            if view.online { "Leave room" } else { "Menu" },
            view.ready,
        ),
        (ResultsPress::Quit, "Quit", view.ready),
    ]
    .into_iter()
    .filter(|(press, _, _)| *press != ResultsPress::WatchReplay || view.replay_playable)
    .collect();
    let button_text = look.menu(BUTTON);
    let labels: Vec<String> = presses.iter().map(|(_, l, _)| label(lang, l)).collect();
    let button_ws: Vec<f32> = labels
        .iter()
        .map(|l| ui.measure(l, &button_text, None).x + 44.0)
        .collect();
    let buttons_width: f32 = button_ws.iter().sum::<f32>() + 16.0 * button_ws.len() as f32;
    let button_h = ui.measure("Ag", &button_text, None).y + 16.0;

    let inner_w = tables_width.max(buttons_width).max(420.0);
    let title_h = ui.measure(&model.title, &title, Some(inner_w)).y;
    let rows_h = table_height(ui, look, model.rows.len());
    let session_h = model.session.as_ref().map_or(0.0, |(t, _, rows)| {
        ui.measure(t, &session_title, None).y + 4.0 + table_height(ui, look, rows.len())
    });
    let fate_h = ui.measure(&model.fate, &fate, Some(inner_w)).y;
    let seed_h = if view.seed.is_empty() {
        0.0
    } else {
        ui.measure(&view.seed, &seed, None).y
    };
    let hint_h = ui.measure(&model.hint, &hint, Some(inner_w)).y;
    let inner_h = title_h
        + 18.0
        + rows_h.max(session_h)
        + 14.0
        + fate_h
        + 4.0
        + seed_h
        + 18.0
        + button_h
        + 12.0
        + hint_h;
    let plate = Rect::centered(screen.center(), Vec2::new(inner_w + 72.0, inner_h + 56.0));
    ui.panel(plate, PLATE, GOLD, RIM, CORNER);
    let inner = plate.inset_xy(36.0, 28.0);
    let mut y = inner.y;
    ui.text_in(
        Rect::new(inner.x, y, inner.w, title_h),
        &model.title,
        &title,
        VAlign::Top,
    );
    y += title_h + 18.0;

    let tables_x = inner.center().x - tables_width * 0.5;
    table(
        ui,
        look,
        Vec2::new(tables_x, y),
        &model.headings,
        &model.rows,
        &main_w,
    );
    if let (Some((name, headings, rows)), Some(w)) = (&model.session, &session_w) {
        let x = tables_x + main_width + 28.0;
        ui.rect(Rect::new(x, y, 1.0, session_h), GOLD.fade(0.35), 0.0);
        let x = x + 28.0;
        let lay = ui.text_in(
            Rect::new(x, y, session_width, 30.0),
            name,
            &session_title,
            VAlign::Top,
        );
        table(
            ui,
            look,
            Vec2::new(x, y + lay.height + 4.0),
            headings,
            rows,
            w,
        );
    }
    y += rows_h.max(session_h) + 14.0;
    ui.text_in(
        Rect::new(inner.x, y, inner.w, fate_h),
        &model.fate,
        &fate,
        VAlign::Top,
    );
    y += fate_h + 4.0;
    if !view.seed.is_empty() {
        ui.text_in(
            Rect::new(inner.x, y, inner.w, seed_h),
            &view.seed,
            &seed,
            VAlign::Top,
        );
    }
    y += seed_h + 18.0;

    let mut pressed = None;
    let mut x = inner.center().x - buttons_width * 0.5 + 8.0;
    let row = presses.iter().zip(labels.iter().zip(&button_ws));
    for (at, ((press, _, enabled), (text, w))) in row.enumerate() {
        let r = Rect::new(x, y, *w, button_h);
        let style = button_style(look, *enabled, at == 0);
        if ui.button(button_id(*press), r, text, &style).clicked && *enabled {
            pressed = Some(*press);
        }
        x += w + 16.0;
    }
    y += button_h + 12.0;
    ui.text_in(
        Rect::new(inner.x, y, inner.w, hint_h),
        &model.hint,
        &hint,
        VAlign::Top,
    );
    pressed
}

/// The out plate, centred with no scrim while the match goes on: how the seat went, "The
/// match goes on" (or how far a skip has got), the hint and Keep watching / Skip to result /
/// Rematch / Menu (ADR 0108). Returns the button pressed.
pub fn draw_out_plate(
    ui: &mut Ui,
    look: &UiLook,
    lang: &Language,
    model: &OutModel,
    view: &OutView,
) -> Option<ResultsPress> {
    let ready = view.ready;
    let line = match &view.skipped {
        Some(skipped) => skipped.clone(),
        None => lang.t("The match goes on"),
    };
    let presses: Vec<(ResultsPress, &str, bool)> = if view.online {
        // A server's match is neither skipped nor played again from here.
        vec![
            (ResultsPress::Pause, "Keep watching", ready),
            (ResultsPress::Menu, "Leave room", ready),
        ]
    } else {
        vec![
            (ResultsPress::Pause, "Keep watching", ready),
            (
                ResultsPress::Skip,
                "Skip to result",
                ready && view.skipped.is_none(),
            ),
            (ResultsPress::Again, "Rematch", ready && !view.baking),
            (ResultsPress::Menu, "Menu", ready),
        ]
    };
    let labels: Vec<String> = presses.iter().map(|(_, l, _)| lang.t(l)).collect();
    plate(
        ui,
        look,
        (&model.title, &line, &model.hint),
        &presses,
        &labels,
        out_button_id,
    )
}

/// The win's plate (ADR 0107), as the out plate is drawn: "You won", that nothing from here
/// changes it, the hint and Continue / Results. Returns the button pressed.
pub fn draw_win_plate(
    ui: &mut Ui,
    look: &UiLook,
    lang: &Language,
    model: &WinModel,
    ready: bool,
) -> Option<ResultsPress> {
    let presses = [
        (ResultsPress::Continue, "Continue", ready),
        (ResultsPress::Results, "Results", ready),
    ];
    let labels: Vec<String> = presses.iter().map(|(_, l, _)| lang.t(l)).collect();
    plate(
        ui,
        look,
        (&model.title, &model.line, &model.hint),
        &presses,
        &labels,
        win_button_id,
    )
}

/// A plate over the match with no scrim: its title, its italic line, its hint, then a row of
/// buttons, the first in boot red. Returns the button pressed.
fn plate(
    ui: &mut Ui,
    look: &UiLook,
    (title_text, line, hint_text): (&str, &str, &str),
    presses: &[(ResultsPress, &str, bool)],
    labels: &[String],
    id: fn(ResultsPress) -> Id,
) -> Option<ResultsPress> {
    let screen = ui.screen();
    let title = title_style(look, 28.0);
    let fate = fate_style(look);
    let hint = small_style(look, 15.0);
    let button_text = look.menu(BUTTON);
    let ws: Vec<f32> = labels
        .iter()
        .map(|l| ui.measure(l, &button_text, None).x + 44.0)
        .collect();
    let buttons_w: f32 = ws.iter().sum::<f32>() + 16.0 * ws.len() as f32;
    let button_h = ui.measure("Ag", &button_text, None).y + 16.0;
    let title_size = ui.measure(title_text, &title, Some(900.0));
    let line_w = ui.measure(line, &fate, Some(900.0)).x;
    let inner_w = title_size.x.max(buttons_w).max(line_w).max(360.0);
    let fate_h = ui.measure(line, &fate, Some(inner_w)).y;
    let hint_h = ui.measure(hint_text, &hint, Some(inner_w)).y;
    let inner_h = title_size.y + 8.0 + fate_h + 4.0 + 12.0 + hint_h + 16.0 + button_h;
    let plate = Rect::centered(screen.center(), Vec2::new(inner_w + 60.0, inner_h + 40.0));
    ui.panel(plate, PLATE, GOLD, RIM, CORNER);
    let inner = plate.inset_xy(30.0, 20.0);
    let mut y = inner.y;
    ui.text_in(
        Rect::new(inner.x, y, inner.w, title_size.y),
        title_text,
        &title,
        VAlign::Top,
    );
    y += title_size.y + 8.0;
    ui.text_in(
        Rect::new(inner.x, y, inner.w, fate_h),
        line,
        &fate,
        VAlign::Top,
    );
    y += fate_h + 4.0 + 12.0;
    ui.text_in(
        Rect::new(inner.x, y, inner.w, hint_h),
        hint_text,
        &hint,
        VAlign::Top,
    );
    y += hint_h + 16.0;
    let mut pressed = None;
    let mut x = inner.center().x - buttons_w * 0.5 + 8.0;
    let row = presses.iter().zip(labels.iter().zip(&ws));
    for (at, ((press, _, enabled), (text, w))) in row.enumerate() {
        let r = Rect::new(x, y, *w, button_h);
        let style = button_style(look, *enabled, at == 0);
        if ui.button(id(*press), r, text, &style).clicked && *enabled {
            pressed = Some(*press);
        }
        x += w + 16.0;
    }
    pressed
}

#[cfg(test)]
mod tests {
    use shell::match_results::{ResultsAction, ResultsScreen};
    use shoal_ui::{Input, Nav, UiContext};

    use super::*;

    fn model() -> ResultsModel {
        let row = |place: &str, local| Row {
            cells: vec![
                place.into(),
                "Bot 1".into(),
                "01:00.0".into(),
                "3".into(),
                "1".into(),
            ],
            local,
        };
        ResultsModel {
            title: "Survived 01:30.0 · 1st".into(),
            headings: ["Place", "Seat", "Survived", "Shoves landed", "Knock-outs"]
                .map(String::from)
                .to_vec(),
            rows: vec![row("1st", true), row("2nd", false)],
            fate: "Steamer · sinks · 100% of her sinking played".into(),
            session: None,
            hint: "R or Start — play again   ·   Q — quit".into(),
        }
    }

    fn frame(
        ctx: &mut UiContext,
        look: &UiLook,
        view: &ResultsView,
        input: Input,
    ) -> Option<ResultsPress> {
        let lang = Language::english();
        let mut ui = ctx.begin([1920, 1080], 1.0, input);
        let press = draw_results(&mut ui, look, &lang, &model(), view);
        ui.finish();
        press
    }

    #[test]
    fn play_again_is_pressed_only_once_the_guard_has_passed() {
        let (mut ctx, look) = UiLook::context().expect("fonts");
        let enter = Input {
            nav: Nav {
                activate: true,
                ..Nav::default()
            },
            ..Input::default()
        };
        ctx.set_focus(Some(button_id(ResultsPress::Again)));
        let early = ResultsView::default();
        frame(&mut ctx, &look, &early, Input::default());
        assert_eq!(frame(&mut ctx, &look, &early, enter), None);
        let ready = ResultsView {
            ready: true,
            ..ResultsView::default()
        };
        let press = frame(&mut ctx, &look, &ready, enter);
        assert_eq!(press, Some(ResultsPress::Again));
        let mut screen = ResultsScreen::new();
        screen.update(0.0, false, true);
        assert_eq!(
            screen.press(1.0, press.unwrap(), false, false),
            Some(ResultsAction::Again)
        );
        let baking = ResultsView {
            ready: true,
            baking: true,
            ..ResultsView::default()
        };
        assert_eq!(frame(&mut ctx, &look, &baking, enter), None);
    }

    #[test]
    fn the_seed_is_said_in_the_language() {
        assert_eq!(seed_line(&Language::english(), 1701), "Seed 1701");
    }
}
