//! The match's HUD on `shoal_ui`, pure: the shell's models in, quads out.
//! ```text
//! // Once: let (mut ctx, look) = ui_look::UiLook::context()?;
//! //       let mut gpu = shoal_ui::UiRenderer::new(&renderer.ctx.device, renderer.output_format());
//! let size = [width_px, height_px];
//! let scale = ui_look::ui_scale(size);
//! // The pointer in logical pixels (physical / scale); Nav from the keys and the pad.
//! let mut ui = ctx.begin(size, scale, shoal_ui::Input { mouse, mouse_down, nav });
//!
//! // In a match, while MatchHud::shown(&snapshot, &view): the model of the tick shown
//! // (MatchHud::model, once a tick), the feed aged every frame (feed.tick(dt)).
//! hud::draw_hud(&mut ui, &look, &hud_model, None);
//! hud::draw_feed(&mut ui, &look, feed.lines());
//! hud::draw_prompt(&mut ui, &look, &prompt);      // Words::grab / Words::climb, or ""
//! if settings.show_fps { hud::draw_fps(&mut ui, &look, fps); }
//!
//! // Over it, at most one screen; each gives back the press for the shell to act on.
//! if screen.out_up() {          // ResultsScreen
//!     if let Some(p) = results::draw_out_plate(&mut ui, &look, &lang, &out_model, screen.ready(now), baking) {
//!         action = screen.press(now, p, replay_playable, baking);
//!     }
//! }
//! if screen.shown() {
//!     let view = results::ResultsView { seed: results::seed_line(&lang, seed), ready: screen.ready(now), baking, replay_playable };
//!     if let Some(p) = results::draw_results(&mut ui, &look, &lang, &results_model, &view) { … screen.press(now, p, …) }
//! }
//! if pause_menu::shown(..) && !settings_open {
//!     if let Some(c) = menus::draw_pause(&mut ui, &look, &lang, &pause_menu::model(&words)) { pause_menu::choose(c) … }
//! }
//! if settings_open {
//!     let controls = settings_menu.controls(&lang, &settings, &key_word, &|a| lang.t(menus::key_title(a)), &pad_word);
//!     if let Some(i) = menus::draw_settings(&mut ui, &look, &lang, &settings_menu, &controls, (&mut scroll, wheel)) { settings_menu.input(&mut settings, i) … }
//! }
//!
//! // Out of a match: the main menu (or the credits in its plate's place).
//! for i in menus::draw_main_menu(&mut ui, &look, &lang, &main_menu, &menus::MenuView { version, typed }) {
//!     if let Some(action) = main_menu.input(&rules, i) { … }
//! }
//! if menus::draw_credits(&mut ui, &look, &lang, &credit_lines, &mut credits_scroll) { /* back to the menu */ }
//!
//! let list = ui.finish();
//! renderer.render_with(&items, &cam, &light, |o| gpu.render(o.device, o.queue, o.encoder, o.view, &mut ctx, &list));
//! ```

use drawing::finder_marks::FinderMarks;
use shell::hud_text::Hint;
use shell::knockout_feed::FeedLine;
use shell::match_hud::{self, colours, Badge, HudModel, Readouts, Veil};
use shoal_ui::geom::{linear_to_srgb, srgb_to_linear};
use shoal_ui::{Align, Color, ImageId, Rect, TextStyle, Ui, VAlign, Vec2};
use sim::bonus_kind::BonusKind;
use sound::captions::Side;
use std::sync::Arc;

use crate::ui_art::UiArt;
use crate::ui_look::{color, pack, UiLook, BOOT, GOLD, HUD_INK, HUD_PLATE, KEY_INK, LIT, PAPER};

/// `.hud`'s padding.
const PAD: Vec2 = Vec2::new(32.0, 24.0);
const DIAL: f32 = 84.0;
/// Kept for the readouts at either side of what stands in the middle.
const READOUTS_W: f32 = 340.0;
/// `.feed`.
const FEED_WIDTH: f32 = 420.0;

/// The widest the HUD's corners stand apart, to the screen's height: 21:9 (ADR 0222).
const WIDEST: f32 = 21.0 / 9.0;

fn area(ui: &Ui) -> Rect {
    area_in(ui.screen())
}

/// The HUD's corners: the screen's, or on a wider one than [`WIDEST`] its middle's.
fn area_in(screen: Rect) -> Rect {
    let w = screen.w.min(screen.h * WIDEST);
    Rect::new(screen.x + (screen.w - w) * 0.5, screen.y, w, screen.h).inset_xy(PAD.x, PAD.y)
}

fn faded(style: &TextStyle, k: f32) -> TextStyle {
    let mut s = style.color(style.color.fade(k));
    if let Some(sh) = s.shadow.as_mut() {
        sh.color = sh.color.fade(k);
    }
    if let Some(edge) = s.outline.as_mut() {
        edge.color = edge.color.fade(k);
    }
    s
}

/// How far a ribbon's dark runs on past its words, at the left and the right.
#[derive(Clone, Copy)]
struct Fade(f32, f32);

const EVEN: Fade = Fade(70.0, 70.0);

/// A band whole over `r`, let go past its ends.
fn ribbon(ui: &mut Ui, look: &UiLook, r: Rect, fade: Fade, ink: Color) {
    let Some(art) = look.art else {
        ui.rect(r, ink.fade(0.75), 4.0);
        return;
    };
    // On whole physical pixels, where its three parts meet without a seam.
    let s = ui.scale();
    let whole = |v: f32| (v * s).round() / s;
    let xs = [r.x - fade.0, r.x, r.right(), r.right() + fade.1].map(whole);
    for (k, uv) in [(0, [0.0, 0.5]), (1, [0.5, 0.5]), (2, [0.5, 1.0])] {
        let part = Rect::new(xs[k], whole(r.y), xs[k + 1] - xs[k], whole(r.h));
        if !part.is_empty() {
            ui.image(part, art.ribbon, [uv[0], 0.5, uv[1], 0.5], ink);
        }
    }
}

/// A gold line along the middle of y, let go as a ribbon is.
fn hairline(ui: &mut Ui, look: &UiLook, x: f32, y: f32, w: f32, fade: Fade, ink: Color) {
    let thick = (1.4 * ui.scale()).round().max(1.0) / ui.scale();
    if look.art.is_some() {
        ribbon(ui, look, Rect::new(x, y - thick * 0.5, w, thick), fade, ink);
    }
}

/// A ribbon between two hairlines.
fn bordered(ui: &mut Ui, look: &UiLook, r: Rect, fade: Fade, ink: Color) {
    ribbon(ui, look, r, fade, ink);
    for y in [r.y, r.bottom()] {
        hairline(ui, look, r.x, y, r.w, fade, GOLD.fade(0.9));
    }
}

/// A dark place round `r`, its edges let go: no plate's corners over the sea and the sky.
fn smoke(ui: &mut Ui, look: &UiLook, r: Rect, ink: Color) {
    let Some(art) = look.art else {
        ui.rect(r, ink.fade(0.75), 4.0);
        return;
    };
    let r = r.inset(-34.0);
    let scale = 1.0f32.min(r.w.min(r.h) / 96.0);
    ui.nine_slice(r, art.smoke, [128, 128], [48.0; 4], scale, ink);
}

/// `anchor` is the top of its words' plate, by `align`; a picture before the words if it has one.
#[derive(Clone, Copy)]
struct Worded<'a> {
    style: &'a TextStyle,
    pad: Vec2,
    fade: Fade,
    ink: Color,
    icon: Option<&'a str>,
    lined: bool,
}

