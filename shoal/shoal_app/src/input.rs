//! Keyboard, mouse and pad state, read by the game once per tick and per frame.

use std::collections::HashSet;

use winit::event::{DeviceEvent, ElementState, MouseButton, WindowEvent};
use winit::keyboard::{KeyCode, PhysicalKey};

use crate::pad::{Pad, PadButton};

/// Counts in one move: fewer is a nudged desk, not a hand on the mouse.
const MOUSE_DRIFT: f64 = 4.0;

#[derive(Default, Debug, Clone)]
pub struct Input {
    down: HashSet<KeyCode>,
    pressed_tick: HashSet<KeyCode>,
    pressed_frame: HashSet<KeyCode>,
    buttons: HashSet<u8>,
    buttons_pressed_tick: HashSet<u8>,
    buttons_pressed_frame: HashSet<u8>,
    /// Raw, since the last frame; only meaningful while grabbed.
    pub mouse_delta: (f64, f64),
    pub scroll: f32,
    pub grabbed: bool,
    /// Physical pixels from the window's top-left; `None` outside it.
    pub cursor: Option<(f64, f64)>,
    /// Printable characters only, since the last frame.
    pub typed: String,
    /// Since the last frame, repeats included.
    pub backspace: bool,
    pub pad: Pad,
    /// The device last touched is the pad, not the keyboard or the mouse.
    pub on_pad: bool,
}

fn button_id(b: MouseButton) -> u8 {
    match b {
        MouseButton::Left => 0,
        MouseButton::Right => 1,
        MouseButton::Middle => 2,
        MouseButton::Back => 3,
        MouseButton::Forward => 4,
        MouseButton::Other(n) => 5u8.saturating_add(n as u8),
    }
}

