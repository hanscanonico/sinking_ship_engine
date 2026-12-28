//! What a script's hands hold and press: the keys, a pad, the pointer.

use shoal_app::{KeyCode, MouseButton, PadButton};

#[derive(Default)]
pub(super) struct Device {
    held_keys: Vec<KeyCode>,
    /// For this frame alone, as `typed` and `pad_taps`.
    taps: Vec<KeyCode>,
    typed: String,
    held_pad: Vec<PadButton>,
    pad_taps: Vec<PadButton>,
    /// The left's and the right's.
    sticks: [(f32, f32); 2],
    /// The script's last press was a pad's, as the hints then say.
    on_pad: bool,
    /// Pulled out this frame.
    unplugged: bool,
    pointer: Option<(f64, f64)>,
    /// Tapped this frame.
    clicked: bool,
    keyed: bool,
}

impl Device {
    /// What is pressed for a frame alone is let go.
    pub fn next_frame(&mut self) {
        self.taps.clear();
        self.typed.clear();
        self.pad_taps.clear();
        self.unplugged = false;
        self.clicked = false;
    }

    /// From the first key held, the keys drive the seat through the player's bindings.
    pub fn keyed(&self) -> bool {
        self.keyed
    }

    pub fn tap(&mut self, key: KeyCode) {
        self.on_pad = false;
        self.taps.push(key);
    }

    pub fn type_words(&mut self, words: String) {
        self.on_pad = false;
        self.typed = words;
    }

    pub fn hold_key(&mut self, key: KeyCode, down: bool) {
        self.on_pad = false;
        self.keyed = true;
        self.held_keys.retain(|k| *k != key);
        if down {
            self.held_keys.push(key);
            self.taps.push(key);
        }
    }

    pub fn tap_pad(&mut self, button: PadButton) {
        self.on_pad = true;
        self.pad_taps.push(button);
    }

    pub fn hold_pad(&mut self, button: PadButton, down: bool) {
        self.on_pad = true;
        self.keyed = true;
        self.held_pad.retain(|b| *b != button);
        if down {
            self.held_pad.push(button);
            self.pad_taps.push(button);
        }
    }

    pub fn stick(&mut self, right: bool, at: (f32, f32)) {
        self.on_pad = true;
        self.keyed = true;
        self.sticks[usize::from(right)] = at;
    }

    pub fn unplug(&mut self) {
        self.unplugged = self.on_pad;
        self.on_pad = false;
        self.held_pad.clear();
        self.sticks = [(0.0, 0.0); 2];
    }

    /// At fractions of the window.
    pub fn point(&mut self, at: (f64, f64)) {
        self.pointer = Some(at);
    }

    pub fn click(&mut self, at: (f64, f64)) {
        self.pointer = Some(at);
        self.clicked = true;
    }

    /// The window's input with these put in; `None` if there are none.
    pub fn input(
        &self,
        base: &shoal_app::Input,
        size: (u32, u32),
        grab_asked: bool,
    ) -> Option<shoal_app::Input> {
        let keys = !self.held_keys.is_empty() || !self.taps.is_empty() || !self.typed.is_empty();
        let none = !self.on_pad && !self.unplugged && !keys && self.pointer.is_none();
        if none && !self.keyed {
            return None;
        }
        let mut input = base.clone();
        if self.keyed {
            // The owner's own mouse, moved while the script plays the seat, turned its look.
            input.mouse_delta = (0.0, 0.0);
        }
        if self.unplugged {
            input.lose_pad();
        }
        for key in &self.held_keys {
            input.inject_key(*key, self.taps.contains(key));
        }
        for key in &self.taps {
            input.inject_key(*key, true);
        }
        input.typed.push_str(&self.typed);
        if let Some((x, y)) = self.pointer {
            let at = (x * f64::from(size.0), y * f64::from(size.1));
            if self.clicked {
                input.inject_tap(at, MouseButton::Left);
            } else {
                input.inject_mouse(at, None);
            }
        }
        if self.on_pad {
            // The match's or the menus' as the flow has it, whatever window has the focus.
            input.grabbed = grab_asked;
            input.inject_sticks(self.sticks[0], self.sticks[1]);
            for button in self.held_pad.iter().chain(&self.pad_taps) {
                input.inject_pad(*button, self.pad_taps.contains(button));
            }
        }
        Some(input)
    }
}