fn worded(ui: &mut Ui, look: &UiLook, anchor: Vec2, text: &str, align: Align, w: &Worded) -> Rect {
    let size = ui.measure(text, w.style, None);
    let icon = w.icon.and_then(|name| look.art?.icon(name));
    let side = w.style.size * 1.1;
    let lead = if icon.is_some() { side + 9.0 } else { 0.0 };
    let wide = lead + size.x + w.pad.x * 2.0;
    let x = match align {
        Align::Left => anchor.x,
        Align::Center => anchor.x - wide * 0.5,
        Align::Right => anchor.x - wide,
    };
    let r = Rect::new(x, anchor.y, wide, size.y + w.pad.y * 2.0);
    if w.lined {
        bordered(ui, look, r, w.fade, w.ink);
    } else {
        ribbon(ui, look, r, w.fade, w.ink);
    }
    if let Some(icon) = icon {
        let at = Vec2::new(r.x + w.pad.x + side * 0.5, r.center().y);
        ui.image(
            Rect::centered(at, Vec2::splat(side)),
            icon,
            [0.0, 0.0, 1.0, 1.0],
            PAPER,
        );
    }
    ui.text(r.min() + w.pad + Vec2::new(lead, 0.0), text, w.style);
    r
}

/// Words with an edge of their own, for what is behind them near their own colour.
fn edged(style: TextStyle) -> TextStyle {
    style.outline(1.5, Color::rgba_f(11, 14, 20, 0.9))
}

/// The dark under words, and the words: over the frost's white both are stronger.
#[derive(Clone, Copy)]
struct Behind {
    frosted: bool,
}

impl Behind {
    fn dark(self, share: f32) -> Color {
        HUD_INK.fade(if self.frosted { 0.92 } else { share })
    }

    fn words(self, style: TextStyle) -> TextStyle {
        if self.frosted {
            edged(style)
        } else {
            style
        }
    }
}

/// 18 px under the dials' words.
fn feed_top(ui: &mut Ui, look: &UiLook) -> f32 {
    let style = look.hud(15.0, false);
    let two = ui.measure("Heel\nlow", &style, None).y;
    PAD.y + DIAL + 6.0 + two + 18.0
}

/// All but the feed, prompt and frame rate; without `veils` (no GPU) the veils are drawn as bands.
pub fn draw_hud(
    ui: &mut Ui,
    look: &UiLook,
    model: &HudModel,
    veils: Option<&crate::veil::VeilImages>,
) -> Vec<Rect> {
    let mut boxes = Vec::new();
    let screen = ui.screen();
    let area = area(ui);
    let c = screen.center();

    draw_veil(ui, &model.veil, veils);
    let behind = Behind {
        frosted: model.veil.frost_step > 0,
    };

    // .hud-top
    let mut top_h: f32 = 0.0;
    if !model.seats_left.is_empty() {
        let style = behind.words(look.hud(20.0, true).color(PAPER).tabular());
        let r = worded(
            ui,
            look,
            area.min(),
            &model.seats_left,
            Align::Left,
            &Worded {
                style: &style,
                pad: Vec2::new(8.0, 6.0),
                fade: Fade(40.0, 90.0),
                ink: behind.dark(0.70),
                icon: Some("seats"),
                lined: false,
            },
        );
        hairline(ui, look, r.x, r.bottom(), r.w, Fade(40.0, 90.0), GOLD);
        top_h = top_h.max(r.h);
        boxes.push(r);
    }
    let clock = worded(
        ui,
        look,
        Vec2::new(c.x, area.y),
        &model.clock,
        Align::Center,
        &Worded {
            style: &behind.words(look.hud(27.0, true).color(PAPER).tabular()),
            pad: Vec2::new(10.0, 4.0),
            fade: EVEN,
            ink: behind.dark(0.70),
            icon: None,
            lined: true,
        },
    );
    top_h = top_h.max(clock.h);
    boxes.push(clock);
    if !model.banner.is_empty() {
        let r = worded(
            ui,
            look,
            Vec2::new(c.x, clock.bottom() + 16.0),
            &model.banner,
            Align::Center,
            &Worded {
                style: &look.heading(34.0),
                pad: Vec2::new(16.0, 8.0),
                fade: Fade(160.0, 160.0),
                ink: HUD_INK.fade(0.66),
                icon: None,
                lined: true,
            },
        );
        top_h = top_h.max(r.bottom() - area.y);
        boxes.push(r);
    }
    let dials = draw_dials(ui, look, model, area, behind);
    top_h = top_h.max(dials.h);
    boxes.push(dials);

    // .hud-bottom
    let mut bottom_h = 40.0f32;
    if !model.spectating.is_empty() {
        let (plate, high) = draw_spectating(ui, look, model, area, behind);
        bottom_h = bottom_h.max(high);
        boxes.push(plate);
    }
    if !model.controls.is_empty() {
        let foot = if model.spectating.is_empty() {
            area.bottom()
        } else {
            area.bottom() - bottom_h - 14.0
        };
        let keys = draw_hints(
            ui,
            look,
            &model.hints,
            Vec2::new(c.x, foot),
            area.w - 2.0 * READOUTS_W,
        );
        bottom_h = bottom_h.max(area.bottom() - keys.y);
        boxes.push(keys);
    }

    boxes.extend(draw_middle(ui, look, model, area, top_h, bottom_h));

    // .chips: the first lowest; dark half the blink.
    if !model.blink {
        boxes.extend(draw_chips(ui, look, &model.chips, c));
    }

    if let Some(readouts) = &model.readouts {
        // Under the countdown's numbers there is nothing to aim at yet.
        if model.countdown.is_empty() {
            crosshair(ui, c, readouts.crosshair_lit);
        }
        let mut foot = area;
        if model.over_replay && area.w < crate::menus::REPLAY_PLATE_W + 2.0 * READOUTS_W {
            // A narrow window: over the replay's plate, not under it.
            foot.h -= crate::menus::REPLAY_PLATE_H + 20.0;
        }
        boxes.push(draw_readouts(ui, look, readouts, foot, behind));
    }
    if model.veil.breath < 1.0 {
        boxes.push(draw_breath(ui, look, &model.veil, &model.breath, c));
    }
    boxes
}

/// Who is watched, and how far up the plate reaches.
fn draw_spectating(
    ui: &mut Ui,
    look: &UiLook,
    model: &HudModel,
    area: Rect,
    behind: Behind,
) -> (Rect, f32) {
    let style = behind.words(look.hud(19.0, false).color(PAPER).align(Align::Center));
    // Clear of the readouts at either side.
    let words = pack(ui, &model.spectating, &style, area.w - 2.0 * READOUTS_W);
    let size = ui.measure(&words, &style, None);
    let lift = if model.over_replay {
        crate::menus::REPLAY_PLATE_H + 20.0
    } else {
        0.0
    };
    let plate = Rect::new(
        ui.screen().center().x - size.x * 0.5 - 14.0,
        area.bottom() - lift - size.y - 16.0,
        size.x + 28.0,
        size.y + 16.0,
    );
    bordered(ui, look, plate, EVEN, behind.dark(0.66));
    ui.text_in(plate.inset_xy(14.0, 8.0), &words, &style, VAlign::Top);
    (plate, plate.h + lift)
}

fn draw_chips(ui: &mut Ui, look: &UiLook, chips: &[String], c: Vec2) -> Vec<Rect> {
    let mut boxes = Vec::new();
    let style = look.hud(21.0, true).color(PAPER).letter_spacing(0.6);
    let mut bottom = c.y - 70.0;
    for chip in chips {
        let high = ui.measure(chip, &style, None).y + 14.0;
        let r = worded(
            ui,
            look,
            Vec2::new(c.x, bottom - high),
            chip,
            Align::Center,
            &Worded {
                style: &style,
                pad: Vec2::new(16.0, 7.0),
                fade: EVEN,
                ink: BOOT.fade(0.94),
                icon: None,
                lined: true,
            },
        );
        boxes.push(r);
        bottom = r.y - 10.0;
    }
    boxes
}

