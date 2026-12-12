//! The match's HUD drawn from the shell's models on `shoal_ui`, pure: a model in, quads out.
//!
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
//!     let controls = settings_menu.controls(&lang, &settings, &key_word, &|a| lang.t(menus::key_title(a)));
//!     if let Some(i) = menus::draw_settings(&mut ui, &look, &lang, &settings_menu, &controls) { settings_menu.input(&mut settings, i) … }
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
//! Give a screen's first button the focus as it opens (`menus::first_focus`) so keys work at once.

use drawing::finder_marks::FinderMarks;
use shell::knockout_feed::FeedLine;
use shell::match_hud::{self, colours, Badge, HudModel, Readouts, Veil};
use shoal_ui::{Align, Color, Rect, TextStyle, Ui, VAlign, Vec2};
use sim::bonus_kind::BonusKind;
use std::sync::Arc;

use crate::ui_look::{color, pack, UiLook, HUD_PLATE, WARN};

/// `.hud`'s padding: 24 px top and bottom, 32 px at the sides.
pub const PAD: Vec2 = Vec2::new(32.0, 24.0);
/// A dial's side.
pub const DIAL: f32 = 68.0;
/// The feed's width (`.feed`).
pub const FEED_WIDTH: f32 = 420.0;

/// The HUD's area inside its padding.
fn area(ui: &Ui) -> Rect {
    ui.screen().inset_xy(PAD.x, PAD.y)
}

/// A style faded by an opacity, its shadow with it.
fn faded(style: &TextStyle, k: f32) -> TextStyle {
    let mut s = style.color(style.color.fade(k));
    if let Some(sh) = s.shadow.as_mut() {
        sh.color = sh.color.fade(k);
    }
    s
}

/// A label on the HUD's dim plate (`.readout`, `.feed-line`, `.controls`, `.spectating`);
/// `anchor` is the plate's top-left, top-right or top-centre by `align`. Returns its box.
fn plated(
    ui: &mut Ui,
    anchor: Vec2,
    text: &str,
    style: &TextStyle,
    pad: Vec2,
    align: Align,
    fill: Color,
) -> Rect {
    let size = ui.measure(text, style, None);
    let w = size.x + pad.x * 2.0;
    let x = match align {
        Align::Left => anchor.x,
        Align::Center => anchor.x - w * 0.5,
        Align::Right => anchor.x - w,
    };
    let r = Rect::new(x, anchor.y, w, size.y + pad.y * 2.0);
    ui.rect(r, fill, 4.0);
    ui.text(r.min() + pad, text, style);
    r
}

/// Where the feed's first line stands: 18 px under the dials' words.
fn feed_top(ui: &mut Ui, look: &UiLook) -> f32 {
    let style = look.hud(15.0, false);
    let two = ui.measure("Heel\nlow", &style, None).y;
    PAD.y + DIAL + 4.0 + two + 18.0
}