impl Input {
    pub fn key(&self, k: KeyCode) -> bool {
        self.down.contains(&k)
    }
    /// Pressed since the last frame (for menus and the camera).
    pub fn pressed(&self, k: KeyCode) -> bool {
        self.pressed_frame.contains(&k)
    }
    pub fn mouse(&self, b: MouseButton) -> bool {
        self.buttons.contains(&button_id(b))
    }
    /// Pressed since the last frame (a key being bound, the menus).
    pub fn mouse_pressed(&self, b: MouseButton) -> bool {
        self.buttons_pressed_frame.contains(&button_id(b))
    }
    /// Held, or pressed and let go since the last frame: a touchpad's tap is.
    pub fn touched(&self, k: KeyCode) -> bool {
        self.key(k) || self.pressed(k)
    }
    pub fn mouse_touched(&self, b: MouseButton) -> bool {
        self.mouse(b) || self.mouse_pressed(b)
    }
    /// Since the last frame, in no order (a key being bound).
    pub fn pressed_keys(&self) -> impl Iterator<Item = KeyCode> + '_ {
        self.pressed_frame.iter().copied()
    }

    /// For a playtest script, on a copy of the frame's input: the next frame's holds it only if told.
    pub fn inject_key(&mut self, k: KeyCode, fresh: bool) {
        self.down.insert(k);
        if fresh {
            self.pressed_tick.insert(k);
            self.pressed_frame.insert(k);
        }
    }

    /// `at` in physical pixels from the window's top-left; as [`Input::inject_key`].
    pub fn inject_mouse(&mut self, at: (f64, f64), held: Option<(MouseButton, bool)>) {
        self.cursor = Some(at);
        self.grabbed = false;
        if let Some((b, fresh)) = held {
            let id = button_id(b);
            self.buttons.insert(id);
            if fresh {
                self.buttons_pressed_tick.insert(id);
                self.buttons_pressed_frame.insert(id);
            }
        }
    }

    /// As [`Input::inject_key`].
    pub fn inject_pad(&mut self, button: PadButton, fresh: bool) {
        self.pad.hold(button, fresh);
        self.on_pad = true;
    }

    /// The pad in hand pulled out: let go, and the keys and mouse the device again.
    pub fn lose_pad(&mut self) {
        self.pad.lose();
        self.on_pad = false;
    }

    /// Raw, x right, y down.
    pub fn inject_sticks(&mut self, left: (f32, f32), right: (f32, f32)) {
        self.pad.push(left, right);
        self.on_pad = true;
    }

    /// A copy that hears none of these, held or pressed.
    pub fn without(&self, keys: &[KeyCode], mice: &[MouseButton], buttons: &[PadButton]) -> Input {
        let mut left = self.clone();
        for key in keys {
            left.down.remove(key);
            left.pressed_tick.remove(key);
            left.pressed_frame.remove(key);
        }
        for id in mice.iter().map(|button| button_id(*button)) {
            left.buttons.remove(&id);
            left.buttons_pressed_tick.remove(&id);
            left.buttons_pressed_frame.remove(&id);
        }
        for button in buttons {
            left.pad.unhear(*button);
        }
        left
    }

    pub(crate) fn grab(&mut self, grab: bool) {
        if grab && !self.grabbed {
            // The button that chose Resume does not also jump.
            self.pad.forget_held();
        }
        self.grabbed = grab;
    }

    pub(crate) fn window_event(&mut self, ev: &WindowEvent) {
        match ev {
            WindowEvent::KeyboardInput { event, .. } => {
                if event.state == ElementState::Pressed {
                    self.on_pad = false;
                    if let Some(text) = &event.text {
                        self.typed.extend(text.chars().filter(|c| !c.is_control()));
                    }
                    if event.physical_key == PhysicalKey::Code(KeyCode::Backspace) {
                        self.backspace = true;
                    }
                }
                if let PhysicalKey::Code(code) = event.physical_key {
                    match event.state {
                        ElementState::Pressed => {
                            if !event.repeat {
                                self.pressed_tick.insert(code);
                                self.pressed_frame.insert(code);
                            }
                            self.down.insert(code);
                        }
                        ElementState::Released => {
                            self.down.remove(&code);
                        }
                    }
                }
            }
            WindowEvent::MouseInput { state, button, .. } => {
                let id = button_id(*button);
                match state {
                    ElementState::Pressed => {
                        self.on_pad = false;
                        self.buttons.insert(id);
                        self.buttons_pressed_tick.insert(id);
                        self.buttons_pressed_frame.insert(id);
                    }
                    ElementState::Released => {
                        self.buttons.remove(&id);
                    }
                }
            }
            WindowEvent::MouseWheel { delta, .. } => {
                self.on_pad = false;
                self.scroll += match delta {
                    winit::event::MouseScrollDelta::LineDelta(_, y) => *y,
                    winit::event::MouseScrollDelta::PixelDelta(p) => p.y as f32 / 40.0,
                };
            }
            WindowEvent::CursorMoved { position, .. } => {
                self.cursor = Some((position.x, position.y));
            }
            WindowEvent::CursorLeft { .. } => self.cursor = None,
            WindowEvent::Focused(false) => {
                self.down.clear();
                self.buttons.clear();
                self.pad.let_go();
            }
            _ => {}
        }
    }

    pub(crate) fn device_event(&mut self, ev: &DeviceEvent) {
        if let DeviceEvent::MouseMotion { delta } = ev {
            if self.grabbed {
                if delta.0.hypot(delta.1) >= MOUSE_DRIFT {
                    self.on_pad = false;
                }
                self.mouse_delta.0 += delta.0;
                self.mouse_delta.1 += delta.1;
            }
        }
    }

    pub(crate) fn end_tick(&mut self) {
        self.pressed_tick.clear();
        self.buttons_pressed_tick.clear();
    }

    pub(crate) fn end_frame(&mut self) {
        self.pressed_frame.clear();
        self.buttons_pressed_frame.clear();
        self.mouse_delta = (0.0, 0.0);
        self.scroll = 0.0;
        self.typed.clear();
        self.backspace = false;
        self.pad.end_frame();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_button_held_from_the_menu_does_nothing_in_the_match_until_pressed_anew() {
        let mut input = Input::default();
        input.pad.hold(PadButton::South, true);
        input.grab(true);
        assert!(!input.pad.held(PadButton::South));
        input.pad.hold(PadButton::South, true);
        input.grab(true);
        assert!(input.pad.held(PadButton::South), "grabbed already");
    }

    #[test]
    fn a_copy_without_some_keys_hears_the_others_alone() {
        let mut input = Input::default();
        input.inject_key(KeyCode::Space, true);
        input.inject_key(KeyCode::KeyW, true);
        input.inject_mouse((0.0, 0.0), Some((MouseButton::Right, true)));
        input.inject_pad(PadButton::South, true);
        input.inject_pad(PadButton::North, true);
        let left = input.without(
            &[KeyCode::Space],
            &[MouseButton::Right],
            &[PadButton::South],
        );
        assert!(!left.key(KeyCode::Space) && !left.pressed(KeyCode::Space));
        assert!(left.key(KeyCode::KeyW) && left.pressed(KeyCode::KeyW));
        assert!(!left.mouse(MouseButton::Right) && !left.mouse_pressed(MouseButton::Right));
        assert!(!left.pad.held(PadButton::South) && !left.pad.pressed(PadButton::South));
        assert!(left.pad.pressed(PadButton::North));
        assert!(input.pressed(KeyCode::Space), "the input itself is whole");
    }

    #[test]
    fn a_click_over_within_a_frame_is_touched_for_that_frame() {
        let mut input = Input::default();
        for state in [ElementState::Pressed, ElementState::Released] {
            input.window_event(&WindowEvent::MouseInput {
                device_id: winit::event::DeviceId::dummy(),
                state,
                button: MouseButton::Left,
            });
        }
        assert!(!input.mouse(MouseButton::Left), "let go");
        assert!(input.mouse_touched(MouseButton::Left));
        input.end_frame();
        assert!(!input.mouse_touched(MouseButton::Left));
    }

    #[test]
    fn the_windows_focus_lost_lets_the_pad_go() {
        let mut input = Input::default();
        input.inject_pad(PadButton::RightTrigger, true);
        input.inject_sticks((0.0, -1.0), (0.0, 0.0));
        input.window_event(&WindowEvent::Focused(false));
        assert!(!input.pad.held(PadButton::RightTrigger));
        assert_eq!(input.pad.left(), (0.0, 0.0));
    }

    #[test]
    fn a_pad_pulled_out_lets_go_and_says_so_for_its_frame_alone() {
        let mut input = Input::default();
        input.inject_pad(PadButton::RightTrigger, true);
        input.inject_sticks((0.0, -1.0), (0.0, 0.0));
        assert!(input.on_pad && !input.pad.lost());
        input.lose_pad();
        assert!(input.pad.lost() && !input.on_pad);
        assert!(!input.pad.held(PadButton::RightTrigger));
        assert_eq!(input.pad.left(), (0.0, 0.0));
        input.end_frame();
        assert!(!input.pad.lost());
    }
}