/// A row of keys and what each does, its foot's middle at `foot`; on more rows past `most`.
fn draw_hints(ui: &mut Ui, look: &UiLook, hints: &[Hint], foot: Vec2, most: f32) -> Rect {
    const CAP: f32 = 28.0;
    const ROW: f32 = 44.0;
    const APART: f32 = 30.0;
    let action = look.hud(16.0, false).color(PAPER);
    let widths: Vec<f32> = hints
        .iter()
        .map(|hint| {
            let keys: f32 = hint
                .keys
                .split(" / ")
                .map(|key| cap_width(ui, look, key))
                .sum();
            let between = (hint.keys.split(" / ").count() as f32 - 1.0) * 5.0;
            keys + between + 9.0 + ui.measure(&hint.action, &action, None).x
        })
        .collect();
    let mut rows: Vec<(Vec<usize>, f32)> = Vec::new();
    for (at, w) in widths.iter().enumerate() {
        match rows.last_mut() {
            Some((row, wide)) if *wide + APART + w <= most => {
                row.push(at);
                *wide += APART + w;
            }
            _ => rows.push((vec![at], *w)),
        }
    }
    let wide = rows.iter().fold(0.0f32, |most, (_, w)| most.max(*w));
    let high = rows.len() as f32 * ROW;
    let all = Rect::new(foot.x - wide * 0.5, foot.y - high, wide, high);
    ribbon(ui, look, all, EVEN, HUD_INK.fade(0.58));
    let mut y = all.y + (ROW - CAP) * 0.5;
    for (row, row_wide) in rows {
        let mut x = foot.x - row_wide * 0.5;
        for at in row {
            let hint = &hints[at];
            let mut edge = x;
            for key in hint.keys.split(" / ") {
                edge += keycap(ui, look, key, Vec2::new(edge, y), CAP) + 5.0;
            }
            ui.text_in(
                Rect::new(edge + 4.0, y, widths[at], CAP),
                &hint.action,
                &action,
                VAlign::Middle,
            );
            x += widths[at] + APART;
        }
        y += ROW;
    }
    all
}

fn key_style(look: &UiLook) -> TextStyle {
    TextStyle::new(look.sans_bold, 14.0, KEY_INK).align(Align::Center)
}

fn cap_width(ui: &mut Ui, look: &UiLook, key: &str) -> f32 {
    (ui.measure(key, &key_style(look), None).x + 20.0).max(30.0)
}

fn keycap(ui: &mut Ui, look: &UiLook, key: &str, at: Vec2, high: f32) -> f32 {
    let cap = Rect::new(at.x, at.y, cap_width(ui, look, key), high);
    // Its face stands over its skirt, so its middle is a little over the cap's.
    let mut face = Rect::new(cap.x, cap.y, cap.w, cap.h - 3.0);
    match look.art {
        Some(art) => ui.nine_slice(cap, art.keycap, [96, 96], [24.0; 4], 0.34, Color::WHITE),
        None => {
            ui.panel(cap, PAPER, GOLD, 1.0, 4.0);
            face = cap;
        }
    }
    ui.text_in(face, key, &key_style(look), VAlign::Middle);
    cap.w
}

fn draw_dials(ui: &mut Ui, look: &UiLook, model: &HudModel, area: Rect, behind: Behind) -> Rect {
    let dials = &model.dials;
    let ink = if dials.steep {
        color(colours::STEEP)
    } else {
        PAPER
    };
    // Amber on a cloud needs the edge too, frost or none.
    let style = edged(look.hud(15.0, dials.steep).align(Align::Center).color(ink));
    let faces = [
        (&match_hud::PROFILE, dials.trim_deg, &dials.trim_text),
        (&match_hud::SECTION, dials.heel_deg, &dials.heel_text),
    ];
    let lays = faces.map(|(_, _, words)| ui.layout(words, &style, None));
    let wide: f32 = lays.iter().map(|lay| lay.width.max(DIAL)).sum::<f32>() + 18.0;
    let words_h = lays.iter().fold(0.0f32, |most, lay| most.max(lay.height));
    let all = Rect::new(area.right() - wide, area.y, wide, DIAL + 6.0 + words_h);
    if look.art.is_some() {
        let words = Rect::new(all.x, all.bottom() - words_h, all.w, words_h);
        smoke(ui, look, words, behind.dark(0.78));
    }
    let mut right = area.right();
    // The heel's box stands left of the trim's (`MatchHud.uxml`).
    for ((hull, deg, words), lay) in faces.into_iter().zip(lays) {
        let w = lay.width.max(DIAL);
        let bx = Rect::new(right - w, area.y, w, DIAL);
        let face = Rect::centered(bx.center(), Vec2::splat(DIAL));
        match look.art {
            Some(art) => {
                let side = std::ptr::eq(hull, &match_hud::PROFILE);
                let hull = if side { art.profile } else { art.section };
                brass_dial(ui, &art, face, hull, deg, dials.steep);
            }
            None => dial(ui, face, hull, deg, ink),
        }
        let words_box = Rect::new(bx.x, bx.bottom() + 6.0, w, lay.height);
        ui.text_in(words_box, words, &style, VAlign::Top);
        right = bx.x - 18.0;
    }
    all
}

/// `hull` turned over the brass clinometer, under its glass; ringed in amber where feet slip.
fn brass_dial(ui: &mut Ui, art: &UiArt, face: Rect, hull: ImageId, deg: f64, steep: bool) {
    const ALL: [f32; 4] = [0.0, 0.0, 1.0, 1.0];
    let c = face.center();
    // A soft shadow on whatever is behind it.
    let under = Rect::centered(c + Vec2::new(0.0, 3.0), face.size() * 1.34);
    let fit = under.w / 128.0;
    ui.nine_slice(
        under,
        art.smoke,
        [128, 128],
        [48.0; 4],
        fit,
        Color::rgba_f(0, 0, 0, 0.6),
    );
    ui.image(face, art.dial, ALL, Color::WHITE);
    let ink = if steep { color(colours::STEEP) } else { PAPER };
    let turned = (deg as f32).to_radians();
    // Her needle's ends just short of the scale.
    let hull_size = face.size() * 0.78;
    let shade = Color::rgba_f(0, 0, 0, 0.5);
    ui.image_turned(c + Vec2::new(0.7, 1.4), hull_size, turned, hull, shade);
    ui.image_turned(c, hull_size, turned, hull, ink);
    ui.image(face, art.glass, ALL, Color::WHITE);
    if steep {
        // In the bezel's groove, its scale left bare.
        ui.ring(c, face.w * 0.5 * 0.865, 2.2, ink);
    }
}

/// `.hud-middle`: the countdown and the goal, in the middle of what the top and bottom leave.
fn draw_middle(
    ui: &mut Ui,
    look: &UiLook,
    model: &HudModel,
    area: Rect,
    top: f32,
    bottom: f32,
) -> Vec<Rect> {
    let mut boxes = Vec::new();
    let countdown = look.heading(150.0).align(Align::Center);
    let goal = TextStyle {
        font: look.serif_italic,
        ..look.heading(30.0)
    };
    let mut height = 0.0;
    if !model.countdown.is_empty() {
        height += ui.measure(&model.countdown, &countdown, None).y;
    }
    if !model.goal.is_empty() {
        height += 8.0 + ui.measure(&model.goal, &goal, None).y + 20.0;
    }
    let mut y = area.y + top + ((area.h - top - height - bottom) * 0.5).max(0.0);
    if !model.countdown.is_empty() {
        let h = ui.measure(&model.countdown, &countdown, None).y;
        let line = Rect::new(area.x, y, area.w, h);
        let lay = ui.text_in(line, &model.countdown, &countdown, VAlign::Top);
        boxes.push(Rect::new(c_x(area, lay.width), y, lay.width, h));
        y += h + 8.0;
    }
    if !model.goal.is_empty() {
        boxes.push(worded(
            ui,
            look,
            Vec2::new(area.center().x, y),
            &model.goal,
            Align::Center,
            &Worded {
                style: &goal,
                pad: Vec2::new(16.0, 10.0),
                fade: Fade(160.0, 160.0),
                ink: HUD_INK.fade(0.6),
                icon: None,
                lined: true,
            },
        ));
    }
    boxes
}