/// The HUD of a tick, all but the feed, the prompt and the frame rate ([`draw_feed`],
/// [`draw_prompt`], [`draw_fps`]). `veils` are the frost's and the dark's pictures where the UI
/// has a GPU to hold them; without, the veils are drawn as bands. Returns the boxes it drew.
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

    // .hud-top: seats left at the left, the clock and its banner in the middle, the dials
    // at the right.
    let readout_pad = Vec2::new(10.0, 4.0);
    let mut top_h: f32 = 0.0;
    if !model.seats_left.is_empty() {
        let r = plated(
            ui,
            area.min(),
            &model.seats_left,
            &look.hud(20.0, true),
            readout_pad,
            Align::Left,
            HUD_PLATE,
        );
        top_h = top_h.max(r.h);
        boxes.push(r);
    }
    let clock = plated(
        ui,
        Vec2::new(c.x, area.y),
        &model.clock,
        &look.hud(24.0, true).tabular(),
        readout_pad,
        Align::Center,
        HUD_PLATE,
    );
    top_h = top_h.max(clock.h);
    boxes.push(clock);
    if !model.banner.is_empty() {
        let lay = ui.text_in(
            Rect::new(area.x, clock.bottom() + 10.0, area.w, 40.0),
            &model.banner,
            &look.hud(26.0, true).align(Align::Center),
            VAlign::Top,
        );
        top_h = top_h.max(clock.h + 10.0 + lay.height);
        boxes.push(Rect::new(
            c.x - lay.width * 0.5,
            clock.bottom() + 10.0,
            lay.width,
            lay.height,
        ));
    }
    let dials = draw_dials(ui, look, model, area);
    top_h = top_h.max(dials.h);
    boxes.push(dials);

    // .hud-bottom: the spectating line, centred along the bottom (over a replay's plate).
    let mut bottom_h = 40.0f32;
    if !model.spectating.is_empty() {
        let style = look.hud(20.0, false).align(Align::Center);
        // Clear of the readouts' plate at either side.
        let words = pack(ui, &model.spectating, &style, area.w - 2.0 * 300.0);
        let size = ui.measure(&words, &style, None);
        let lift = if model.over_replay { 150.0 } else { 0.0 };
        let plate = Rect::new(
            c.x - size.x * 0.5 - 14.0,
            area.bottom() - lift - size.y - 12.0,
            size.x + 28.0,
            size.y + 12.0,
        );
        ui.rect(plate, Color::rgba_f(15, 23, 33, 0.65), 4.0);
        ui.text_in(plate.inset_xy(14.0, 6.0), &words, &style, VAlign::Top);
        bottom_h = bottom_h.max(plate.h + lift);
        boxes.push(plate);
    }

    // .hud-middle: the countdown, the goal and the keys, between the top and the bottom
    // as `justify-content: space-between` stands them.
    boxes.extend(draw_middle(ui, look, model, area, top_h, bottom_h));

    // .chips: stacked up from 70 px over the middle, the first lowest; dark half the blink.
    if !model.blink {
        let style = TextStyle::new(look.sans_bold, 20.0, WARN);
        let mut bottom = c.y - 70.0;
        for chip in &model.chips {
            let size = ui.measure(chip, &style, None);
            let r = Rect::new(
                c.x - size.x * 0.5 - 14.0,
                bottom - size.y - 8.0,
                size.x + 28.0,
                size.y + 8.0,
            );
            ui.panel(r, Color::rgba_f(15, 23, 33, 0.9), WARN, 2.0, 0.0);
            boxes.push(r);
            ui.text(Vec2::new(r.x + 14.0, r.y + 4.0), chip, &style);
            bottom = r.y - 8.0;
        }
    }

    if let Some(readouts) = &model.readouts {
        // Under the countdown's numbers there is nothing to aim at yet.
        if model.countdown.is_empty() {
            crosshair(ui, c, readouts.crosshair_lit);
        }
        boxes.push(draw_readouts(ui, look, readouts, area));
    }
    if model.veil.breath < 1.0 {
        boxes.push(draw_breath(ui, look, &model.veil, &model.breath, c));
    }
    boxes
}

/// The two dials, right-aligned at the top, their words under them; returns their box.
fn draw_dials(ui: &mut Ui, look: &UiLook, model: &HudModel, area: Rect) -> Rect {
    let dials = &model.dials;
    let ink = if dials.steep {
        color(colours::STEEP)
    } else {
        color(colours::TEXT)
    };
    let mut style = look.hud(15.0, false).align(Align::Center).color(ink);
    if model.veil.frost_step > 0 {
        // Over the frost's white the words need an edge of their own.
        style = style.outline(1.5, Color::rgba_f(15, 23, 33, 0.85));
    }
    let mut right = area.right();
    let mut height: f32 = 0.0;
    // The heel's box stands left of the trim's (`MatchHud.uxml`).
    for (hull, deg, words) in [
        (&match_hud::PROFILE, dials.trim_deg, &dials.trim_text),
        (&match_hud::SECTION, dials.heel_deg, &dials.heel_text),
    ] {
        let lay = ui.layout(words, &style, None);
        let w = lay.width.max(DIAL);
        let bx = Rect::new(right - w, area.y, w, DIAL);
        dial(
            ui,
            Rect::centered(bx.center(), Vec2::splat(DIAL)),
            hull,
            deg,
            ink,
        );
        let words_box = Rect::new(bx.x, bx.bottom() + 4.0, w, lay.height);
        ui.text_in(words_box, words, &style, VAlign::Top);
        height = height.max(DIAL + 4.0 + lay.height);
        right = bx.x - 18.0;
    }
    let left = right + 18.0;
    Rect::new(left, area.y, area.right() - left, height)
}

