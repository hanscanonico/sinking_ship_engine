//! Keyboard and mouse state, read by the game once per tick and per frame.

use std::collections::HashSet;

use winit::event::{DeviceEvent, ElementState, MouseButton, WindowEvent};
use winit::keyboard::{KeyCode, PhysicalKey};

#[derive(Default, Debug)]
pub struct Input {
    down: HashSet<KeyCode>,
    pressed_tick: HashSet<KeyCode>,
    pressed_frame: HashSet<KeyCode>,
    buttons: HashSet<u8>,
    buttons_pressed_tick: HashSet<u8>,
    /// Raw mouse motion since the last frame (only meaningful while grabbed).
    pub mouse_delta: (f64, f64),
    pub scroll: f32,
    pub grabbed: bool,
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

    pub(crate) fn window_event(&mut self, ev: &WindowEvent) {
        match ev {
            WindowEvent::KeyboardInput { event, .. } => {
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
        self.mouse_delta = (0.0, 0.0);
        self.scroll = 0.0;
    }
}