fn c_x(area: Rect, width: f32) -> f32 {
    area.center().x - width * 0.5
}

const GAUGE: Vec2 = Vec2::new(156.0, 20.0);

/// `.readouts`, bottom-left.
fn draw_readouts(ui: &mut Ui, look: &UiLook, r: &Readouts, area: Rect, behind: Behind) -> Rect {
    let place = behind.words(look.heading(23.0));
    let height = behind.words(look.hud(19.0, true).tabular().color(if r.low {
        Color::rgb(255, 92, 78)
    } else {
        Color::WHITE
    }));
    let name = behind.words(look.hud(16.0, false).color(PAPER.fade(0.8)));
    let place_size = if r.place.is_empty() {
        Vec2::ZERO
    } else {
        ui.measure(&r.place, &place, None)
    };
    let height_size = ui.measure(&r.height, &height, None);
    let names_w = r
        .names
        .iter()
        .fold(0.0f32, |most, n| most.max(ui.measure(n, &name, None).x));
    let icon_w = if look.art.is_some() { 26.0 } else { 0.0 };
    let gauge_x = icon_w + names_w + 14.0;
    let badges = badge_rows(&r.badges);
    let badges_w = badges.iter().fold(0.0f32, |most, row| {
        most.max(row_width(row, BADGE_R, i32::MAX))
    });
    let inner_w = place_size
        .x
        .max(height_size.x)
        .max(gauge_x + GAUGE.x)
        .max(badges_w);
    let mut inner_h = height_size.y + 8.0 + 2.0 * 26.0 + r.spares.max(0) as f32 * 8.0;
    if !r.place.is_empty() {
        inner_h += place_size.y + 13.0;
    }
    if !badges.is_empty() {
        inner_h += 12.0 - BADGES_APART + badges.len() as f32 * (BADGE_R * 2.0 + BADGES_APART);
    }
    let plate = Rect::new(
        area.x,
        area.bottom() - inner_h - 12.0,
        inner_w + 28.0,
        inner_h + 12.0,
    );
    smoke(ui, look, plate, behind.dark(0.72));
    let x = plate.x + 8.0;
    let mut y = plate.y + 6.0;
    if !r.place.is_empty() {
        ui.text(Vec2::new(x, y), &r.place, &place);
        y += place_size.y + 6.0;
        hairline(
            ui,
            look,
            x,
            y,
            inner_w * 0.6,
            Fade(0.0, inner_w * 0.5),
            GOLD,
        );
        y += 7.0;
    }
    ui.text(Vec2::new(x, y), &r.height, &height);
    y += height_size.y + 8.0;
    let stamina_fill = if r.exhausted {
        Color::rgb(226, 62, 48)
    } else {
        Color::rgb(128, 196, 104)
    };
    let warmth_fill = if r.freezing {
        Color::rgb(140, 208, 255)
    } else {
        Color::rgb(244, 166, 74)
    };
    for (icon, label, value, fill) in [
        ("stamina", r.names[0].as_str(), r.stamina, stamina_fill),
        ("warmth", r.names[1].as_str(), r.warmth, warmth_fill),
    ] {
        if let Some(icon) = look.art.and_then(|art| art.icon(icon)) {
            let at = Rect::centered(Vec2::new(x + 9.0, y + 11.0), Vec2::splat(18.0));
            ui.image(at, icon, [0.0, 0.0, 1.0, 1.0], fill);
        }
        let row = Rect::new(x + icon_w, y, names_w + 10.0, 22.0);
        ui.text_in(row, label, &name, VAlign::Middle);
        let bar = Rect::new(x + gauge_x, y + 11.0 - GAUGE.y * 0.5, GAUGE.x, GAUGE.y);
        meter(ui, look, bar, value as f32, fill);
        y += 26.0;
    }
    for _ in 0..r.spares.max(0) {
        let strip = Rect::new(x + gauge_x + 8.0, y, GAUGE.x - 16.0, 4.0);
        ui.rect(strip.inset(-1.0), HUD_INK, 3.0);
        ui.rect(strip, Color::rgb(244, 166, 74), 2.0);
        y += 8.0;
    }
    y += 10.0 + BADGE_R;
    for row in &badges {
        draw_row(ui, look, row, Vec2::new(x, y), BADGE_R, i32::MAX);
        y += BADGE_R * 2.0 + BADGES_APART;
    }
    plate
}

/// What of a gauge shows its fill: between `gauge.png`'s caps, 18 px of its 64, and its rails.
pub(crate) fn gauge_glass(bar: Rect) -> Rect {
    bar.inset_xy(bar.h * 18.0 / 64.0, bar.h * 10.0 / 64.0)
}

/// `.bar` and its `.fill`: a sight glass between two brass caps, full from cap to cap.
fn meter(ui: &mut Ui, look: &UiLook, bar: Rect, value: f32, fill: Color) {
    let value = value.clamp(0.0, 1.0);
    let Some(art) = look.art else {
        ui.rect(bar, Color::rgba_f(15, 23, 33, 0.9), 0.0);
        let inner = bar.inset(1.0);
        let full = Rect::new(inner.x, inner.y, inner.w * value, inner.h);
        ui.rect(full, fill, 0.0);
        ui.rect_border(bar, Color::rgba_f(255, 255, 255, 0.35), 0.0, 1.0);
        return;
    };
    let glass = gauge_glass(bar);
    ui.rect(glass, Color::rgba_f(6, 9, 14, 0.94), 0.0);
    let full = Rect::new(glass.x, glass.y, glass.w * value, glass.h);
    ui.rect(full, fill, 0.0);
    if value > 0.0 && value < 1.0 {
        let end = Rect::new(full.right() - 1.5, full.y, 1.5, full.h);
        ui.rect(end, Color::WHITE.fade(0.6), 0.0);
    }
    ui.image(glass, art.tube, [0.0, 0.0, 1.0, 1.0], Color::WHITE);
    let ends = [32.0, 0.0, 32.0, 0.0];
    ui.nine_slice(bar, art.gauge, [512, 64], ends, bar.h / 64.0, Color::WHITE);
}

/// `.breath`, 92 px under the middle.
fn draw_breath(ui: &mut Ui, look: &UiLook, veil: &Veil, name: &str, c: Vec2) -> Rect {
    let style = look
        .hud(16.0, false)
        .align(Align::Center)
        .color(PAPER)
        .shadow(1.0, 1.0, 2.0, Color::rgba_f(15, 23, 33, 0.9));
    let fill = if veil.gasping {
        color(colours::GASPING)
    } else {
        color(colours::AIR)
    };
    let words = ui.measure(name, &style, None);
    let all = Rect::new(c.x - 120.0, c.y + 92.0, 240.0, words.y + 6.0 + GAUGE.y);
    smoke(ui, look, all.inset_xy(10.0, 4.0), HUD_INK.fade(0.6));
    ui.text_in(
        Rect::new(all.x, all.y, all.w, words.y),
        name,
        &style,
        VAlign::Top,
    );
    if let Some(icon) = look.art.and_then(|art| art.icon("breath")) {
        let at = Vec2::new(c.x - words.x * 0.5 - 15.0, all.y + words.y * 0.5);
        let side = Vec2::splat(17.0);
        ui.image(Rect::centered(at, side), icon, [0.0, 0.0, 1.0, 1.0], fill);
    }
    let bar = Rect::new(c.x - 95.0, all.bottom() - GAUGE.y, 190.0, GAUGE.y);
    meter(ui, look, bar, veil.breath, fill);
    all
}

