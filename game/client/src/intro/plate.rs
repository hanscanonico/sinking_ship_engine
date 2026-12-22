//! What lies over the film: its black, its bars, its words and how it is skipped.

use super::reel::How;
use crate::ui_look::{UiLook, PAPER, SAND};
use shell::Language;
use shoal_ui::{Align, Color, Rect, TextStyle, Ui, Vec2};

/// Width over height of the picture left between the bars.
const WIDE: f32 = 2.39;
pub const SKIP: &str = "Any key to skip";

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Plate {
    /// 0 to 1.
    pub black: f32,
    pub barred: bool,
    pub lines: Vec<Line>,
    pub hint: f32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    pub words: String,
    pub under: String,
    pub how: How,
    pub shows: f32,
    /// Seconds it has been up.
    pub since: f32,
}

fn faded(style: &TextStyle, shows: f32) -> TextStyle {
    let mut style = *style;
    style.color = style.color.fade(shows);
    if let Some(shadow) = &mut style.shadow {
        shadow.color = shadow.color.fade(shows);
    }
    style
}

pub fn draw(ui: &mut Ui, look: &UiLook, lang: &Language, plate: &Plate) {
    let screen = ui.screen();
    let black = Color::rgb(0, 0, 0);
    if plate.black > 0.0 {
        ui.rect(screen, black.fade(plate.black), 0.0);
    }
    let bar = if plate.barred {
        ((screen.h - screen.w / WIDE) * 0.5).max(0.0)
    } else {
        0.0
    };
    if bar > 0.0 {
        ui.rect(Rect::new(0.0, 0.0, screen.w, bar), black, 0.0);
        let under = Rect::new(0.0, screen.h - bar, screen.w, bar);
        ui.rect(under, black, 0.0);
    }
    for line in &plate.lines {
        match line.how {
            How::Card => card(ui, look, lang, line),
            How::Shout => shout(ui, look, lang, line, bar),
        }
    }
    if plate.hint > 0.0 {
        let style = TextStyle::new(look.sans, 15.0, PAPER.fade(0.55 * plate.hint));
        let words = lang.t(SKIP);
        let size = ui.measure(&words, &style, None);
        // On the lower bar where there is one, so it never lies on the picture.
        let y = screen.h - (bar * 0.5).max(size.y * 0.5 + 18.0) - size.y * 0.5;
        ui.text(Vec2::new(screen.w - size.x - 40.0, y), &words, &style);
    }
}

fn card(ui: &mut Ui, look: &UiLook, lang: &Language, line: &Line) {
    let middle = ui.screen().center();
    let words = TextStyle::new(look.serif, 46.0, PAPER).align(Align::Center);
    let under = TextStyle::new(look.serif_italic, 24.0, SAND).align(Align::Center);
    centred(ui, middle.y - 44.0, &lang.t(&line.words), &words, line);
    if !line.under.is_empty() {
        centred(ui, middle.y + 20.0, &lang.t(&line.under), &under, line);
    }
}

fn shout(ui: &mut Ui, look: &UiLook, lang: &Language, line: &Line, bar: f32) {
    let screen = ui.screen();
    let words = lang.t(&line.words);
    // Comes in a little large and settles, as a voice does.
    let size = 74.0 * (1.0 + 0.10 * (-line.since * 9.0).exp());
    let mut style = TextStyle::new(look.serif_bold, size, PAPER)
        .align(Align::Center)
        .shadow(0.0, 3.0, 12.0, Color::rgba_f(0, 0, 0, 0.8));
    let wide = ui.measure(&words, &style, None).x;
    style.size *= (screen.w * 0.86 / wide.max(1.0)).min(1.0);
    let high = ui.measure(&words, &style, None).y;
    let middle = screen.h - bar - 92.0;
    centred(ui, middle - high * 0.5, &words, &style, line);
}

fn centred(ui: &mut Ui, y: f32, words: &str, style: &TextStyle, line: &Line) {
    let size = ui.measure(words, style, None);
    let x = ui.screen().center().x - size.x * 0.5;
    ui.text(Vec2::new(x, y), words, &faded(style, line.shows));
}
