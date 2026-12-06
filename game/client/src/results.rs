//! The results once the match has ended and the out plate before it, drawn from the
//! shell's models (the Unity game's `MatchResults.uxml` and `MatchResults.uss`). The
//! buttons are answered with a [`ResultsPress`] for [`shell::match_results::ResultsScreen`]
//! to turn into what the game does; nothing here acts on it.

#![allow(dead_code)]

use shell::language::Arg;
use shell::match_results::{OutModel, ResultsModel, ResultsPress, Row};
use shell::Language;
use shoal_ui::{Align, Color, Id, Rect, TextStyle, Ui, VAlign, Vec2};

use crate::ui_look::{UiLook, LOCAL, MUTED};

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
    })
}

/// The id of an out plate button.
pub fn out_button_id(press: ResultsPress) -> Id {
    Id::new(match press {
        ResultsPress::Pause => "out.watch",
        ResultsPress::Again => "out.rematch",
        _ => "out.menu",
    })
}

const SCRIM: Color = Color::rgba(4, 8, 12, 140);
const PLATE: Color = Color::rgba(15, 23, 33, 235);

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
    let cell = TextStyle::new(look.sans, 19.0, Color::WHITE).align(Align::Center);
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

    let title = TextStyle::new(look.sans_bold, 34.0, Color::WHITE).align(Align::Center);
    let fate = TextStyle::new(look.sans, 17.0, Color::WHITE).align(Align::Center);
    let seed = TextStyle::new(look.sans, 15.0, MUTED).align(Align::Center);
    let hint = TextStyle::new(look.sans, 15.0, MUTED).align(Align::Center);
    let session_title = TextStyle::new(look.sans, 16.0, MUTED).align(Align::Center);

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
            "Play again",
            view.ready && !view.baking,
        ),
        (
            ResultsPress::WatchReplay,
            "Watch replay",
            view.ready && view.replay_playable,
        ),
        (ResultsPress::Menu, "Menu", view.ready),
        (ResultsPress::Quit, "Quit", view.ready),
    ]
    .into_iter()
    .filter(|(press, _, _)| *press != ResultsPress::WatchReplay || view.replay_playable)
    .collect();
    let button_text = TextStyle::new(look.sans, 20.0, Color::WHITE);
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
    ui.rect(plate, PLATE, 6.0);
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
        ui.rect(
            Rect::new(x, y, 1.0, session_h),
            Color::rgba_f(150, 162, 176, 0.35),
            0.0,
        );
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
    for ((press, _, enabled), (text, w)) in presses.iter().zip(labels.iter().zip(&button_ws)) {
        let r = Rect::new(x, y, *w, button_h);
        let style = look.results_button(*enabled);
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
/// match goes on", the hint and Watch / Rematch / Menu. Returns the button pressed.
pub fn draw_out_plate(
    ui: &mut Ui,
    look: &UiLook,
    lang: &Language,
    model: &OutModel,
    ready: bool,
    baking: bool,
) -> Option<ResultsPress> {
    let screen = ui.screen();
    let title = TextStyle::new(look.sans_bold, 28.0, Color::WHITE).align(Align::Center);
    let fate = TextStyle::new(look.sans, 17.0, Color::WHITE).align(Align::Center);
    let hint = TextStyle::new(look.sans, 15.0, MUTED).align(Align::Center);
    let button_text = TextStyle::new(look.sans, 20.0, Color::WHITE);
    let goes_on = lang.t("The match goes on");
    let presses = [
        (ResultsPress::Pause, "Watch", ready),
        (ResultsPress::Again, "Rematch", ready && !baking),
        (ResultsPress::Menu, "Menu", ready),
    ];
    let labels: Vec<String> = presses.iter().map(|(_, l, _)| lang.t(l)).collect();
    let ws: Vec<f32> = labels
        .iter()
        .map(|l| ui.measure(l, &button_text, None).x + 44.0)
        .collect();
    let buttons_w: f32 = ws.iter().sum::<f32>() + 16.0 * ws.len() as f32;
    let button_h = ui.measure("Ag", &button_text, None).y + 16.0;
    let title_size = ui.measure(&model.title, &title, Some(900.0));
    let inner_w = title_size.x.max(buttons_w).max(360.0);
    let fate_h = ui.measure(&goes_on, &fate, None).y;
    let hint_h = ui.measure(&model.hint, &hint, Some(inner_w)).y;
    let inner_h = title_size.y + 8.0 + fate_h + 4.0 + 12.0 + hint_h + 16.0 + button_h;
    let plate = Rect::centered(screen.center(), Vec2::new(inner_w + 60.0, inner_h + 40.0));
    ui.rect(plate, PLATE, 6.0);
    let inner = plate.inset_xy(30.0, 20.0);
    let mut y = inner.y;
    ui.text_in(
        Rect::new(inner.x, y, inner.w, title_size.y),
        &model.title,
        &title,
        VAlign::Top,
    );
    y += title_size.y + 8.0;
    ui.text_in(
        Rect::new(inner.x, y, inner.w, fate_h),
        &goes_on,
        &fate,
        VAlign::Top,
    );
    y += fate_h + 4.0 + 12.0;
    ui.text_in(
        Rect::new(inner.x, y, inner.w, hint_h),
        &model.hint,
        &hint,
        VAlign::Top,
    );
    y += hint_h + 16.0;
    let mut pressed = None;
    let mut x = inner.center().x - buttons_w * 0.5 + 8.0;
    for ((press, _, enabled), (text, w)) in presses.iter().zip(labels.iter().zip(&ws)) {
        let r = Rect::new(x, y, *w, button_h);
        if ui
            .button(
                out_button_id(*press),
                r,
                text,
                &look.results_button(*enabled),
            )
            .clicked
            && *enabled
        {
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
            title: "Last one dry".into(),
            headings: ["Place", "Seat", "Time dry", "Shoves landed", "Knock-outs"]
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