/// SwimVeil: without its pictures, drawn as rings of rectangles in from the screen's edges.
fn draw_veil(ui: &mut Ui, veil: &Veil, images: Option<&crate::veil::VeilImages>) {
    let screen = ui.screen();
    if let Some(images) = images {
        for image in [images.frost(veil.frost_step), images.dark(veil.dark_step)]
            .into_iter()
            .flatten()
        {
            ui.image(screen, image, [0.0, 0.0, 1.0, 1.0], Color::WHITE);
        }
        return;
    }
    let h = screen.h;
    // Two physical pixels wide, edges on whole pixels: no steps or seams show.
    let band = 2.0 / ui.scale();
    let bands = |reach: f32| (reach / band).ceil().clamp(0.0, 1000.0) as usize;
    let levels = match_hud::VEIL_LEVELS as f32;
    if veil.frost_step > 0 {
        let cold = veil.frost_step as f32 / levels;
        let reach = 0.3 * cold * h;
        let feather = 0.06 * h;
        for i in 0..bands(reach + 0.12 * h * 0.5 * cold) {
            let d = (i as f32 + 0.5) * band;
            let front = ((reach - d) / feather).clamp(0.0, 1.0);
            let settled = ((reach - d - feather) / (0.3 * h * 0.4)).clamp(0.0, 1.0);
            let a = front * 0.85 * (0.7 + 0.3 * settled);
            if a <= 0.0 {
                continue;
            }
            let mix = |a: f32, b: f32| a + (b - a) * settled;
            let c = color([mix(0.74, 0.96), mix(0.86, 0.99), mix(0.98, 1.0), a]);
            ui.rect_border(screen.inset(i as f32 * band), c, 0.0, band);
        }
    }
    if veil.dark_step > 0 {
        let gone = veil.dark_step as f32 / levels;
        let reach = 0.55 * gone * h;
        for i in 0..bands(reach) {
            let d = (i as f32 + 0.5) * band;
            let shade = ((reach - d) / (0.25 * h)).clamp(0.0, 1.0);
            let a = shade * (0.6 + 0.37 * gone);
            if a <= 0.0 {
                continue;
            }
            ui.rect_border(
                screen.inset(i as f32 * band),
                color([0.0, 0.02, 0.05, a]),
                0.0,
                band,
            );
        }
    }
}

/// MatchHud.Dial.
fn dial(ui: &mut Ui, bx: Rect, hull: &[[f32; 2]], deg: f64, ink: Color) {
    let c = bx.center();
    let r = bx.w.min(bx.h) * 0.5 - 4.0;
    ui.circle(c, r + 4.0, color(colours::INK));
    ui.ring(c, r, 1.5, ink.with_alpha(0.5));
    ui.line(
        c - Vec2::new(r, 0.0),
        c + Vec2::new(r, 0.0),
        1.0,
        Color::rgba_f(255, 255, 255, 0.35),
    );
    let points: Vec<Vec2> = hull
        .iter()
        .map(|p| c + Vec2::from(match_hud::turned([p[0] * r, p[1] * r], deg)))
        .collect();
    ui.polyline(&points, 2.5, ink, false);
    ui.line(
        c,
        c + Vec2::from(match_hud::turned([0.0, -r * 0.6], deg)),
        2.0,
        ink,
    );
}

/// MatchHud.Crosshair; `lit` while a shove would land.
fn crosshair(ui: &mut Ui, c: Vec2, lit: bool) {
    let ink = color(if lit { colours::AIM_LIT } else { colours::AIM });
    let gap = if lit { 7.0 } else { 5.0 };
    for d in [Vec2::Y, -Vec2::Y, Vec2::X, -Vec2::X] {
        let (a, b) = (c + d * gap, c + d * (gap + 7.0));
        ui.line(a, b, 4.0, color(colours::INK));
        ui.line(a, b, 2.0, ink);
    }
    ui.circle(c, 1.5, ink);
    if lit {
        ui.ring(c, 16.0, 2.5, ink);
    }
}

/// Wrapped before they reach the keys at the foot of a narrow window.
const BADGES_WIDTH: f32 = 290.0;
const BADGES_APART: f32 = 8.0;

fn badge_rows(badges: &[Badge]) -> Vec<Vec<(&BonusKind, i32)>> {
    let mut rows: Vec<Vec<(&BonusKind, i32)>> = Vec::new();
    for badge in badges {
        let one = (&*badge.kind, badge.count);
        match rows.last_mut() {
            Some(row)
                if row_width(row, BADGE_R, i32::MAX) + row_width(&[one], BADGE_R, i32::MAX)
                    <= BADGES_WIDTH =>
            {
                row.push(one);
            }
            _ => rows.push(vec![one]),
        }
    }
    rows
}

/// A row's gaps and tallies are drawn to its scale.
const BADGE_R: f32 = drawing::finder_marks::BADGE_R;

/// Its trailing gap with it; at most `most` tally strokes for a count past one.
fn row_width(held: &[(&BonusKind, i32)], r: f32, most: i32) -> f32 {
    let k = r / BADGE_R;
    held.iter()
        .map(|&(_, count)| {
            let tally = if count > 1 {
                (4.0 + count.min(most) as f32 * 5.0) * k
            } else {
                0.0
            };
            r * 2.0 + tally + 10.0 * k
        })
        .sum()
}

fn draw_row(
    ui: &mut Ui,
    look: &UiLook,
    held: &[(&BonusKind, i32)],
    left_mid: Vec2,
    r: f32,
    most: i32,
) {
    let k = r / BADGE_R;
    let mut x = left_mid.x + r;
    let y = left_mid.y;
    for &(kind, count) in held {
        let mark = mark_of(kind);
        badge(ui, look, kind, Vec2::new(x, y), r);
        x += r;
        if count > 1 {
            let shown = count.min(most);
            for tally in 0..shown {
                let tx = x + (4.0 + tally as f32 * 5.0) * k;
                ui.line(
                    Vec2::new(tx, y - 7.0 * k),
                    Vec2::new(tx, y + 7.0 * k),
                    2.0 * k,
                    mark,
                );
            }
            x += (4.0 + shown as f32 * 5.0) * k;
        }
        x += 10.0 * k + r;
    }
}

fn mark_of(kind: &BonusKind) -> Color {
    let m = kind.mark;
    legible(color([m.x as f32, m.y as f32, m.z as f32, m.w as f32]))
}

/// A colour as it is, or so far toward white that it reads on the HUD's dark.
fn legible(c: Color) -> Color {
    const LEAST: f32 = 0.42;
    let [r, g, b, a] = c.to_linear_premul();
    let light = (0.2126 * r + 0.7152 * g + 0.0722 * b) / a.max(1e-3);
    if light >= LEAST {
        return c;
    }
    let over = (LEAST - light) / (1.0 - light);
    let [r, g, b, a] = c.to_array();
    let up = |v: u8| {
        let lit = srgb_to_linear(v);
        linear_to_srgb(lit + (1.0 - lit) * over)
    };
    Color::rgba(up(r), up(g), up(b), a)
}

/// The Finder's marks (ADR 0112), drawn under every screen.
pub fn draw_finder(ui: &mut Ui, look: &UiLook, marks: &FinderMarks, kinds: &[Arc<BonusKind>]) {
    use drawing::finder_marks::{row_box, ARROW_LIFT, ARROW_R, MOST_TALLIES, ROW_R};
    let most = MOST_TALLIES as i32;
    for row in &marks.rows {
        let held: Vec<(&BonusKind, i32)> = row
            .bands
            .iter()
            .filter_map(|band| {
                let kind = usize::try_from(band.kind)
                    .ok()
                    .and_then(|at| kinds.get(at))?;
                Some((&**kind, band.copies as i32))
            })
            .collect();
        let r = ROW_R * row.shrink;
        let plate = row_box(row);
        let pill = Rect::from_min_max(plate.min, plate.max);
        ui.rect(pill, HUD_PLATE, r);
        ui.rect_border(pill, GOLD.fade(0.7), r, 1.0);
        draw_row(
            ui,
            look,
            &held,
            Vec2::new(plate.min.x + 4.0, row.at.y - r),
            r,
            most,
        );
    }

    let ink = color(colours::INK);
    let words = look.hud(14.0, true);
    for arrow in &marks.arrows {
        let Some(kind) = kinds.get(arrow.kind) else {
            continue;
        };
        let mark = mark_of(kind);
        let far = format!("{:.0} m", arrow.distance);
        let size = ui.measure(&far, &words, None);
        let (centre, head, label) = match arrow.toward {
            None => {
                // In view: a chevron down at the bonus.
                let centre = arrow.at - Vec2::new(0.0, ARROW_LIFT);
                let tip = arrow.at - Vec2::new(0.0, 6.0);
                let head = [tip + Vec2::new(-7.0, -8.0), tip, tip + Vec2::new(7.0, -8.0)];
                let label = centre + Vec2::new(ARROW_R + 6.0, -size.y * 0.5);
                (centre, head, label)
            }
            Some(toward) => {
                // At the screen's edge: a chevron beyond the badge, the way to turn.
                let centre = arrow.at;
                let across = Vec2::new(-toward.y, toward.x) * 8.0;
                let tip = centre + toward * (ARROW_R + 14.0);
                let base = centre + toward * (ARROW_R + 5.0);
                let head = [base + across, tip, base - across];
                let half = (toward.x.abs() * size.x + toward.y.abs() * size.y) * 0.5;
                let middle = centre - toward * (ARROW_R + 6.0 + half);
                (centre, head, middle - size * 0.5)
            }
        };
        ui.polyline(&head, 5.0, ink, false);
        ui.polyline(&head, 3.0, mark, false);
        badge(ui, look, kind, centre, ARROW_R);
        ui.text(label, &far, &words);
    }
}

