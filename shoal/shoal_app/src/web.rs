//! The game on a page's canvas, from a worker: the page tells what is pressed and asks for frames.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::sync::Arc;

use shoal_os::time::Instant;
use shoal_render::{GpuContext, Renderer};
use wasm_bindgen::prelude::*;
use winit::event::MouseButton;
use winit::keyboard::KeyCode;

use crate::pads::{self, Pads};
use crate::page;
use crate::running::Running;
use crate::{AppConfig, Game};

pub use page::{over, photo};

/// The canvas, whose size the page tells.
#[derive(Debug, Default)]
pub struct Window(());

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Fullscreen {
    Borderless(Option<()>),
}

impl Window {
    pub fn set_fullscreen(&self, fullscreen: Option<Fullscreen>) {
        page::fullscreen(fullscreen.is_some());
    }

    /// The page has its own.
    pub fn set_title(&self, _title: &str) {}
}

pub mod fullscreen {
    use super::{Fullscreen, Window};

    /// A page has the one kind.
    pub fn exclusive(_window: &Window) -> Fullscreen {
        Fullscreen::Borderless(None)
    }
}

pub(crate) fn set_grab(_window: &Window, grab: bool) {
    page::grab(grab);
}

pub fn key_mark(key: KeyCode) -> Option<char> {
    let mark = page::key_mark(&format!("{key:?}"))?.chars().next()?;
    (!mark.is_control() && !mark.is_whitespace())
        .then(|| mark.to_uppercase().next().unwrap_or(mark))
}

/// The browser's, as `fr-FR`.
pub fn first_language() -> String {
    page::language()
}

enum Told {
    Key {
        code: KeyCode,
        down: bool,
        again: bool,
        text: String,
    },
    Button(MouseButton, bool),
    Wheel(f32),
    Cursor(Option<(f64, f64)>),
    Moved(f64, f64),
    Focus(bool),
    Size(u32, u32),
    Hidden(bool),
}

trait Shown {
    fn told(&mut self, told: Told);
    /// False once the run is over.
    fn frame(&mut self) -> bool;
}

struct Page<G: Game> {
    run: Running<G>,
    hidden: bool,
}

thread_local! {
    static SHOWN: RefCell<Option<Box<dyn Shown>>> = const { RefCell::new(None) };
    static FRAMES: Cell<u32> = const { Cell::new(0) };
}

/// Frames until the page's cover goes: the first ones may still wait for their pipelines.
const COVERED: u32 = 3;

impl<G: Game> Shown for Page<G> {
    fn told(&mut self, told: Told) {
        let input = &mut self.run.input;
        match told {
            Told::Key {
                code,
                down,
                again,
                text,
            } => {
                input.key_went(code, down, again);
                if down {
                    input.type_in(&text);
                }
            }
            Told::Button(button, down) => input.button_went(button, down),
            Told::Wheel(lines) => input.wheel(lines),
            Told::Cursor(at) => input.cursor = at,
            Told::Moved(x, y) => input.moved((x, y)),
            Told::Focus(focused) => {
                if !focused {
                    input.let_go();
                }
                self.run.focus(focused);
            }
            Told::Size(width, height) => self.run.resize(width, height),
            Told::Hidden(hidden) => {
                self.hidden = hidden;
                if hidden {
                    // The browser lets go of the screen by itself: asked for again once back.
                    self.run.screen.keep(false);
                }
                // The time hidden is not played: the first frame back is one frame long.
                self.run.last = Instant::now();
            }
        }
    }

    fn frame(&mut self) -> bool {
        if self.hidden {
            return true;
        }
        if !self.run.initialised {
            // Let go of before its first frame: the page waits there for the pipelines this made.
            self.run.begin();
            self.run.last = Instant::now();
            return true;
        }
        self.run.step();
        let failed = self.run.recover().err();
        if failed.is_none() && !self.run.exit {
            return true;
        }
        self.run.game.closing();
        page::over(&failed.map_or(String::new(), |why| why.to_string()));
        false
    }
}

/// The page asks for the frames from here on ([`page_frame`]).
pub fn run<G: Game + 'static>(
    config: AppConfig,
    game: G,
    gpu: GpuContext,
    (width, height): (u32, u32),
) {
    shoal_os::say(&format!(
        "shoal: GPU {} ({})",
        gpu.info.name, gpu.info.backend
    ));
    let made = Instant::now();
    let jobs = (config.jobs.clone()).unwrap_or_else(shoal_render::pool_per_core);
    let mut renderer = Renderer::with_config(gpu, width, height, jobs, &config.renderer);
    renderer.set_vsync(true);
    shoal_os::say(&format!("shoal: renderer made in {:.2?}", made.elapsed()));
    let mut run = Running::new(config, game);
    run.renderer = Some(renderer);
    run.window = Some(Arc::new(Window::default()));
    run.pads = Pads::open();
    SHOWN.set(Some(Box::new(Page { run, hidden: false })));
}

fn tell(told: Told) {
    SHOWN.with_borrow_mut(|shown| {
        if let Some(page) = shown {
            page.told(told);
        }
    });
}

#[wasm_bindgen]
pub fn page_frame() -> bool {
    let on = SHOWN.with_borrow_mut(|shown| shown.as_mut().is_some_and(|page| page.frame()));
    let drawn = FRAMES.get();
    FRAMES.set(drawn.saturating_add(1));
    if drawn == COVERED {
        page::shown();
    }
    on
}