/// The countdown, the goal and the keys (`.hud-middle`); returns the boxes their words take.
fn draw_middle(
    ui: &mut Ui,
    look: &UiLook,
    model: &HudModel,
    area: Rect,
    top: f32,
    bottom: f32,
) -> Vec<Rect> {
    let mut boxes = Vec::new();
    let countdown = look.hud(96.0, true).align(Align::Center);
    let goal = look.hud(24.0, false).align(Align::Center);
    let keys = look.hud(17.0, false);
    let mut parts: Vec<(f32, f32)> = Vec::new(); // (margin above, height)
    if !model.countdown.is_empty() {
        parts.push((0.0, ui.measure(&model.countdown, &countdown, None).y));
    }
    if !model.goal.is_empty() {
        parts.push((8.0, ui.measure(&model.goal, &goal, Some(area.w)).y));
    }
    let controls = pack(ui, &model.controls, &keys, area.w * 0.6);
    if !model.controls.is_empty() {
        parts.push((18.0, ui.measure(&controls, &keys, None).y + 12.0));
    }
    if parts.is_empty() {
        return boxes;
    }
    let height: f32 = parts.iter().map(|(m, h)| m + h).sum();
    let gap = ((area.h - top - height - bottom) * 0.5).max(0.0);
    let mut y = area.y + top + gap;
    let mut at = parts.iter();
    if !model.countdown.is_empty() {
        let (m, h) = at.next().copied().unwrap_or_default();
        y += m;
        let lay = ui.text_in(
            Rect::new(area.x, y, area.w, h),
            &model.countdown,
            &countdown,
            VAlign::Top,
        );
        boxes.push(Rect::new(
            area.center().x - lay.width * 0.5,
            y,
            lay.width,
            h,
        ));
        y += h;
    }
    if !model.goal.is_empty() {
        let (m, h) = at.next().copied().unwrap_or_default();
        y += m;
        let lay = ui.text_in(
            Rect::new(area.x, y, area.w, h),
            &model.goal,
            &goal,
            VAlign::Top,
        );
        boxes.push(Rect::new(
            area.center().x - lay.width * 0.5,
            y,
            lay.width,
            h,
        ));
        y += h;
    }
    if !model.controls.is_empty() {
        let (m, _) = at.next().copied().unwrap_or_default();
        y += m;
        boxes.push(plated(
            ui,
            Vec2::new(area.center().x, y),
            &controls,
            &keys.align(Align::Center),
            Vec2::new(14.0, 6.0),
            Align::Center,
            HUD_PLATE,
        ));
    }
    boxes
}