/// Its picture in its mark; without the pictures, BonusIcons.Draw's outlines on a 64-unit square.
pub fn badge(ui: &mut Ui, look: &UiLook, kind: &BonusKind, centre: Vec2, radius: f32) {
    let mark = mark_of(kind);
    ui.circle(centre, radius, HUD_INK.fade(0.92));
    ui.ring(centre, radius - 1.0, 1.6, mark);
    if let Some(picture) = look.art.and_then(|art| art.bonus(kind)) {
        let side = Vec2::splat(radius * 2.0 * 0.64);
        let at = Rect::centered(centre, side);
        ui.image(at, picture, [0.0, 0.0, 1.0, 1.0], mark);
        return;
    }
    let scale = radius * 2.0 * 0.66 / 64.0;
    let origin = centre - Vec2::splat(32.0 * scale);
    let at = |x: f32, y: f32| origin + Vec2::new(x, y) * scale;
    let stroke = |ui: &mut Ui, d: &str, w: f32| {
        for run in svg_path(d) {
            let pts: Vec<Vec2> = run.iter().map(|p| at(p.x, p.y)).collect();
            ui.polyline(&pts, (w * scale).max(1.0), mark, false);
        }
    };
    match kind.icon.as_str() {
        "anchor" => {
            ui.ring(at(32.0, 10.0), 5.0 * scale, (6.0 * scale).max(1.0), mark);
            stroke(
                ui,
                "M32 15V56M19 24H45M11 37C13 49 22 56 32 56C42 56 51 49 53 37",
                6.0,
            );
            stroke(ui, "M4 41L11 30L18 40ZM46 40L53 30L60 41Z", 5.0);
        }
        "arm" => {
            stroke(
                ui,
                "M5 58V47C5 38 12 32 20 30C28 28 35 31 39 36L39 28H56L56 46C56 53 51 58 44 58Z",
                5.0,
            );
            stroke(
                ui,
                "M33 23C29 22 28 15 31 11C34 6 42 4 49 5C56 6 59 12 58 18C58 22 56 24 53 24Z",
                5.0,
            );
        }
        "flask" => {
            ui.ring(at(32.0, 38.0), 20.0 * scale, (6.0 * scale).max(1.0), mark);
            stroke(ui, "M27 16V7H37V16", 5.0);
        }
        "foot" => {
            stroke(ui, "M33 23C43 23 47 31 46 40C45 50 41 60 31 60C23 60 21 53 22 46C23 39 20 34 21 29C22 25 27 23 33 23Z", 5.0);
            for (x, y, r) in [
                (23.0, 13.0, 6.0),
                (33.0, 9.0, 4.5),
                (41.0, 11.0, 4.0),
                (47.0, 16.0, 3.5),
                (51.0, 23.0, 3.0),
            ] {
                ui.circle(at(x, y), r * scale, mark);
            }
        }
        "heart" => {
            stroke(ui, "M32 57C27 52 5 38 5 21C5 12 12 6 20 6C26 6 30 9 32 14C34 9 38 6 44 6C52 6 59 12 59 21C59 38 37 52 32 57Z", 6.0);
        }
        "jump" => {
            stroke(ui, "M13 27L32 9L51 27M13 44L32 26L51 44", 8.0);
            stroke(ui, "M13.5 54.5H50.5", 7.0);
        }
        _ => {}
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Tok {
    Cmd(char),
    Num(f32),
}

/// BonusIcons.Tokens.
fn svg_tokens(data: &str) -> Vec<Tok> {
    let mut tokens = Vec::new();
    let mut number = String::new();
    let flush = |number: &mut String, tokens: &mut Vec<Tok>| {
        if !number.is_empty() {
            tokens.push(Tok::Num(number.parse().unwrap_or(0.0)));
            number.clear();
        }
    };
    for ch in data.chars() {
        if ch.is_ascii_digit() || ch == '.' || (ch == '-' && number.is_empty()) {
            number.push(ch);
            continue;
        }
        flush(&mut number, &mut tokens);
        if ch == '-' {
            number.push(ch);
        } else if ch.is_ascii_alphabetic() {
            tokens.push(Tok::Cmd(ch));
        }
    }
    flush(&mut number, &mut tokens);
    tokens
}

/// Absolute M, L, H, V, C and Z only, curves sampled.
fn svg_path(data: &str) -> Vec<Vec<Vec2>> {
    let tokens = svg_tokens(data);
    let mut runs: Vec<Vec<Vec2>> = Vec::new();
    let mut run: Vec<Vec2> = Vec::new();
    let mut at = Vec2::ZERO;
    let mut start = Vec2::ZERO;
    let mut command = 'M';
    let mut i = 0;
    let next = |i: &mut usize| -> f32 {
        let v = match tokens.get(*i) {
            Some(Tok::Num(v)) => *v,
            _ => 0.0,
        };
        *i += 1;
        v
    };
    while i < tokens.len() {
        if let Tok::Cmd(c) = tokens[i] {
            i += 1;
            command = c;
            if c == 'Z' {
                run.push(start);
                runs.push(std::mem::take(&mut run));
                at = start;
                continue;
            }
        }
        match command {
            'M' => {
                if run.len() > 1 {
                    runs.push(std::mem::take(&mut run));
                }
                run.clear();
                at = Vec2::new(next(&mut i), next(&mut i));
                start = at;
                run.push(at);
                command = 'L';
            }
            'L' => {
                at = Vec2::new(next(&mut i), next(&mut i));
                run.push(at);
            }
            'H' => {
                at = Vec2::new(next(&mut i), at.y);
                run.push(at);
            }
            'V' => {
                at = Vec2::new(at.x, next(&mut i));
                run.push(at);
            }
            'C' => {
                let p1 = Vec2::new(next(&mut i), next(&mut i));
                let p2 = Vec2::new(next(&mut i), next(&mut i));
                let p3 = Vec2::new(next(&mut i), next(&mut i));
                let p0 = at;
                for s in 1..=8 {
                    let t = s as f32 / 8.0;
                    let u = 1.0 - t;
                    run.push(
                        p0 * (u * u * u)
                            + p1 * (3.0 * u * u * t)
                            + p2 * (3.0 * u * t * t)
                            + p3 * (t * t * t),
                    );
                }
                at = p3;
            }
            _ => i += 1,
        }
    }
    if run.len() > 1 {
        runs.push(run);
    }
    runs
}

/// `.prompt`, 60 px under the middle.
pub fn draw_prompt(ui: &mut Ui, look: &UiLook, text: &str) -> Option<Rect> {
    if text.is_empty() {
        return None;
    }
    let c = ui.screen().center();
    let style = look.hud(20.0, true).color(PAPER);
    let high = ui.measure(text, &style, None).y + 12.0;
    Some(worded(
        ui,
        look,
        Vec2::new(c.x, c.y + 60.0 - high * 0.5),
        text,
        Align::Center,
        &Worded {
            style: &style,
            pad: Vec2::new(6.0, 6.0),
            fade: EVEN,
            ink: HUD_INK.fade(0.6),
            icon: None,
            lined: false,
        },
    ))
}

/// A tip for a new player, under the prompt; gold once done.
pub fn draw_lesson(ui: &mut Ui, look: &UiLook, text: &str, done: bool) -> Rect {
    let screen = ui.screen();
    let style = look
        .hud(22.0, true)
        .align(Align::Center)
        .color(if done { LIT } else { PAPER });
    let text = pack(ui, text, &style, screen.w * 0.6);
    let size = ui.measure(&text, &style, None);
    let at = Vec2::new(screen.center().x, screen.h * 0.7 + size.y * 0.5 + 10.0);
    let r = Rect::centered(at, size + Vec2::new(32.0, 20.0));
    bordered(ui, look, r, Fade(110.0, 110.0), HUD_INK.fade(0.66));
    ui.text_in(r.inset_xy(16.0, 10.0), &text, &style, VAlign::Top);
    if done {
        ui.rect(Rect::new(r.x, r.bottom() - 3.0, r.w, 3.0), LIT, 1.5);
    }
    r
}

/// Over a match played on past its win (ADR 0107).
pub fn draw_won_line(ui: &mut Ui, look: &UiLook, text: &str) {
    let screen = ui.screen();
    let style = look.heading(26.0);
    let high = ui.measure(text, &style, None).y + 14.0;
    worded(
        ui,
        look,
        Vec2::new(screen.center().x, screen.h * 0.2 - high * 0.5),
        text,
        Align::Center,
        &Worded {
            style: &style,
            pad: Vec2::new(16.0, 7.0),
            fade: Fade(130.0, 130.0),
            ink: HUD_INK.fade(0.66),
            icon: None,
            lined: true,
        },
    );
}

/// Sounds in words, low on the right, the newest lowest; each side's arrow turns as the view does.
pub fn draw_captions(ui: &mut Ui, look: &UiLook, told: &[(String, Side, f32)]) -> Option<Rect> {
    let style = look.hud(16.0, false);
    let area = area(ui);
    let high = ui.measure("Hg", &style, None).y + 10.0;
    let lead = high;
    let mut all: Option<Rect> = None;
    let mut bottom = area.bottom();
    for (words, side, shows) in told.iter().rev() {
        let wide = ui.measure(words, &style, None).x + lead + 22.0;
        let r = Rect::new(area.right() - wide, bottom - high, wide, high);
        bottom -= high + 4.0;
        ui.rect(r, HUD_PLATE.fade(0.72 * shows), 4.0);
        let ink = PAPER.fade(*shows);
        let middle = Vec2::new(r.x + 6.0 + lead * 0.5, r.center().y);
        match side {
            Side::Around(angle) => {
                // A chevron with its point toward the sound: up is ahead, down behind.
                let (sin, cos) = angle.sin_cos();
                let turned =
                    |x: f32, y: f32| middle + Vec2::new(x * cos - y * sin, x * sin + y * cos);
                let arrow = [turned(-6.5, 3.5), turned(0.0, -5.5), turned(6.5, 3.5)];
                ui.polyline(&arrow, 2.5, ink, false);
            }
            Side::Here | Side::Above | Side::Below => {
                ui.rect(Rect::centered(middle, Vec2::splat(5.0)), ink, 2.5);
            }
        }
        let at = Vec2::new(r.x + lead + 10.0, r.y + 5.0);
        ui.text(at, words, &faded(&style, *shows));
        let left = all.map_or(r.x, |seen| seen.x.min(r.x));
        all = Some(Rect::new(
            left,
            r.y,
            area.right() - left,
            area.bottom() - r.y,
        ));
    }
    all
}

/// The photo mode's one line, low on the frame; never in the picture saved.
pub fn draw_photo_line(ui: &mut Ui, look: &UiLook, text: &str) {
    let high = ui.measure(text, &look.heading(17.0), None).y + 12.0;
    let foot = ui.screen().h - 26.0;
    draw_line(ui, look, text, foot - high);
}

/// What the game tells for a few seconds, under the clock and its banner, clear of every plate.
pub fn draw_note(ui: &mut Ui, look: &UiLook, text: &str) {
    draw_line(ui, look, text, 136.0);
}

fn draw_line(ui: &mut Ui, look: &UiLook, text: &str, top: f32) {
    let style = look.heading(17.0);
    let middle = ui.screen().center().x;
    worded(
        ui,
        look,
        Vec2::new(middle, top),
        text,
        Align::Center,
        &Worded {
            style: &style,
            pad: Vec2::new(14.0, 6.0),
            fade: Fade(110.0, 110.0),
            ink: HUD_INK.fade(0.6),
            icon: None,
            lined: false,
        },
    );
}

/// Shoves coming from outside the view (Unity's `SeatMarks.Draw`).
pub fn draw_wedges(ui: &mut Ui, look: &UiLook, wedges: &[drawing::seat_marks::Wedge]) {
    let screen = ui.screen();
    let size = glam::Vec2::new(screen.w, screen.h);
    for wedge in wedges {
        let c = wedge.colour;
        let fill = color([c.x, c.y, c.z, c.w * 0.55]);
        let stroke = color([c.x, c.y, c.z, c.w]);
        let (corners, edge) = wedge.shape(size);
        let root = (edge[0] + edge[1]) * 0.5;
        let tip = corners[2];
        let deep = (tip - root).length();
        if deep < 1.0 {
            continue;
        }
        let inward = (tip - root) / deep;
        let half = (edge[0] - root).length();
        if let Some(art) = look.art {
            let turned = inward.y.atan2(inward.x);
            let middle = Vec2::new(root.x, root.y) + Vec2::new(inward.x, inward.y) * deep * 0.5;
            let size = Vec2::new(deep, half * 2.0);
            ui.image_turned(middle, size, turned, art.wedge, stroke);
            continue;
        }
        // Strips a pixel deep that never overlap, so the fill keeps its alpha.
        let strips = deep.ceil() as usize;
        for strip in 0..strips {
            let (from, to) = (strip as f32, (strip as f32 + 1.0).min(deep));
            let middle = (from + to) * 0.5;
            let wide = 2.0 * half * (1.0 - middle / deep);
            let at = root + inward * middle;
            let extent = if inward.x.abs() > inward.y.abs() {
                Vec2::new(to - from, wide)
            } else {
                Vec2::new(wide, to - from)
            };
            ui.rect(Rect::centered(Vec2::new(at.x, at.y), extent), fill, 0.0);
        }
        ui.line(
            Vec2::new(edge[0].x, edge[0].y),
            Vec2::new(edge[1].x, edge[1].y),
            4.0,
            stroke,
        );
    }
}

/// Each buffer's name over it: the grid's tiles, else the one view's.
pub fn draw_debug_view(ui: &mut Ui, look: &UiLook, view: shoal_render::DebugView) {
    let style = TextStyle::new(look.sans, 14.0, Color::rgba_f(255, 255, 255, 0.95));
    let name = |ui: &mut Ui, at: Vec2, text: &str| {
        let size = ui.measure(text, &style, None);
        let plate = Rect::new(at.x - 4.0, at.y - 1.0, size.x + 8.0, size.y + 2.0);
        ui.rect(plate, Color::rgba_f(0, 0, 0, 0.6), 3.0);
        ui.text(at, text, &style);
    };
    if view != shoal_render::DebugView::Grid {
        name(ui, Vec2::new(10.0, 6.0), view.name());
        return;
    }
    let screen = ui.screen();
    let n = shoal_render::DebugView::tiles() as usize;
    let (w, h) = (screen.w / n as f32, screen.h / n as f32);
    for (k, tile) in shoal_render::DebugView::in_grid().iter().enumerate() {
        let at = Vec2::new((k % n) as f32 * w + 8.0, (k / n) as f32 * h + 5.0);
        name(ui, at, tile.name());
    }
}

pub fn draw_fps(ui: &mut Ui, look: &UiLook, fps: f32) {
    let style = TextStyle::new(look.sans, 13.0, Color::rgba_f(255, 255, 255, 0.75));
    ui.text(
        Vec2::new(PAD.x, 4.0),
        &format!("{} fps", fps.round() as i32),
        &style,
    );
}

/// At its fullest, lines or none: the Finder's marks keep clear of it, so they stay put.
pub fn feed_area(ui: &mut Ui, look: &UiLook) -> Rect {
    let right = area(ui).right();
    let top = feed_top(ui, look);
    let line = ui.measure("Hg", &look.hud(17.0, true), None).y + 12.0;
    let lines = shell::knockout_feed::MAX_LINES as f32;
    Rect::new(right - FEED_WIDTH, top + 4.0, FEED_WIDTH, line * lines)
}

/// `.feed`, under the dials: the newest line at the bottom.
pub fn draw_feed(ui: &mut Ui, look: &UiLook, lines: &[FeedLine]) {
    let right = area(ui).right();
    let mut y = feed_top(ui, look);
    let base = look.hud(17.0, true);
    for line in lines {
        let k = line.opacity();
        if k <= 0.0 {
            continue;
        }
        let ink = line.ink.map(color).map_or(PAPER, legible);
        let style = faded(&edged(base.color(ink)), k);
        let size = ui.measure(&line.text, &style, Some(FEED_WIDTH - 20.0));
        let r = Rect::new(right - size.x - 12.0, y + 4.0, size.x + 12.0, size.y + 8.0);
        let fade = Fade(90.0, 0.0);
        // Its dark goes after its words, which stay read while they fade.
        ribbon(ui, look, r, fade, HUD_INK.fade(0.88 * k.sqrt()));
        // Its colour said once more at the edge, for a glance.
        ui.rect(Rect::new(r.right() - 3.0, r.y, 3.0, r.h), ink.fade(k), 0.0);
        ui.text_in(
            Rect::new(r.x, r.y + 4.0, r.w - 12.0, size.y),
            &line.text,
            &style.align(Align::Right),
            VAlign::Top,
        );
        y = r.bottom();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_huds_corners_keep_to_the_middle_of_a_screen_wider_than_21_to_9() {
        for (w, h) in [(1920.0, 1080.0), (1440.0, 1080.0), (2520.0, 1080.0)] {
            let screen = Rect::new(0.0, 0.0, w, h);
            assert_eq!(area_in(screen), screen.inset_xy(PAD.x, PAD.y), "{w} by {h}");
        }
        // 32:9: the corners stand where a 21:9 screen's would, 660 in from each edge.
        let area = area_in(Rect::new(0.0, 0.0, 3840.0, 1080.0));
        assert_eq!((area.x, area.right()), (660.0 + PAD.x, 3180.0 - PAD.x));
        assert_eq!((area.y, area.h), (PAD.y, 1080.0 - 2.0 * PAD.y));
    }

    #[test]
    fn a_path_is_runs_of_points() {
        let runs = svg_path("M13 27L32 9L51 27M13 44L32 26L51 44");
        assert_eq!(runs.len(), 2);
        assert_eq!(
            runs[0],
            vec![
                Vec2::new(13.0, 27.0),
                Vec2::new(32.0, 9.0),
                Vec2::new(51.0, 27.0)
            ]
        );
        let closed = svg_path("M4 41L11 30L18 40Z");
        assert_eq!(closed[0].first(), closed[0].last());
        let curve = svg_path("M0 0C0 10 10 10 10 0");
        assert_eq!(curve[0].len(), 9);
        assert_eq!(*curve[0].last().unwrap(), Vec2::new(10.0, 0.0));
        let h = svg_path("M13.5 54.5H50.5");
        assert_eq!(h[0], vec![Vec2::new(13.5, 54.5), Vec2::new(50.5, 54.5)]);
    }

    fn everything() -> HudModel {
        let config = bots::config("tug", 1, 6);
        let rules = config.bonus_rules.as_ref().expect("the bonuses' rules");
        let held = rules.kinds.iter().map(|kind| Badge {
            kind: kind.clone(),
            count: 2,
        });
        let hint = |keys: &str, action: &str| Hint {
            keys: keys.into(),
            action: action.into(),
        };
        HudModel {
            tick: 0,
            seats_left: "Seats left 8 / 8".into(),
            clock: "00:44.8".into(),
            banner: "Flooding".into(),
            countdown: String::new(),
            goal: String::new(),
            controls: "WASD move".into(),
            hints: vec![
                hint("WASD", "move"),
                hint("Space", "jump"),
                hint("F / left click", "shove"),
                hint("Shift / right click", "brace"),
                hint("G", "grab"),
                hint("Esc", "pause"),
            ],
            spectating: String::new(),
            over_replay: false,
            viewing: String::new(),
            dials: match_hud::Dials {
                heel_deg: 31.0,
                trim_deg: -4.0,
                heel_text: "Heel +31.0°\nstarboard low".into(),
                trim_text: "Trim -4.0°\nstern low".into(),
                steep: true,
            },
            chips: vec!["LURCH TO STARBOARD".into(), "THE STERN IS GOING".into()],
            blink: false,
            readouts: Some(Readouts {
                place: "Passage, E Deck Aft of E".into(),
                height: "3.5 m above the sea".into(),
                low: true,
                stamina: 0.2,
                exhausted: true,
                warmth: 0.0,
                names: ["Stamina".into(), "Warmth".into()],
                freezing: true,
                crosshair_lit: true,
                badges: held.collect(),
                spares: 2,
            }),
            veil: Veil::default(),
            breath: "Breath".into(),
        }
    }

    fn pictured() -> Option<UiArt> {
        let mut made = 0;
        UiArt::load_or_none(|_, _, _| {
            made += 1;
            ImageId(made)
        })
    }

    #[test]
    fn its_parts_keep_clear_of_each_other_and_of_the_crosshair() {
        let model = everything();
        let (mut ctx, plain) = UiLook::context().expect("the fonts");
        let art = pictured();
        assert!(art.is_some(), "assets/ui");
        for look in [plain, UiLook { art, ..plain }] {
            for size in [[1280, 720], [1600, 900], [1920, 1080], [2560, 1080]] {
                let scale = crate::ui_look::ui_scale(size);
                let mut ui = ctx.begin(size, scale, shoal_ui::Input::default());
                let mut boxes = draw_hud(&mut ui, &look, &model, None);
                boxes.push(feed_area(&mut ui, &look));
                let eye = Rect::centered(ui.screen().center(), Vec2::splat(40.0));
                boxes.push(eye);
                for (k, a) in boxes.iter().enumerate() {
                    for b in &boxes[k + 1..] {
                        let apart = a.right() <= b.x
                            || b.right() <= a.x
                            || a.bottom() <= b.y
                            || b.bottom() <= a.y;
                        assert!(apart, "{size:?}: {a:?} over {b:?}");
                    }
                }
            }
        }
    }

    #[test]
    fn the_keys_words_are_all_there_to_read() {
        let model = everything();
        let (mut ctx, look) = UiLook::context().expect("the fonts");
        // `labels` are the last finished frame's, known once another is begun.
        for _ in 0..2 {
            let mut ui = ctx.begin([1600, 900], 0.83, shoal_ui::Input::default());
            draw_hud(&mut ui, &look, &model, None);
            ui.finish();
        }
        let words: Vec<String> = ctx.labels().iter().map(|l| l.text.clone()).collect();
        for word in ["WASD", "left click", "right click", "brace", "pause"] {
            assert!(words.iter().any(|w| w == word), "{word} in {words:?}");
        }
    }
}
