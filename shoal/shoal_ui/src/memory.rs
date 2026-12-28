//! What the widgets are told each frame, and what they keep to the next.

use crate::geom::Rect;
use glam::Vec2;
use std::collections::HashMap;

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

    /// For widgets made in a loop.
    pub fn with(self, n: u64) -> Id {
        let mut h = self.0 ^ n.wrapping_mul(0x9e37_79b9_7f4a_7c15);
        h ^= h >> 33;
        h = h.wrapping_mul(0xff51_afd7_ed55_8ccd);
        h ^= h >> 33;
        Id(h)
    }
}

/// Edges this frame, not held state.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Nav {
    pub up: bool,
    pub down: bool,
    pub left: bool,
    pub right: bool,
    pub activate: bool,
    /// The UI only reports it.
    pub back: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Input {
    /// Logical pixels; `None` outside the window.
    pub mouse: Option<Vec2>,
    pub mouse_down: bool,
    pub nav: Nav,
}

#[derive(Default, Debug)]
pub(crate) struct WidgetMemory {
    prev_down: bool,
    pub(crate) active: Option<Id>,
    pub(crate) focused: Option<Id>,
    pub(crate) hovered: Option<Id>,
    /// Shown after keyboard navigation, hidden after a click.
    pub(crate) show_focus: bool,
    pub(crate) order: Vec<Id>,
    prev_order: Vec<Id>,
    /// A focused list that wants up/down this frame: (list, can go up, can go down).
    pub(crate) capture: Option<(Id, bool, bool)>,
    pub(crate) nav_captured_by: Option<Id>,
    pub(crate) scroll: HashMap<Id, f32>,
    /// For [`crate::UiContext::labels`].
    pub(crate) texts: Vec<(String, Rect)>,
    pub(crate) prev_texts: Vec<(String, Rect)>,
    pub(crate) hits: Vec<Rect>,
    pub(crate) prev_hits: Vec<Rect>,
}

impl WidgetMemory {
    /// Returns (pressed, released).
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
        if let Some(gone) = self.focused.filter(|f| !self.order.contains(f)) {
            // A row deleted, a button withdrawn: the focus stays where it stood in the order.
            let stood = self.prev_order.iter().position(|id| *id == gone);
            let last = self.order.len().checked_sub(1);
            self.focused = stood.zip(last).map(|(at, last)| self.order[at.min(last)]);
        }
    }
}
