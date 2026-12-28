//! What the screens hear in a frame: the pointer, the keys and the pad, and who of them listens.

use crate::bindings::KeyInput;
use crate::flow::{Flow, State};
use crate::menus::Typed;
use shoal_app::{KeyCode, PadButton};
use shoal_ui::{Nav, Vec2};

#[derive(Clone, Debug, Default)]
pub struct Heard {
    /// The pointer in physical pixels; `None` while it is the look's or outside the window.
    pub mouse: Option<(f64, f64)>,
    pub mouse_down: bool,
    pub nav: Nav,
    pub pad: PadHeard,
    pub typed: Typed,
    pub escape: bool,
    pub again: bool,
    /// The primary button held with the pointer free: a click on the world takes it.
    pub click: bool,
    pub space: bool,
    /// Lines, up positive.
    pub wheel: f32,
    /// A key's row waiting binds the first that may be bound; the pause hears its bound key.
    pub pressed: Vec<KeyInput>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PadHeard {
    pub nav: Nav,
    /// Pauses a match, leaves the pause, the settings and a replay, plays again.
    pub start: bool,
    /// One just pressed that an action can be given: the settings' gamepad page takes it.
    pub button: Option<PadButton>,
    pub family: shoal_app::PadFamily,
}

fn either(a: Nav, b: Nav) -> Nav {
    Nav {
        up: a.up || b.up,
        down: a.down || b.down,
        left: a.left || b.left,
        right: a.right || b.right,
        activate: a.activate || b.activate,
        back: a.back || b.back,
    }
}

/// The mouse buttons a key's row may hear.
const BUTTONS: [shoal_app::MouseButton; 5] = [
    shoal_app::MouseButton::Left,
    shoal_app::MouseButton::Right,
    shoal_app::MouseButton::Middle,
    shoal_app::MouseButton::Back,
    shoal_app::MouseButton::Forward,
];

/// Whether a key's row of the settings waits, and for what.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Listening {
    No,
    ForKey,
    ForButton,
}

impl Listening {
    pub fn of(flow: Option<&Flow>) -> Listening {
        let settings = flow
            .filter(|flow| matches!(flow.state(), State::Settings { .. }))
            .map(Flow::settings_menu)
            .filter(|menu| menu.rebinding.is_some());
        match settings {
            None => Listening::No,
            Some(menu) if menu.hears_pad() => Listening::ForButton,
            Some(_) => Listening::ForKey,
        }
    }
}

impl Heard {
    pub fn of(input: &shoal_app::Input) -> Heard {
        let pressed = |keys: &[KeyCode]| keys.iter().any(|k| input.pressed(*k));
        // A touchpad's tap is let go within its frame: down for this one, up the next.
        let left = input.mouse_touched(shoal_app::MouseButton::Left);
        Heard {
            mouse: if input.grabbed { None } else { input.cursor },
            mouse_down: left && !input.grabbed,
            nav: Nav {
                up: pressed(&[KeyCode::ArrowUp]),
                down: pressed(&[KeyCode::ArrowDown]),
                left: pressed(&[KeyCode::ArrowLeft]),
                right: pressed(&[KeyCode::ArrowRight]),
                activate: pressed(&[KeyCode::Enter, KeyCode::NumpadEnter]),
                back: pressed(&[KeyCode::Escape]),
            },
            pad: PadHeard {
                nav: {
                    let steps = input.pad.steps();
                    Nav {
                        up: steps.up,
                        down: steps.down,
                        left: steps.left,
                        right: steps.right,
                        activate: input.pad.pressed(PadButton::South),
                        back: input.pad.pressed(PadButton::East),
                    }
                },
                start: input.pad.pressed(PadButton::Start),
                button: crate::pad::BUTTONS
                    .into_iter()
                    .find(|b| crate::pad::bindable(*b) && input.pad.pressed(*b)),
                family: input.pad.family,
            },
            typed: Typed {
                text: input.typed.clone(),
                backspace: input.backspace,
            },
            escape: pressed(&[KeyCode::Escape]),
            again: pressed(&[KeyCode::KeyR]),
            click: left && !input.grabbed,
            space: pressed(&[KeyCode::Space]),
            wheel: input.scroll,
            pressed: {
                let mut pressed: Vec<KeyInput> = input.pressed_keys().map(KeyInput::Key).collect();
                // Several at once (rare): the same one each run.
                pressed.sort_by_key(|k| format!("{k:?}"));
                pressed.extend(
                    BUTTONS
                        .iter()
                        .filter(|b| input.mouse_pressed(**b))
                        .map(|b| KeyInput::Mouse(*b)),
                );
                pressed
            },
        }
    }

    /// The keys' moves and the pad's.
    pub(super) fn moves(&self) -> Nav {
        either(self.nav, self.pad.nav)
    }

    /// Any of an action's keys.
    pub(super) fn any_of(&self, keys: &[KeyInput]) -> bool {
        self.pressed.iter().any(|key| keys.contains(key))
    }

    /// Any key but the system's and the F-keys, a mouse's button or a pad's.
    pub(super) fn skips(&self) -> bool {
        self.escape
            || self.space
            || self.nav.activate
            || self.pad.start
            || self.pad.nav.activate
            || self.pad.button.is_some()
            || self
                .pressed
                .iter()
                .any(|key| key.bindable() && !is_tool(*key))
    }

    /// For the screen up; while a key's row waits, only Back reaches it.
    pub(super) fn input(
        &self,
        state: Option<State>,
        listening: Listening,
        scale: f32,
    ) -> shoal_ui::Input {
        let mut nav = self.nav;
        match state {
            // A replay's own buttons are heard by its screen, its plate's by the keys alone.
            Some(State::Replaying) => {}
            Some(State::Paused | State::Settings { .. }) => {
                nav = self.moves();
                nav.back |= self.pad.start;
            }
            // The plates' buttons stand in a row, which the focus goes along as down a column.
            Some(State::Playing | State::Results | State::Making { rematch: true }) => {
                let moves = self.moves();
                nav = Nav {
                    up: moves.up || moves.left,
                    down: moves.down || moves.right,
                    left: false,
                    right: false,
                    ..moves
                };
            }
            _ => nav = self.moves(),
        }
        let back = |back: bool| Nav {
            back,
            ..Nav::default()
        };
        shoal_ui::Input {
            mouse: self
                .mouse
                .map(|(x, y)| Vec2::new(x as f32, y as f32) / scale),
            mouse_down: self.mouse_down && listening == Listening::No,
            nav: match listening {
                Listening::No => nav,
                Listening::ForKey => back(nav.back),
                // A pad's row hears B as a button to give: Start and Escape are its ways out.
                Listening::ForButton => back(self.nav.back || self.pad.start),
            },
        }
    }
}

/// The report's, the buffers' and the window's own.
fn is_tool(key: KeyInput) -> bool {
    use KeyCode::{F1, F10, F11, F12, F2, F3, F4, F5, F6, F7, F8, F9};
    let tools = [F1, F2, F3, F4, F5, F6, F7, F8, F9, F10, F11, F12];
    tools.iter().any(|tool| key == KeyInput::Key(*tool))
}
