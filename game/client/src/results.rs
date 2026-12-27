//! The results, the out plate and the win's plate, in the menus' look (ADR 0098).

use shell::language::Arg;
use shell::match_results::{OutModel, ResultsModel, ResultsPress, Row, WinModel};
use shell::Language;
use shoal_ui::{Align, ButtonStyle, Color, Id, Rect, TextStyle, Ui, VAlign, Vec2};

use crate::ui_look::{UiLook, GOLD, LOCAL, MUTED, PAPER, SAND};

/// MatchResults.Update's `SetEnabled`.
#[derive(Clone, Debug, Default)]
pub struct ResultsView {
    pub seed: String,
    /// The press guard has passed ([`shell::match_results::ResultsScreen::ready`]).
    pub ready: bool,
    /// The next match's sinking is being worked out: no Play again.
    pub baking: bool,
    pub replay_playable: bool,
    /// A server's match (ADR 0120): Play again is Back to room, Menu leaves the room.
    pub online: bool,
}

pub fn seed_line(lang: &Language, seed: u64) -> String {
    lang.f("Seed %d", &[Arg::from(seed as i64)])
}

fn label(lang: &Language, english: &str) -> String {
    lang.t(english)
}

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

pub fn out_button_id(press: ResultsPress) -> Id {
    Id::new(match press {
        ResultsPress::Pause => "out.watch",
        ResultsPress::Skip => "out.skip",
        ResultsPress::Again => "out.rematch",
        _ => "out.menu",
    })
}

pub fn win_button_id(press: ResultsPress) -> Id {
    Id::new(match press {
        ResultsPress::Results => "won.results",
        _ => "won.continue",
    })
}

#[derive(Clone, Debug, Default)]
pub struct OutView {
    pub ready: bool,
    /// The next match's sinking is being worked out: no Rematch.
    pub baking: bool,
    /// How far a skip to the result has got (ADR 0108); none while it plays at its pace.
    pub skipped: Option<String>,
    /// A server's match (ADR 0120): no skip, no rematch, and Menu leaves the room.
    pub online: bool,
}

const SCRIM: Color = Color::rgba(4, 8, 12, 140);
const BUTTON: f32 = 20.0;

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

fn title_style(look: &UiLook, size: f32) -> TextStyle {
    TextStyle::new(look.serif_bold, size, PAPER).align(Align::Center)
}

fn fate_style(look: &UiLook) -> TextStyle {
    TextStyle::new(look.serif_italic, 18.0, SAND).align(Align::Center)
}

fn small_style(look: &UiLook, size: f32) -> TextStyle {
    TextStyle::new(look.serif, size, PAPER.fade(0.65)).align(Align::Center)
}

/// The second column is the seat's name.
fn widths(columns: usize, cell: f32, name: f32) -> Vec<f32> {
    (0..columns)
        .map(|at| if at == 1 { name } else { cell })
        .collect()
}

/// `.row` has 3 px above and below.
fn table_height(ui: &mut Ui, look: &UiLook, rows: usize) -> f32 {
    let heading = ui
        .measure("Place", &TextStyle::new(look.sans, 16.0, MUTED), None)
        .y;
    let cell = ui
        .measure("1st", &TextStyle::new(look.sans, 19.0, MUTED), None)
        .y;
    heading + 6.0 + rows as f32 * (cell + 6.0)
}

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

/// `MatchResults.uxml`.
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

    let presses = offered(view);
    let button_text = look.menu(BUTTON);
    let labels: Vec<String> = presses.iter().map(|(_, l, _)| label(lang, l)).collect();
    let buttons = Buttons::measured(ui, &button_text, &labels);

    let inner_w = tables_width.max(buttons.width).max(420.0);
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
        + buttons.high
        + 12.0
        + hint_h;
    let plate = Rect::centered(screen.center(), Vec2::new(inner_w + 72.0, inner_h + 56.0));
    look.plaque(ui, plate);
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

    let pressed = buttons.drawn(ui, look, &presses, (inner.center().x, y), button_id);
    y += buttons.high + 12.0;
    ui.text_in(
        Rect::new(inner.x, y, inner.w, hint_h),
        &model.hint,
        &hint,
        VAlign::Top,
    );
    pressed
}

/// Its buttons in their order, and whether each may be pressed yet.
fn offered(view: &ResultsView) -> Vec<(ResultsPress, &'static str, bool)> {
    [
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
    .collect()
}

/// A plate's buttons, side by side.
struct Buttons<'l> {
    labels: &'l [String],
    widths: Vec<f32>,
    width: f32,
    high: f32,
}

impl Buttons<'_> {
    fn measured<'l>(ui: &mut Ui, text: &TextStyle, labels: &'l [String]) -> Buttons<'l> {
        let widths: Vec<f32> = labels
            .iter()
            .map(|label| ui.measure(label, text, None).x + 44.0)
            .collect();
        Buttons {
            labels,
            width: widths.iter().sum::<f32>() + 16.0 * widths.len() as f32,
            high: ui.measure("Ag", text, None).y + 16.0,
            widths,
        }
    }

    /// The one pressed, if any.
    fn drawn(
        &self,
        ui: &mut Ui,
        look: &UiLook,
        presses: &[(ResultsPress, &str, bool)],
        (middle, y): (f32, f32),
        id: fn(ResultsPress) -> Id,
    ) -> Option<ResultsPress> {
        let mut pressed = None;
        let mut x = middle - self.width * 0.5 + 8.0;
        let row = presses.iter().zip(self.labels.iter().zip(&self.widths));
        for (at, ((press, _, enabled), (text, w))) in row.enumerate() {
            let r = Rect::new(x, y, *w, self.high);
            let style = button_style(look, *enabled, at == 0);
            if ui.button(id(*press), r, text, &style).clicked && *enabled {
                pressed = Some(*press);
            }
            x += w + 16.0;
        }
        pressed
    }
}

/// While the match goes on (ADR 0108).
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

/// ADR 0107.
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
    let buttons = Buttons::measured(ui, &button_text, labels);
    let title_size = ui.measure(title_text, &title, Some(900.0));
    let line_w = ui.measure(line, &fate, Some(900.0)).x;
    let inner_w = title_size.x.max(buttons.width).max(line_w).max(360.0);
    let fate_h = ui.measure(line, &fate, Some(inner_w)).y;
    let hint_h = ui.measure(hint_text, &hint, Some(inner_w)).y;
    let inner_h = title_size.y + 8.0 + fate_h + 4.0 + 12.0 + hint_h + 16.0 + buttons.high;
    let plate = Rect::centered(screen.center(), Vec2::new(inner_w + 60.0, inner_h + 40.0));
    look.plaque(ui, plate);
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
    buttons.drawn(ui, look, presses, (inner.center().x, y), id)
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
        let mut screen = ResultsScreen::default();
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
