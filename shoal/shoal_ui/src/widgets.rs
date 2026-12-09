//! Menu widgets: button, slider, toggle and a selectable list, driven by a plain [`Input`]
//! the application fills each frame. Keyboard/gamepad focus moves through every focusable
//! widget in the order they were drawn last frame (up/down), `activate` presses the focused
//! one, left/right step a focused slider.

use std::collections::HashMap;

use glam::Vec2;

use crate::geom::{Color, Rect};
use crate::text::{Align, TextStyle, VAlign};
use crate::ui::Ui;

/// A widget's identity across frames.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Id(pub u64);

impl Id {
    /// Holds the mouse while a press that began on no widget lasts.
    pub const BACKGROUND: Id = Id(0);

    /// FNV-1a of the name.
    pub fn new(name: &str) -> Id {
        let mut h: u64 = 0xcbf2_9ce4_8422_2325;
        for b in name.bytes() {
            h ^= b as u64;
            h = h.wrapping_mul(0x0100_0000_01b3);
        }
        Id(h)
    }

    /// A child id, for widgets made in a loop.
    pub fn with(self, n: u64) -> Id {
        let mut h = self.0 ^ n.wrapping_mul(0x9e37_79b9_7f4a_7c15);
        h ^= h >> 33;
        h = h.wrapping_mul(0xff51_afd7_ed55_8ccd);
        h ^= h >> 33;
        Id(h)
    }
}

impl From<&str> for Id {
    fn from(s: &str) -> Id {
        Id::new(s)
    }
}

/// Navigation presses this frame (edges, not held state), from keys or a pad.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Nav {
    pub up: bool,
    pub down: bool,
    pub left: bool,
    pub right: bool,
    /// Enter / Space / pad A.
    pub activate: bool,
    /// Escape / pad B: the UI only reports it.
    pub back: bool,
}

/// What the application tells the UI each frame.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Input {
    /// The pointer in logical pixels; `None` when it is outside the window.
    pub mouse: Option<Vec2>,
    /// The primary button is held.
    pub mouse_down: bool,
    pub nav: Nav,
}

/// What a widget did this frame.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Response {
    pub hovered: bool,
    /// Pressed and still held (the mouse went down on it).
    pub held: bool,
    /// Released over it after being pressed on it, or activated while focused.
    pub clicked: bool,
    pub focused: bool,
    /// Its value changed (slider, toggle, list).
    pub changed: bool,
}

#[derive(Default, Debug)]
pub(crate) struct WidgetMemory {
    prev_down: bool,
    pub(crate) active: Option<Id>,
    pub(crate) focused: Option<Id>,
    /// The focusable widget under the pointer this frame.
    pub(crate) hovered: Option<Id>,
    /// Focus visuals are shown after keyboard navigation, hidden after a click.
    pub(crate) show_focus: bool,
    order: Vec<Id>,
    prev_order: Vec<Id>,
    /// A focused list that wants up/down this frame: (list, can go up, can go down).
    capture: Option<(Id, bool, bool)>,
    pub(crate) nav_captured_by: Option<Id>,
    scroll: HashMap<Id, f32>,
    /// The texts drawn this frame and the last, with their boxes (for [`crate::UiContext::labels`]).
    pub(crate) texts: Vec<(String, Rect)>,
    pub(crate) prev_texts: Vec<(String, Rect)>,
    /// The rects of the widgets that took the pointer, this frame and the last.
    pub(crate) hits: Vec<Rect>,
    pub(crate) prev_hits: Vec<Rect>,
}

impl WidgetMemory {
    /// Frame start: mouse edges, and focus moved by up/down. Returns (pressed, released).
    pub(crate) fn begin(&mut self, input: &Input) -> (bool, bool) {
        let pressed = input.mouse_down && !self.prev_down;
        let released = !input.mouse_down && self.prev_down;
        self.prev_down = input.mouse_down;
        self.prev_order = std::mem::take(&mut self.order);
        self.prev_texts = std::mem::take(&mut self.texts);
        self.prev_hits = std::mem::take(&mut self.hits);
        self.hovered = None;
        self.nav_captured_by = None;
        let capture = self.capture.take();
        let nav = input.nav;
        if nav.up || nav.down || nav.left || nav.right || nav.activate {
            self.show_focus = true;
        }
        if pressed {
            self.show_focus = false;
        }
        if nav.up != nav.down {
            match capture {
                Some((id, can_up, can_down))
                    if self.focused == Some(id)
                        && ((nav.up && can_up) || (nav.down && can_down)) =>
                {
                    self.nav_captured_by = Some(id);
                }
                _ => self.move_focus(if nav.down { 1 } else { -1 }),
            }
        }
        (pressed, released)
    }