/// The eyes' readouts on their plate, bottom-left (`.readouts`); returns the plate.
fn draw_readouts(ui: &mut Ui, look: &UiLook, r: &Readouts, area: Rect) -> Rect {
    let place = look
        .hud(19.0, false)
        .color(Color::rgba_f(255, 255, 255, 0.85));
    let height = look.hud(20.0, true).color(if r.low {
        Color::rgb(255, 77, 64)
    } else {
        Color::WHITE
    });
    let name = look
        .hud(17.0, false)
        .color(Color::rgba_f(255, 255, 255, 0.6));
    let place_size = if r.place.is_empty() {
        Vec2::ZERO
    } else {
        ui.measure(&r.place, &place, None)
    };
    let height_size = ui.measure(&r.height, &height, None);
    let meter_w = 88.0 + 140.0;
    let badges_w = badges_width(&r.badges);
    let inner_w = place_size.x.max(height_size.x).max(meter_w).max(badges_w);
    let mut inner_h = height_size.y + 6.0 + 2.0 * (4.0 + 22.0) + r.spares.max(0) as f32 * 7.0;
    if !r.place.is_empty() {
        inner_h += place_size.y + 4.0;
    }
    if !r.badges.is_empty() {
        inner_h += 10.0 + 26.0;
    }
    let plate = Rect::new(
        area.x,
        area.bottom() - inner_h - 20.0,
        inner_w + 28.0,
        inner_h + 20.0,
    );
    ui.rect(plate, HUD_PLATE, 4.0);
    let x = plate.x + 14.0;
    let mut y = plate.y + 10.0;
    if !r.place.is_empty() {
        ui.text(Vec2::new(x, y), &r.place, &place);
        y += place_size.y + 4.0;
    }
    ui.text(Vec2::new(x, y), &r.height, &height);
    y += height_size.y + 6.0;
    let stamina_fill = if r.exhausted {
        Color::rgb(242, 77, 64)
    } else {
        Color::rgb(140, 230, 115)
    };
    let warmth_fill = if r.freezing {
        Color::rgb(158, 217, 255)
    } else {
        Color::rgb(255, 196, 122)
    };
    for (label, value, fill) in [
        (r.names[0].as_str(), r.stamina, stamina_fill),
        (r.names[1].as_str(), r.warmth, warmth_fill),
    ] {
        y += 4.0;
        let row = Rect::new(x, y, 88.0, 22.0);
        ui.text_in(row, label, &name, VAlign::Middle);
        meter(
            ui,
            Rect::new(x + 88.0, y + 4.0, 140.0, 14.0),
            value as f32,
            fill,
        );
        y += 22.0;
    }
    for _ in 0..r.spares.max(0) {
        ui.rect(
            Rect::new(x + 88.0, y + 3.0, 140.0, 4.0),
            Color::rgb(255, 196, 122),
            0.0,
        );
        y += 7.0;
    }
    if !r.badges.is_empty() {
        draw_badges(ui, &r.badges, Vec2::new(x, y + 10.0 + 13.0));
    }
    plate
}

/// `.bar` and its `.fill`.
fn meter(ui: &mut Ui, bar: Rect, value: f32, fill: Color) {
    ui.rect(bar, Color::rgba_f(15, 23, 33, 0.9), 0.0);
    let inner = bar.inset(1.0);
    ui.rect(
        Rect::new(inner.x, inner.y, inner.w * value.clamp(0.0, 1.0), inner.h),
        fill,
        0.0,
    );
    ui.rect_border(bar, Color::rgba_f(255, 255, 255, 0.35), 0.0, 1.0);
}

/// The breath's name and bar, 92 px under the middle (`.breath`); returns their box.
fn draw_breath(ui: &mut Ui, look: &UiLook, veil: &Veil, name: &str, c: Vec2) -> Rect {
    let style = look.hud(16.0, false).align(Align::Center).shadow(
        1.0,
        1.0,
        2.0,
        Color::rgba_f(15, 23, 33, 0.9),
    );
    let lay = ui.text_in(
        Rect::new(c.x - 120.0, c.y + 92.0, 240.0, 20.0),
        name,
        &style,
        VAlign::Top,
    );
    let fill = if veil.gasping {
        color(colours::GASPING)
    } else {
        color(colours::AIR)
    };
    meter(
        ui,
        Rect::new(c.x - 90.0, c.y + 92.0 + lay.height + 2.0, 180.0, 10.0),
        veil.breath,
        fill,
    );
    Rect::new(c.x - 120.0, c.y + 92.0, 240.0, lay.height + 14.0)
}