/// `code` as the browser names keys, which winit follows.
#[wasm_bindgen]
pub fn page_key(code: &str, down: bool, again: bool, text: String) {
    thread_local! {
        static NAMED: HashMap<String, KeyCode> =
            KEYS.iter().map(|key| (format!("{key:?}"), *key)).collect();
    }
    if let Some(code) = NAMED.with(|named| named.get(code).copied()) {
        tell(Told::Key {
            code,
            down,
            again,
            text,
        });
    }
}

/// `button` as the browser numbers them.
#[wasm_bindgen]
pub fn page_button(button: u16, down: bool) {
    let button = match button {
        0 => MouseButton::Left,
        1 => MouseButton::Middle,
        2 => MouseButton::Right,
        3 => MouseButton::Back,
        4 => MouseButton::Forward,
        n => MouseButton::Other(n),
    };
    tell(Told::Button(button, down));
}

/// Lines, up more than nought.
#[wasm_bindgen]
pub fn page_wheel(lines: f32) {
    tell(Told::Wheel(lines));
}

/// In the canvas's own pixels.
#[wasm_bindgen]
pub fn page_cursor(x: f64, y: f64) {
    tell(Told::Cursor(Some((x, y))));
}

#[wasm_bindgen]
pub fn page_cursor_left() {
    tell(Told::Cursor(None));
}

#[wasm_bindgen]
pub fn page_moved(x: f64, y: f64) {
    tell(Told::Moved(x, y));
}

#[wasm_bindgen]
pub fn page_focus(focused: bool) {
    tell(Told::Focus(focused));
}

#[wasm_bindgen]
pub fn page_size(width: u32, height: u32) {
    tell(Told::Size(width, height));
}

#[wasm_bindgen]
pub fn page_hidden(hidden: bool) {
    tell(Told::Hidden(hidden));
}

/// The pad touched last, its buttons as the standard mapping numbers them.
#[wasm_bindgen]
pub fn page_pad(held: u32, sticks: &[f32], sony: bool) {
    pads::told(Some(pads::State {
        held,
        left: (sticks[0], sticks[1]),
        right: (sticks[2], sticks[3]),
        sony,
    }));
}

#[wasm_bindgen]
pub fn page_pad_gone() {
    pads::told(None);
}

const KEYS: &[KeyCode] = &[
    KeyCode::KeyA,
    KeyCode::KeyB,
    KeyCode::KeyC,
    KeyCode::KeyD,
    KeyCode::KeyE,
    KeyCode::KeyF,
    KeyCode::KeyG,
    KeyCode::KeyH,
    KeyCode::KeyI,
    KeyCode::KeyJ,
    KeyCode::KeyK,
    KeyCode::KeyL,
    KeyCode::KeyM,
    KeyCode::KeyN,
    KeyCode::KeyO,
    KeyCode::KeyP,
    KeyCode::KeyQ,
    KeyCode::KeyR,
    KeyCode::KeyS,
    KeyCode::KeyT,
    KeyCode::KeyU,
    KeyCode::KeyV,
    KeyCode::KeyW,
    KeyCode::KeyX,
    KeyCode::KeyY,
    KeyCode::KeyZ,
    KeyCode::Digit0,
    KeyCode::Digit1,
    KeyCode::Digit2,
    KeyCode::Digit3,
    KeyCode::Digit4,
    KeyCode::Digit5,
    KeyCode::Digit6,
    KeyCode::Digit7,
    KeyCode::Digit8,
    KeyCode::Digit9,
    KeyCode::Numpad0,
    KeyCode::Numpad1,
    KeyCode::Numpad2,
    KeyCode::Numpad3,
    KeyCode::Numpad4,
    KeyCode::Numpad5,
    KeyCode::Numpad6,
    KeyCode::Numpad7,
    KeyCode::Numpad8,
    KeyCode::Numpad9,
    KeyCode::NumpadAdd,
    KeyCode::NumpadSubtract,
    KeyCode::NumpadMultiply,
    KeyCode::NumpadDivide,
    KeyCode::NumpadDecimal,
    KeyCode::NumpadEnter,
    KeyCode::F1,
    KeyCode::F2,
    KeyCode::F3,
    KeyCode::F4,
    KeyCode::F5,
    KeyCode::F6,
    KeyCode::F7,
    KeyCode::F8,
    KeyCode::F9,
    KeyCode::F10,
    KeyCode::F11,
    KeyCode::F12,
    KeyCode::Escape,
    KeyCode::Space,
    KeyCode::Enter,
    KeyCode::Tab,
    KeyCode::Backspace,
    KeyCode::Delete,
    KeyCode::Insert,
    KeyCode::Home,
    KeyCode::End,
    KeyCode::PageUp,
    KeyCode::PageDown,
    KeyCode::CapsLock,
    KeyCode::ArrowUp,
    KeyCode::ArrowDown,
    KeyCode::ArrowLeft,
    KeyCode::ArrowRight,
    KeyCode::ShiftLeft,
    KeyCode::ShiftRight,
    KeyCode::ControlLeft,
    KeyCode::ControlRight,
    KeyCode::AltLeft,
    KeyCode::AltRight,
    KeyCode::Comma,
    KeyCode::Period,
    KeyCode::Slash,
    KeyCode::Backslash,
    KeyCode::IntlBackslash,
    KeyCode::Semicolon,
    KeyCode::Quote,
    KeyCode::Backquote,
    KeyCode::BracketLeft,
    KeyCode::BracketRight,
    KeyCode::Minus,
    KeyCode::Equal,
];