    fn move_focus(&mut self, step: i32) {
        let n = self.prev_order.len() as i32;
        if n == 0 {
            return;
        }
        let at = self
            .focused
            .and_then(|f| self.prev_order.iter().position(|&i| i == f));
        let next = match at {
            Some(i) => (i as i32 + step).rem_euclid(n),
            None if step > 0 => 0,
            None => n - 1,
        };
        self.focused = Some(self.prev_order[next as usize]);
    }

    pub(crate) fn end(&mut self, input: &Input, pressed: bool, released: bool) {
        if released || !input.mouse_down {
            self.active = None;
        } else if pressed && self.active.is_none() {
            // Pressed on no widget: until release, nothing else lights up or takes the press.
            self.active = Some(Id::BACKGROUND);
        }
        // Focus on a widget that was not drawn this frame is lost.
        if let Some(f) = self.focused {
            if !self.order.contains(&f) {
                self.focused = None;
            }
        }
    }
}

// ---- styles ----

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ButtonStyle {
    pub text: TextStyle,
    pub text_hover: Color,
    pub fill: Color,
    pub fill_hover: Color,
    pub fill_held: Color,
    pub border: Color,
    pub border_hover: Color,
    pub border_focus: Color,
    pub border_width: f32,
    pub radius: f32,
}

