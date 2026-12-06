//! Keyboard and mouse state, read by the game once per tick and per frame.

use std::collections::HashSet;

use winit::event::{DeviceEvent, ElementState, MouseButton, WindowEvent};
use winit::keyboard::{KeyCode, PhysicalKey};

#[derive(Default, Debug, Clone)]
pub struct Input {
    down: HashSet<KeyCode>,
    pressed_tick: HashSet<KeyCode>,
    pressed_frame: HashSet<KeyCode>,
    buttons: HashSet<u8>,
    buttons_pressed_tick: HashSet<u8>,
    buttons_pressed_frame: HashSet<u8>,
    /// Raw mouse motion since the last frame (only meaningful while grabbed).
    pub mouse_delta: (f64, f64),
    pub scroll: f32,
    pub grabbed: bool,
    /// The pointer in the window, physical pixels from its top-left; `None` when outside it.
    pub cursor: Option<(f64, f64)>,
    /// The text typed since the last frame (printable characters only), for text fields.
    pub typed: String,
    /// Backspace was pressed since the last frame (repeats included), for text fields.
    pub backspace: bool,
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
    /// Pressed since the last tick (for actions the sim reads).
    pub fn pressed_tick(&self, k: KeyCode) -> bool {
        self.pressed_tick.contains(&k)
    }
    /// Pressed since the last frame (for menus and the camera).
    pub fn pressed(&self, k: KeyCode) -> bool {
        self.pressed_frame.contains(&k)
    }
    pub fn mouse(&self, b: MouseButton) -> bool {
        self.buttons.contains(&button_id(b))
    }
    pub fn mouse_pressed_tick(&self, b: MouseButton) -> bool {
        self.buttons_pressed_tick.contains(&button_id(b))
    }
    /// Pressed since the last frame (a key being bound, the menus).
    pub fn mouse_pressed(&self, b: MouseButton) -> bool {
        self.buttons_pressed_frame.contains(&button_id(b))
    }
    /// The keys pressed since the last frame, in no order (a key being bound).
    pub fn pressed_keys(&self) -> impl Iterator<Item = KeyCode> + '_ {
        self.pressed_frame.iter().copied()
    }

    /// A key held, as the keyboard would hold it, `fresh` where it went down this frame: for
    /// a game driven by a script (a playtest), on a copy of the frame's input — the copy of the
    /// next frame holds it only if told again.
    pub fn inject_key(&mut self, k: KeyCode, fresh: bool) {
        self.down.insert(k);
        if fresh {
            self.pressed_tick.insert(k);
            self.pressed_frame.insert(k);
        }
    }

    /// The pointer put at a place in the window (physical pixels from its top-left), and a
    /// button held there (`fresh` where it went down this frame), as [`Input::inject_key`].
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

    pub(crate) fn window_event(&mut self, ev: &WindowEvent) {
        match ev {
            WindowEvent::KeyboardInput { event, .. } => {
                if event.state == ElementState::Pressed {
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
            }
            _ => {}
        }
    }

    pub(crate) fn device_event(&mut self, ev: &DeviceEvent) {
        if let DeviceEvent::MouseMotion { delta } = ev {
            if self.grabbed {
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
    }
}