/// The frost and the dark over the eyes (SwimVeil): bands in from the screen's edges, the
/// frost white-blue and reaching further as the cold meter empties, the dark as the breath
/// runs out. Drawn as rings of rectangles (no picture to upload).
fn draw_veil(ui: &mut Ui, veil: &Veil, images: Option<&crate::veil::VeilImages>) {
    let screen = ui.screen();
    if let Some(images) = images {
        // The pictures, stretched over the screen (SwimVeil's, laid as a background).
        for image in [images.frost(veil.frost_step), images.dark(veil.dark_step)]
            .into_iter()
            .flatten()
        {
            ui.image(screen, image, [0.0, 0.0, 1.0, 1.0], Color::WHITE);
        }
        return;
    }
    let h = screen.h;
    // Rings two physical pixels wide with their edges on whole pixels, so that neither the
    // steps between them nor seams show.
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

/// MatchHud.Dial: the hull turned by its angle against a level line.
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

/// MatchHud.Crosshair: four ticks and a dot, ringed and wider apart while a shove would land.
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

/// The badges' row width: a disc each, its tally, and the gaps (MatchHud.DrawBadges).
fn badges_width(badges: &[Badge]) -> f32 {
    row_width(&held_of(badges), BADGE_R, i32::MAX)
}

/// The bonuses held as badges, a run of one kind one badge with tally strokes for its count.
fn draw_badges(ui: &mut Ui, badges: &[Badge], left_mid: Vec2) {
    draw_row(ui, &held_of(badges), left_mid, BADGE_R, i32::MAX);
}

/// The HUD's own badges' radius; a row's gaps and tallies are drawn to its scale.
const BADGE_R: f32 = drawing::finder_marks::BADGE_R;

fn held_of(badges: &[Badge]) -> Vec<(&BonusKind, i32)> {
    badges.iter().map(|b| (&*b.kind, b.count)).collect()
}

/// A row of badges' width at a radius, its trailing gap with it: a disc a kind, at most
/// `most` tally strokes for its count past one.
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

/// A row of badges from its left end's middle, each its kind's icon in its mark, with tally
/// strokes for its count (at most `most`), at a radius.
fn draw_row(ui: &mut Ui, held: &[(&BonusKind, i32)], left_mid: Vec2, r: f32, most: i32) {
    let k = r / BADGE_R;
    let mut x = left_mid.x + r;
    let y = left_mid.y;
    for &(kind, count) in held {
        let mark = mark_of(kind);
        badge(ui, &kind.icon, Vec2::new(x, y), r, mark);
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

/// A kind's mark as the UI's colour.
fn mark_of(kind: &BonusKind) -> Color {
    let m = kind.mark;
    color([m.x as f32, m.y as f32, m.z as f32, m.w as f32])
}

/// The Finder's marks (ADR 0112), drawn under every screen: over each other seat near enough a
/// row of badges of what it carries; at each bonus it points to, the kind's badge, a chevron
/// down at it and how far; for one out of view, the badge at the screen's edge pointing to it.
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
        ui.rect(Rect::from_min_max(plate.min, plate.max), HUD_PLATE, r);
        draw_row(
            ui,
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
                // Over the bonus: its badge, a chevron down at it, how far beside the badge.
                let centre = arrow.at - Vec2::new(0.0, ARROW_LIFT);
                let tip = arrow.at - Vec2::new(0.0, 6.0);
                let head = [tip + Vec2::new(-7.0, -8.0), tip, tip + Vec2::new(7.0, -8.0)];
                let label = centre + Vec2::new(ARROW_R + 6.0, -size.y * 0.5);
                (centre, head, label)
            }
            Some(toward) => {
                // At the edge: its badge, a chevron beyond it the way to turn, how far inside it.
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
        badge(ui, &kind.icon, centre, ARROW_R, mark);
        ui.text(label, &far, &words);
    }
}

/// BonusIcons.Draw: a dark disc, a ring in the kind's mark and its glyph on the 64-unit
/// square (filled shapes drawn as their outlines: the UI fills no paths).
pub fn badge(ui: &mut Ui, icon: &str, centre: Vec2, radius: f32, mark: Color) {
    ui.circle(centre, radius, Color::rgba_f(15, 23, 33, 0.85));
    ui.ring(centre, radius - 1.0, 2.0, mark);
    let scale = radius * 2.0 * 0.66 / 64.0;
    let origin = centre - Vec2::splat(32.0 * scale);
    let at = |x: f32, y: f32| origin + Vec2::new(x, y) * scale;
    let stroke = |ui: &mut Ui, d: &str, w: f32| {
        for run in svg_path(d) {
            let pts: Vec<Vec2> = run.iter().map(|p| at(p.x, p.y)).collect();
            ui.polyline(&pts, (w * scale).max(1.0), mark, false);
        }
    };
    match icon {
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

/// A token of an SVG path: a command letter or a number.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Tok {
    Cmd(char),
    Num(f32),
}

/// An SVG path's commands and numbers (BonusIcons.Tokens).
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

/// An SVG path of absolute M, L, H, V, C and Z as runs of points, curves sampled.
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

/// The prompt 60 px under the middle (`.prompt`): what a grab or a climb would do.
pub fn draw_prompt(ui: &mut Ui, look: &UiLook, text: &str) -> Option<Rect> {
    if text.is_empty() {
        return None;
    }
    let c = ui.screen().center();
    let w = ui.screen().w;
    let style = look.hud(20.0, true).align(Align::Center).shadow(
        1.0,
        1.0,
        3.0,
        Color::rgba_f(15, 23, 33, 0.95),
    );
    let lay = ui.text_in(
        Rect::new(0.0, c.y + 60.0 - 14.0, w, 28.0),
        text,
        &style,
        VAlign::Middle,
    );
    Some(Rect::new(
        c.x - lay.width * 0.5,
        c.y + 60.0 - lay.height.max(28.0) * 0.5,
        lay.width,
        lay.height.max(28.0),
    ))
}

/// The line over a match played on past its win (ADR 0107): won, and the key that brings
/// the win's plate back for the results, a fifth of the way down, as the prompt is drawn.
pub fn draw_won_line(ui: &mut Ui, look: &UiLook, text: &str) {
    let screen = ui.screen();
    let style = look.hud(22.0, true).align(Align::Center).shadow(
        1.0,
        1.0,
        3.0,
        Color::rgba_f(15, 23, 33, 0.95),
    );
    ui.text_in(
        Rect::new(0.0, screen.h * 0.2 - 14.0, screen.w, 28.0),
        text,
        &style,
        VAlign::Middle,
    );
}

/// The warnings of shoves coming from outside the view (`seat_marks::Wedge`, Unity's
/// `SeatMarks.Draw`): each a wedge on the screen's edge in its seat's colour, filled at 0.55
/// of its alpha, its edge stroked 4 pixels wide.
pub fn draw_wedges(ui: &mut Ui, wedges: &[drawing::seat_marks::Wedge]) {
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
        // Filled in strips a pixel deep along the edge it stands on (a side or the bottom):
        // none overlaps another, so the fill keeps its alpha.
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

/// The frame rate, top-left (`.fps`).
pub fn draw_fps(ui: &mut Ui, look: &UiLook, fps: f32) {
    let style = TextStyle::new(look.sans, 13.0, Color::rgba_f(255, 255, 255, 0.75));
    ui.text(
        Vec2::new(PAD.x, 4.0),
        &format!("{} fps", fps.round() as i32),
        &style,
    );
}

/// Where the knockout feed's lines stand at their most (`knockout_feed::MAX_LINES` of them),
/// whether or not any stands now: what the Finder's marks keep clear of, so they stay put.
pub fn feed_area(ui: &mut Ui, look: &UiLook) -> Rect {
    let right = area(ui).right();
    let top = feed_top(ui, look);
    let line = ui.measure("Hg", &look.hud(18.0, true), None).y + 4.0;
    let lines = shell::knockout_feed::MAX_LINES as f32;
    Rect::new(right - FEED_WIDTH, top + 4.0, FEED_WIDTH, line * lines)
}

/// The knockout feed, right-aligned under the dials (`.feed`): the newest line at the
/// bottom, each in its ink and fading out over its last second.
pub fn draw_feed(ui: &mut Ui, look: &UiLook, lines: &[FeedLine]) {
    let right = area(ui).right();
    let mut y = feed_top(ui, look);
    let base = look.hud(18.0, true);
    for line in lines {
        let k = line.opacity();
        if k <= 0.0 {
            continue;
        }
        let ink = line.ink.map(color).unwrap_or(Color::WHITE);
        let style = faded(&base.color(ink), k);
        let size = ui.measure(&line.text, &style, Some(FEED_WIDTH - 20.0));
        let r = Rect::new(right - size.x - 20.0, y + 4.0, size.x + 20.0, size.y + 4.0);
        ui.rect(r, HUD_PLATE.fade(k), 4.0);
        ui.text_in(
            r.inset_xy(10.0, 2.0),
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
}