impl ButtonStyle {
    /// Plain dark buttons with the text style's colour.
    pub fn new(text: TextStyle) -> Self {
        Self {
            text: text.align(Align::Center),
            text_hover: text.color,
            fill: Color::rgb(40, 44, 52),
            fill_hover: Color::rgb(58, 64, 76),
            fill_held: Color::rgb(28, 30, 36),
            border: Color::rgb(80, 86, 98),
            border_hover: Color::rgb(140, 146, 160),
            border_focus: Color::rgb(230, 230, 240),
            border_width: 1.0,
            radius: 3.0,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SliderStyle {
    pub track: Color,
    pub track_border: Color,
    pub fill: Color,
    pub knob: Color,
    pub knob_border: Color,
    pub focus: Color,
    pub track_height: f32,
    pub knob_radius: f32,
}

impl Default for SliderStyle {
    fn default() -> Self {
        Self {
            track: Color::rgb(30, 32, 38),
            track_border: Color::rgb(80, 86, 98),
            fill: Color::rgb(120, 130, 150),
            knob: Color::rgb(220, 222, 230),
            knob_border: Color::rgb(255, 255, 255),
            focus: Color::rgb(255, 255, 255),
            track_height: 6.0,
            knob_radius: 9.0,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ToggleStyle {
    pub text: TextStyle,
    pub box_size: f32,
    pub fill: Color,
    pub border: Color,
    pub border_hover: Color,
    pub focus: Color,
    pub check: Color,
    pub radius: f32,
    pub gap: f32,
}

impl ToggleStyle {
    pub fn new(text: TextStyle) -> Self {
        Self {
            box_size: 22.0,
            fill: Color::rgb(30, 32, 38),
            border: Color::rgb(80, 86, 98),
            border_hover: Color::rgb(140, 146, 160),
            focus: Color::rgb(230, 230, 240),
            check: text.color,
            radius: 3.0,
            gap: 8.0,
            text,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ListStyle {
    pub text: TextStyle,
    pub row_height: f32,
    pub padding: f32,
    pub fill: Color,
    pub row_hover: Color,
    pub row_selected: Color,
    pub text_selected: Color,
    pub border: Color,
    pub focus: Color,
    pub radius: f32,
}

impl ListStyle {
    pub fn new(text: TextStyle) -> Self {
        Self {
            row_height: text.size * 1.8,
            padding: 10.0,
            fill: Color::rgba_f(0, 0, 0, 0.3),
            row_hover: Color::rgba_f(255, 255, 255, 0.06),
            row_selected: Color::rgba_f(255, 255, 255, 0.14),
            text_selected: text.color,
            border: Color::rgba_f(255, 255, 255, 0.2),
            focus: Color::rgb(230, 230, 240),
            radius: 3.0,
            text,
        }
    }
}

/// What a list did: its row response and the row activated (clicked, or Enter on it).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ListResponse {
    pub response: Response,
    pub activated: Option<usize>,
}

impl<'a> Ui<'a> {
    /// Hover, press and click logic for a widget in `rect`; `focusable` puts it in the
    /// keyboard order.
    pub fn interact(&mut self, id: Id, rect: Rect, focusable: bool) -> Response {
        let clip = self.clip_rect();
        let m = &mut self.ctx.mem;
        m.hits.push(rect);
        if focusable {
            m.order.push(id);
        }
        let over = self
            .input
            .mouse
            .is_some_and(|p| rect.contains(p) && clip.contains(p));
        let hovered = over && (m.active.is_none() || m.active == Some(id));
        if hovered && focusable {
            m.hovered = Some(id);
        }
        if hovered && self.pressed {
            m.active = Some(id);
            if focusable {
                m.focused = Some(id);
            }
        }
        let held = m.active == Some(id) && self.input.mouse_down;
        let focused = m.focused == Some(id);
        let mut clicked = self.released && m.active == Some(id) && over;
        if focused && self.input.nav.activate {
            clicked = true;
        }
        Response {
            hovered,
            held,
            clicked,
            focused,
            changed: false,
        }
    }

    /// Whether focus should be drawn (it was moved by keys, not by the mouse).
    pub fn show_focus(&self) -> bool {
        self.ctx.mem.show_focus
    }

    /// A push button with a centred label.
    pub fn button(
        &mut self,
        id: impl Into<Id>,
        rect: Rect,
        label: &str,
        style: &ButtonStyle,
    ) -> Response {
        let r = self.interact(id.into(), rect, true);
        let fill = if r.held {
            style.fill_held
        } else if r.hovered {
            style.fill_hover
        } else {
            style.fill
        };
        let lit = r.hovered || (r.focused && self.show_focus());
        let border = if r.focused && self.show_focus() {
            style.border_focus
        } else if r.hovered {
            style.border_hover
        } else {
            style.border
        };
        self.panel(rect, fill, border, style.border_width, style.radius);
        let text = style.text.color(if lit {
            style.text_hover
        } else {
            style.text.color
        });
        self.text_in(rect, label, &text, VAlign::Middle);
        r
    }

    /// A horizontal slider over `rect` setting `value` in `min..=max`, snapped to `step`
    /// (0 for none). Left/right step it while focused (by a twentieth when `step` is 0).
    #[allow(clippy::too_many_arguments)]
    pub fn slider(
        &mut self,
        id: impl Into<Id>,
        rect: Rect,
        value: &mut f32,
        min: f32,
        max: f32,
        step: f32,
        style: &SliderStyle,
    ) -> Response {
        let id = id.into();
        let mut r = self.interact(id, rect, true);
        r.clicked = false;
        let old = *value;
        let span = (max - min).max(1e-9);
        let inner = rect.inset_xy(style.knob_radius, 0.0);
        if r.held {
            if let Some(p) = self.input.mouse {
                let t = ((p.x - inner.x) / inner.w.max(1e-6)).clamp(0.0, 1.0);
                *value = min + t * span;
            }
        }
        if r.focused {
            let k = if step > 0.0 { step } else { span / 20.0 };
            if self.input.nav.left {
                *value -= k;
            }
            if self.input.nav.right {
                *value += k;
            }
        }
        if step > 0.0 {
            *value = min + ((*value - min) / step).round() * step;
        }
        *value = value.clamp(min.min(max), max.max(min));
        r.changed = *value != old;

        let t = ((*value - min) / span).clamp(0.0, 1.0);
        let cy = rect.center().y;
        let track = Rect::new(
            inner.x,
            cy - style.track_height * 0.5,
            inner.w,
            style.track_height,
        );
        let rr = style.track_height * 0.5;
        self.panel(track, style.track, style.track_border, 1.0, rr);
        let kx = inner.x + inner.w * t;
        self.rect(
            Rect::new(track.x, track.y, kx - track.x, track.h),
            style.fill,
            rr,
        );
        let knob = Vec2::new(kx, cy);
        self.circle(knob, style.knob_radius, style.knob);
        if r.focused && self.show_focus() {
            self.ring(knob, style.knob_radius + 3.0, 2.0, style.focus);
        } else if r.hovered || r.held {
            self.ring(knob, style.knob_radius - 0.75, 1.5, style.knob_border);
        }
        r
    }

    /// A checkbox and its label; clicking either (or activating it) flips `value`.
    pub fn toggle(
        &mut self,
        id: impl Into<Id>,
        rect: Rect,
        value: &mut bool,
        label: &str,
        style: &ToggleStyle,
    ) -> Response {
        let mut r = self.interact(id.into(), rect, true);
        if r.clicked {
            *value = !*value;
            r.changed = true;
        }
        let b = style.box_size;
        let bx = Rect::new(rect.x, rect.center().y - b * 0.5, b, b);
        let border = if r.focused && self.show_focus() {
            style.focus
        } else if r.hovered {
            style.border_hover
        } else {
            style.border
        };
        self.panel(bx, style.fill, border, 1.0, style.radius);
        if *value {
            let p = |x: f32, y: f32| Vec2::new(bx.x + x * b, bx.y + y * b);
            let w = (b * 0.12).max(1.5);
            self.line(p(0.25, 0.52), p(0.43, 0.70), w, style.check);
            self.line(p(0.43, 0.70), p(0.76, 0.32), w, style.check);
        }
        let label_rect = Rect::new(
            bx.right() + style.gap,
            rect.y,
            (rect.right() - bx.right() - style.gap).max(0.0),
            rect.h,
        );
        self.text_in(
            label_rect,
            label,
            &style.text.align(Align::Left),
            VAlign::Middle,
        );
        r
    }

    /// A list of rows to pick from, clipped to `rect` and scrolled to keep the selection in
    /// view. While focused, up/down move the selection (and focus leaves past either end).
    pub fn list(
        &mut self,
        id: impl Into<Id>,
        rect: Rect,
        items: &[&str],
        selected: &mut usize,
        style: &ListStyle,
    ) -> ListResponse {
        let id = id.into();
        let n = items.len();
        let mut r = self.interact(id, rect, true);
        r.clicked = false;
        let old = *selected;
        if n > 0 {
            *selected = (*selected).min(n - 1);
        }
        let nav = self.input.nav;
        let mut activated = None;
        if self.ctx.mem.nav_captured_by == Some(id) {
            if nav.up && *selected > 0 {
                *selected -= 1;
            }
            if nav.down && *selected + 1 < n {
                *selected += 1;
            }
        }
        if r.focused && nav.activate && n > 0 {
            activated = Some(*selected);
        }

        // Scroll so the selection shows.
        let rh = style.row_height;
        let content = rh * n as f32;
        let max_scroll = (content - rect.h).max(0.0);
        let mut scroll = self.ctx.mem.scroll.get(&id).copied().unwrap_or(0.0);
        let top = *selected as f32 * rh;
        if top < scroll {
            scroll = top;
        }
        if top + rh > scroll + rect.h {
            scroll = top + rh - rect.h;
        }
        scroll = scroll.clamp(0.0, max_scroll);

        // The row under the mouse.
        let hovered_row = self
            .input
            .mouse
            .filter(|p| rect.contains(*p))
            .and_then(|p| {
                let i = ((p.y - rect.y + scroll) / rh).floor();
                (i >= 0.0 && (i as usize) < n).then_some(i as usize)
            });
        if self.released && r.hovered && self.ctx.mem.active == Some(id) {
            if let Some(i) = hovered_row {
                *selected = i;
                activated = Some(i);
            }
        }
        if r.held {
            if let Some(i) = hovered_row {
                *selected = i;
            }
        }

        self.rect(rect, style.fill, style.radius);
        let first = (scroll / rh).floor() as usize;
        let last = (((scroll + rect.h) / rh).ceil() as usize).min(n);
        self.clip(rect, |ui| {
            for (i, item) in items.iter().enumerate().take(last).skip(first) {
                let row = Rect::new(rect.x, rect.y + i as f32 * rh - scroll, rect.w, rh);
                let (fill, color) = if i == *selected {
                    (style.row_selected, style.text_selected)
                } else if Some(i) == hovered_row && r.hovered {
                    (style.row_hover, style.text.color)
                } else {
                    (Color::TRANSPARENT, style.text.color)
                };
                ui.rect(row, fill, 0.0);
                ui.text_in(
                    row.inset_xy(style.padding, 0.0),
                    item,
                    &style.text.color(color),
                    VAlign::Middle,
                );
            }
        });
        let border = if r.focused && self.show_focus() {
            style.focus
        } else {
            style.border
        };
        self.rect_border(rect, border, style.radius, 1.0);
        self.ctx.mem.scroll.insert(id, scroll);
        if r.focused {
            self.ctx.mem.capture = Some((id, *selected > 0, *selected + 1 < n));
        }
        r.changed = *selected != old;
        ListResponse {
            response: r,
            activated,
        }
    }
}

/// Rects stacked down a column: `next()` gives each row in turn.
#[derive(Clone, Copy, Debug)]
pub struct Column {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub gap: f32,
}

impl Column {
    pub fn new(x: f32, y: f32, w: f32, gap: f32) -> Self {
        Self { x, y, w, gap }
    }

    pub fn next(&mut self, h: f32) -> Rect {
        let r = Rect::new(self.x, self.y, self.w, h);
        self.y += h + self.gap;
        r
    }

    pub fn skip(&mut self, h: f32) {
        self.y += h;
    }
}
