//! What lies over the film: its black, its bars, its words and how it is skipped.

use super::reel::How;
use crate::splash::TRACK;
use crate::ui_look::{UiLook, GOLD, PAPER, SAND};
use shell::Language;
use shoal_render::sweep_phase;
use shoal_ui::{Align, Color, FontId, Rect, TextStyle, Ui, Vec2};

/// Width over height of the picture left between the bars.
const WIDE: f32 = 2.39;
/// Down the screen, a share of it: the sky of the last shot, clear of its boat and its flower.
const TITLE_AT: f32 = 0.31;
/// In from the picture's lower corner, a share of the screen's height.
const HOUR_IN: f32 = 0.05;
pub const SKIP: &str = "Any key to skip";
pub const LOADING: &str = "Loading";
/// The loader's bar, and how far under the middle it lies: clear of the card's words.
const BAR: Vec2 = Vec2 { x: 220.0, y: 2.0 };
const BAR_UNDER: f32 = 112.0;
/// The share of it lit, the soft width of the light's ends, and in how many bits it is drawn.
const LIT: f32 = 0.3;
const SOFT: f32 = 0.05;
const BITS: usize = 55;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Plate {
    /// 0 to 1.
    pub black: f32,
    pub barred: bool,
    pub lines: Vec<Line>,
    pub hint: f32,
    /// Something is still waited for.
    pub loader: Option<Loader>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Loader {
    pub shows: f32,
    /// Seconds it has swept.
    pub since: f32,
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

/// Of the height of a screen so many times as wide as high, how much a bar at either end takes.
pub fn barred(aspect: f32) -> f32 {
    let filmed_tall = aspect < 1.0;
    if filmed_tall {
        return 0.0;
    }
    ((1.0 - aspect / WIDE) * 0.5).max(0.0)
}

pub fn draw(ui: &mut Ui, look: &UiLook, lang: &Language, plate: &Plate) {
    let screen = ui.screen();
    let black = Color::rgb(0, 0, 0);
    if plate.black > 0.0 {
        ui.rect(screen, black.fade(plate.black), 0.0);
    }
    let bar = if plate.barred {
        barred(screen.w / screen.h) * screen.h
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
            How::Speech => speech(ui, look, lang, line, bar),
            How::Hour => hour(ui, look, lang, line, bar),
            How::Title => title(ui, look, lang, line),
        }
    }
    if let Some(loader) = plate.loader {
        sweep(ui, loader);
        if plate.lines.is_empty() {
            let style = look.menu(18.0).color(PAPER.fade(0.7));
            let y = ui.screen().center().y + BAR_UNDER - 36.0;
            centred(ui, y, &lang.t(LOADING), &style, loader.shows);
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

/// As the splash's: a lit stretch over a dim track.
fn sweep(ui: &mut Ui, loader: Loader) {
    let middle = ui.screen().center();
    let (left, y) = (middle.x - BAR.x * 0.5, middle.y + BAR_UNDER);
    let bit = BAR.x / BITS as f32;
    for index in 0..BITS {
        let lit = lit_at((index as f32 + 0.5) / BITS as f32, loader.since);
        let gold = GOLD.fade((TRACK + (1.0 - TRACK) * lit) * loader.shows);
        let at = left + index as f32 * bit;
        ui.rect(Rect::new(at, y, bit, BAR.y), gold, 0.0);
    }
}

/// 0 to 1, `along` the bar: from wholly off its left end to wholly off its right.
fn lit_at(along: f32, since: f32) -> f32 {
    let smooth = |t: f32| t * t * (3.0 - 2.0 * t);
    let middle = -LIT + (1.0 + 2.0 * LIT) * smooth(sweep_phase(since));
    let off = (along - middle).abs() - LIT * 0.5;
    1.0 - smooth(((off + SOFT) / (2.0 * SOFT)).clamp(0.0, 1.0))
}

/// 0 to 1 from `from` on, quick then slow, `over` seconds.
fn drawn(since: f32, from: f32, over: f32) -> f32 {
    let left = 1.0 - ((since - from) / over).clamp(0.0, 1.0);
    1.0 - left * left * left
}

/// Its letters set `apart`, and going on apart for as long as it is up.
fn set(font: FontId, size: f32, colour: Color, apart: f32, since: f32) -> TextStyle {
    let mut style = TextStyle::new(font, size, colour).align(Align::Left);
    style.letter_spacing = size * apart * (1.0 + 0.035 * since.min(12.0));
    style.shadow(0.0, 2.0, 10.0, Color::rgba_f(4, 6, 10, 0.7))
}

fn card(ui: &mut Ui, look: &UiLook, lang: &Language, line: &Line) {
    let middle = ui.screen().center().y;
    let words = lang.t(&line.words).to_uppercase();
    let place = set(look.serif, 38.0, PAPER, 0.26, line.since);
    centred(ui, middle - 40.0, &words, &place, line.shows);
    if !line.under.is_empty() {
        // Read after the place it is of.
        let shows = line.shows * drawn(line.since, 0.7, 1.2);
        let when = set(look.serif_italic, 23.0, SAND, 0.05, line.since);
        centred(ui, middle + 22.0, &lang.t(&line.under), &when, shows);
    }
}

/// Under the picture, as a film's own subtitles are.
fn speech(ui: &mut Ui, look: &UiLook, lang: &Language, line: &Line, bar: f32) {
    let screen = ui.screen();
    let words = lang.t(&line.words);
    let mut style =
        TextStyle::new(look.sans, 27.0, PAPER).shadow(0.0, 2.0, 6.0, Color::rgba_f(0, 0, 0, 0.9));
    let wide = ui.measure(&words, &style, None);
    style.size *= (screen.w * 0.7 / wide.x.max(1.0)).min(1.0);
    let y = screen.h - (bar * 0.6).max(64.0) - wide.y * 0.5;
    centred(ui, y, &words, &style, line.shows);
}

fn hour(ui: &mut Ui, look: &UiLook, lang: &Language, line: &Line, bar: f32) {
    let screen = ui.screen();
    let words = lang.t(&line.words);
    let style = set(look.serif_italic, 30.0, PAPER, 0.06, line.since);
    let high = ui.measure(&words, &style, None).y;
    let at = Vec2::new(
        HOUR_IN * screen.h,
        screen.h - bar - HOUR_IN * screen.h - high,
    );
    lettered(ui, at, &words, &style, 0.9 * line.shows);
}

/// The game's name in plain capitals, each letter coming up in its own time.
fn title(ui: &mut Ui, look: &UiLook, lang: &Language, line: &Line) {
    let screen = ui.screen();
    let (middle, since) = (screen.center(), line.since);
    let words = line.words.to_uppercase();
    let mut name = set(look.serif, 74.0, PAPER, 0.40, since);
    let share = (screen.w * 0.8 / ui.measure(&words, &name, None).x.max(1.0)).min(1.0);
    name.size *= share;
    name.letter_spacing *= share;
    let whole = ui.layout(&words, &name, None);
    let size = whole.size();
    let y = screen.h * TITLE_AT - size.y * 0.5;
    let left = middle.x - size.x * 0.5;
    for (index, letter) in whole.glyphs.iter().enumerate() {
        let late = (index * 5 % 12) as f32 * 0.075;
        let shows = line.shows * drawn(since, late, 1.9).powi(2);
        let at = Vec2::new(left + letter.x, y);
        lettered(ui, at, &letter.ch.to_string(), &name, shows);
    }
    if !line.under.is_empty() {
        let tag = set(look.serif_italic, 27.0, SAND, 0.03, since);
        let shows = line.shows * drawn(since, 1.6, 1.4);
        centred(ui, y + size.y + 22.0, &lang.t(&line.under), &tag, shows);
    }
}

fn lettered(ui: &mut Ui, at: Vec2, words: &str, style: &TextStyle, shows: f32) {
    if shows <= 0.0 {
        return;
    }
    let mut style = *style;
    style.color = style.color.fade(shows);
    if let Some(shadow) = &mut style.shadow {
        shadow.color = shadow.color.fade(shows);
    }
    ui.text(at, words, &style);
}

fn centred(ui: &mut Ui, y: f32, words: &str, style: &TextStyle, shows: f32) {
    let x = ui.screen().center().x - ui.measure(words, style, None).x * 0.5;
    lettered(ui, Vec2::new(x, y), words, style, shows);
}

#[cfg(test)]
mod tests {
    use super::*;
    use shoal_ui::Input;

    #[test]
    fn a_screen_as_wide_as_the_film_or_a_tall_one_has_no_bars() {
        assert_eq!([WIDE, 3.2, 9.0 / 16.0].map(barred), [0.0; 3]);
        assert!((barred(16.0 / 9.0) - 0.128).abs() < 1e-3);
    }

    #[test]
    fn a_loader_sweeps_from_off_its_left_end_to_off_its_right() {
        let lit = |since: f32| {
            let along = (0..=100).map(|i| lit_at(i as f32 / 100.0, since));
            let along: Vec<f32> = along.collect();
            let sum: f32 = along.iter().sum();
            let middle = along.iter().enumerate().map(|(i, k)| i as f32 * k);
            (sum, middle.sum::<f32>() / sum.max(1e-6))
        };
        assert_eq!(lit(0.0).0, 0.0);
        let (some, before) = lit(0.5);
        let (as_much, after) = lit(0.9);
        assert!((25.0..35.0).contains(&some) && (some - as_much).abs() < 2.0);
        assert!(before < 50.0 && after > 50.0, "{before} {after}");
    }

    #[test]
    fn the_names_words_are_parted_where_they_end_and_stand_in_the_middle() {
        let (mut ctx, look) = UiLook::context().expect("the fonts");
        let name = Line {
            words: "Last One Dry".into(),
            under: String::new(),
            how: How::Title,
            shows: 1.0,
            since: 9.0,
        };
        let mut ui = ctx.begin([1920, 1080], 1.0, Input::default());
        title(&mut ui, &look, &Language::english(), &name);
        ui.finish();
        // A frame's labels are read off the next.
        ctx.begin([1920, 1080], 1.0, Input::default()).finish();
        let letters = ctx.labels();
        let read: String = letters.iter().map(|letter| letter.text.as_str()).collect();
        assert_eq!(read, "LASTONEDRY");
        let mut parted = String::new();
        for pair in letters.windows(2) {
            parted += &pair[0].text;
            let gap = pair[1].rect.x - pair[0].rect.right();
            if gap > 45.0 {
                parted.push(' ');
            }
            assert!(gap > 20.0, "{} on {}: {gap}", pair[0].text, pair[1].text);
        }
        assert_eq!(parted, "LAST ONE DR");
        let (first, last) = (&letters[0].rect, &letters[9].rect);
        assert!((first.x + last.right() - 1920.0).abs() < 1.0);
    }
}
