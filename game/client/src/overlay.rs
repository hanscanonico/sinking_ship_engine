//! What is drawn over the frame (the shell's screens on `shoal_ui`): the screens of the
//! flow's state — the main menu (baking while a match is made), the credits, the settings,
//! the pause, the out plate and the results — over the HUD of the tick shown and the
//! knockout feed. The match thread makes the match's models (ADR 0007), the flow keeps the
//! rest; this only draws them and gives back what was pressed, as the flow's [`Press`]es.
//! The UI is built on the CPU ([`Overlay::build`]); its renderer is made on the first frame
//! drawn, for the target's format.

use crate::bindings::KeyInput;
use crate::flow::{Flow, Press, State};
use crate::hud;
use crate::match_loop::Shown;
use crate::menus::{self, MenuView, Screen, Typed};
use crate::results::{self, ResultsView};
use crate::ui_look::{self, UiLook};
use shell::match_results::{ResultsModel, ResultsPress};
use shoal_app::KeyCode;
use shoal_render::OverlayTarget;
use shoal_ui::{DrawList, Nav, UiContext, UiRenderer, Vec2};

/// What the keys and the pointer said this frame, as the screens hear them.
#[derive(Clone, Debug, Default)]
pub struct Heard {
    /// The pointer in physical pixels; `None` while it is the look's or outside the window.
    pub mouse: Option<(f64, f64)>,
    /// The primary button is held.
    pub mouse_down: bool,
    /// Arrows, Enter, Escape.
    pub nav: Nav,
    /// Text typed (the seed's field).
    pub typed: Typed,
    /// The pause key (Escape) was pressed.
    pub escape: bool,
    /// The again key (R) was pressed.
    pub again: bool,
    /// The quit key (Q) was pressed.
    pub quit: bool,
    /// The primary button is held with the pointer free: a click on the world takes it.
    pub click: bool,
    /// The keys and mouse buttons pressed this frame: a key's row waiting binds the first
    /// that may be bound, and the pause answers to its key as bound.
    pub pressed: Vec<KeyInput>,
}

/// The mouse buttons a key's row may hear.
const BUTTONS: [shoal_app::MouseButton; 5] = [
    shoal_app::MouseButton::Left,
    shoal_app::MouseButton::Right,
    shoal_app::MouseButton::Middle,
    shoal_app::MouseButton::Back,
    shoal_app::MouseButton::Forward,
];

impl Heard {
    /// What the window's input says this frame.
    #[allow(dead_code)] // Read each frame once main.rs draws the flow's screens.
    pub fn of(input: &shoal_app::Input) -> Heard {
        let pressed = |keys: &[KeyCode]| keys.iter().any(|k| input.pressed(*k));
        let left = input.mouse(shoal_app::MouseButton::Left);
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
            typed: Typed {
                text: input.typed.clone(),
                backspace: input.backspace,
            },
            escape: pressed(&[KeyCode::Escape]),
            again: pressed(&[KeyCode::KeyR]),
            quit: pressed(&[KeyCode::KeyQ]),
            click: left && !input.grabbed,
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
}

/// What a frame's overlay is drawn from.
pub struct View<'a> {
    /// The game's flow; `None` draws the match's HUD and feed alone (a shot).
    pub flow: Option<&'a Flow>,
    /// The match shown, if any.
    pub shown: Option<&'a Shown>,
    /// The keys and the pointer.
    pub heard: &'a Heard,
    /// The frame rate, for the readout where the settings show it.
    pub fps: Option<f32>,
}

/// Which screen holds the focus, so a newly opened one gives it to its first button.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Up {
    Menu,
    Credits,
    Settings,
    Pause,
    Results,
    Out,
}

pub struct Overlay {
    ctx: UiContext,
    look: UiLook,
    gpu: Option<UiRenderer>,
    up: Option<Up>,
    credits_scroll: f32,
    /// The screen's size in the UI's logical pixels at the last frame.
    screen: (f32, f32),
}

impl Overlay {
    /// The last frame's words and where to press each, as fractions of the window across
    /// and down: what a playtest's `press` looks through.
    pub fn labels(&self) -> Vec<(String, (f64, f64), bool)> {
        let (w, h) = self.screen;
        if w <= 0.0 || h <= 0.0 {
            return Vec::new();
        }
        self.ctx
            .labels()
            .into_iter()
            .map(|l| {
                let c = l.rect.center();
                (
                    l.text,
                    (f64::from(c.x / w), f64::from(c.y / h)),
                    l.pressable,
                )
            })
            .collect()
    }

    pub fn new() -> Self {
        let (ctx, look) = UiLook::context().unwrap_or_else(|e| panic!("the UI's fonts: {e:?}"));
        Self {
            ctx,
            look,
            gpu: None,
            up: None,
            credits_scroll: 0.0,
            screen: (0.0, 0.0),
        }
    }

    /// The HUD and the feed of a match shown, over the frame, and no screen (a shot).
    pub fn draw(&mut self, target: &mut OverlayTarget, shown: Option<&Shown>) {
        let heard = Heard::default();
        let view = View {
            flow: None,
            shown,
            heard: &heard,
            fps: None,
        };
        self.screens(target, &view);
    }

    /// The flow's screens over the HUD and the feed, over the frame; returns what was
    /// pressed, for `Flow::press`.
    pub fn screens(&mut self, target: &mut OverlayTarget, view: &View) -> Vec<Press> {
        let (list, presses) = self.build([target.size.0, target.size.1], view);
        let gpu = self
            .gpu
            .get_or_insert_with(|| UiRenderer::new(target.device, target.format));
        gpu.render(
            target.device,
            target.queue,
            target.encoder,
            target.view,
            &mut self.ctx,
            &list,
        );
        presses
    }

    /// The overlay of a frame `size` physical pixels big, built on the CPU, and what was
    /// pressed on it.
    pub fn build(&mut self, size: [u32; 2], view: &View) -> (DrawList, Vec<Press>) {
        let scale = ui_look::ui_scale(size);
        let heard = view.heard;
        let up = view.flow.and_then(screen_up);
        if up != self.up {
            self.up = up;
            let focus = match up {
                Some(Up::Menu) => Some(menus::first_focus(Screen::MainMenu)),
                Some(Up::Credits) => Some(menus::first_focus(Screen::Credits)),
                Some(Up::Settings) => Some(menus::first_focus(Screen::Settings)),
                Some(Up::Pause) => Some(menus::first_focus(Screen::Pause)),
                Some(Up::Results) => Some(results::button_id(ResultsPress::Again)),
                Some(Up::Out) => Some(results::out_button_id(ResultsPress::Pause)),
                None => None,
            };
            self.ctx.set_focus(focus);
            if up == Some(Up::Credits) {
                self.credits_scroll = 0.0;
            }
        }
        // While a key's row waits, the key or click heard is the row's, not the screen's:
        // only Back (Escape) still reaches it, to stop the wait.
        let listening = view.flow.is_some_and(|flow| {
            matches!(flow.state(), State::Settings { .. })
                && flow.settings_menu().rebinding.is_some()
        });
        let input = shoal_ui::Input {
            mouse: heard
                .mouse
                .map(|(x, y)| Vec2::new(x as f32, y as f32) / scale),
            mouse_down: heard.mouse_down && !listening,
            nav: if listening {
                Nav {
                    back: heard.nav.back,
                    ..Nav::default()
                }
            } else {
                heard.nav
            },
        };
        let look = &self.look;
        let mut ui = self.ctx.begin(size, scale, input);
        let screen = ui.screen();
        self.screen = (screen.w, screen.h);
        let mut presses = Vec::new();

        // The match's HUD and feed, under every screen of it.
        if let Some(shown) = view.shown {
            if view.flow.is_none_or(Flow::in_match) {
                if let Some(model) = &shown.now.hud {
                    hud::draw_hud(&mut ui, look, model);
                }
                hud::draw_feed(&mut ui, look, &shown.now.feed);
            }
        }
        if let (Some(fps), Some(flow)) = (view.fps, view.flow) {
            if flow.settings().show_fps {
                hud::draw_fps(&mut ui, look, fps);
            }
        }

        if let Some(flow) = view.flow {
            let lang = flow.lang();
            let screen = flow.results_screen();
            let now = flow.now();
            let baking = flow.baking();
            match flow.state() {
                State::Menu | State::Making { rematch: false } => {
                    let menu_view = MenuView {
                        version: shell::menu_text::version(env!("CARGO_PKG_VERSION")),
                        typed: heard.typed.clone(),
                    };
                    presses.extend(
                        menus::draw_main_menu(&mut ui, look, lang, flow.menu(), &menu_view)
                            .into_iter()
                            .map(Press::Menu),
                    );
                }
                State::Credits => {
                    if menus::draw_credits(
                        &mut ui,
                        look,
                        lang,
                        flow.credits(),
                        &mut self.credits_scroll,
                    ) {
                        presses.push(Press::CreditsBack);
                    }
                }
                State::Settings { .. } => {
                    let keys = flow.keys();
                    let controls = flow.settings_menu().controls(
                        lang,
                        flow.settings(),
                        &|action| keys.word(action).to_string(),
                        &|action| lang.t(menus::key_title(action)),
                    );
                    if let Some(input) =
                        menus::draw_settings(&mut ui, look, lang, flow.settings_menu(), &controls)
                    {
                        presses.push(Press::Settings(input));
                    }
                    if listening {
                        if let Some(key) = heard.pressed.iter().find(|k| k.bindable()) {
                            presses.push(Press::Bind(*key));
                        }
                    }
                }
                State::Paused => {
                    if let Some(choice) =
                        menus::draw_pause(&mut ui, look, lang, &flow.pause_model())
                    {
                        presses.push(Press::Pause(choice));
                    }
                }
                State::Playing => {
                    if let (true, Some(model)) = (screen.out_up(), flow.out()) {
                        let ready = screen.ready(now);
                        if let Some(press) =
                            results::draw_out_plate(&mut ui, look, lang, model, ready, baking)
                        {
                            presses.push(Press::Results(press));
                        }
                    }
                    let pause = flow.bindings().keys_of("pause");
                    if heard.escape || heard.pressed.iter().any(|k| pause.contains(k)) {
                        presses.push(Press::PauseKey);
                    } else if heard.click {
                        presses.push(Press::Click);
                    }
                    keys(heard, &mut presses);
                }
                State::Results | State::Making { rematch: true } => {
                    if let (true, Some(model)) = (screen.shown(), flow.results()) {
                        let shown: std::borrow::Cow<ResultsModel> = if baking {
                            let mut working = (**model).clone();
                            working.hint = lang.t(shell::match_results::WORKING);
                            std::borrow::Cow::Owned(working)
                        } else {
                            std::borrow::Cow::Borrowed(model)
                        };
                        let results_view = ResultsView {
                            seed: flow
                                .config()
                                .map(|c| results::seed_line(lang, c.match_seed.max(0) as u64))
                                .unwrap_or_default(),
                            ready: screen.ready(now),
                            baking,
                            replay_playable: false,
                        };
                        if let Some(press) =
                            results::draw_results(&mut ui, look, lang, &shown, &results_view)
                        {
                            presses.push(Press::Results(press));
                        }
                    }
                    keys(heard, &mut presses);
                }
            }
        }
        (ui.finish(), presses)
    }
}

/// The results' keys that are not the UI's: R plays again, Q quits.
fn keys(heard: &Heard, presses: &mut Vec<Press>) {
    if heard.again {
        presses.push(Press::Results(ResultsPress::Again));
    }
    if heard.quit {
        presses.push(Press::Results(ResultsPress::Quit));
    }
}

/// The screen holding the focus in a flow's state.
fn screen_up(flow: &Flow) -> Option<Up> {
    match flow.state() {
        State::Menu | State::Making { rematch: false } => Some(Up::Menu),
        State::Credits => Some(Up::Credits),
        State::Settings { .. } => Some(Up::Settings),
        State::Paused => Some(Up::Pause),
        State::Results | State::Making { rematch: true } => {
            flow.results_screen().shown().then_some(Up::Results)
        }
        State::Playing => flow.results_screen().out_up().then_some(Up::Out),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::flow::{Effect, Setup};
    use shell::main_menu::MenuInput;
    use shell::pause_menu::PauseChoice;
    use std::path::PathBuf;

    const SIZE: [u32; 2] = [1600, 900];

    fn flow() -> (Flow, PathBuf) {
        let folder =
            std::env::temp_dir().join(format!("last_one_dry-overlay-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        let flow = Flow::new(Setup {
            data_root: PathBuf::from(bots::data_root()),
            settings_folder: folder.clone(),
            credits: crate::flow::credits_register(),
            seed: 3,
        })
        .expect("the flow");
        (flow, folder)
    }

    fn build(overlay: &mut Overlay, flow: &Flow, heard: &Heard) -> (DrawList, Vec<Press>) {
        overlay.build(
            SIZE,
            &View {
                flow: Some(flow),
                shown: None,
                heard,
                fps: Some(60.0),
            },
        )
    }

    #[test]
    fn each_screen_is_drawn_and_heard_on_the_cpu() {
        let (mut flow, folder) = flow();
        let mut overlay = Overlay::new();
        let quiet = Heard::default();
        let enter = Heard {
            nav: Nav {
                activate: true,
                ..Nav::default()
            },
            ..Heard::default()
        };
        let escape = Heard {
            nav: Nav {
                back: true,
                ..Nav::default()
            },
            escape: true,
            ..Heard::default()
        };

        // The menu opens with Play focused: Enter plays.
        let (list, presses) = build(&mut overlay, &flow, &quiet);
        assert!(!list.vertices.is_empty(), "the menu is drawn");
        assert!(presses.is_empty());
        let (_, presses) = build(&mut overlay, &flow, &enter);
        assert_eq!(presses, [Press::Menu(MenuInput::Play)]);
        for press in presses {
            flow.press(press);
        }
        assert_eq!(flow.state(), State::Making { rematch: false });
        let (list, _) = build(&mut overlay, &flow, &quiet);
        assert!(!list.vertices.is_empty(), "the menu baking");

        // Played: Esc is the pause key; on the pause it is Resume.
        flow.made(Ok(()));
        let (_, presses) = build(&mut overlay, &flow, &escape);
        assert_eq!(presses, [Press::PauseKey]);
        let effects = flow.press(Press::PauseKey);
        assert!(effects
            .iter()
            .any(|e| matches!(e, Effect::PauseMatch(true))));
        let (list, _) = build(&mut overlay, &flow, &quiet);
        assert!(!list.vertices.is_empty(), "the pause is drawn");
        let (_, presses) = build(&mut overlay, &flow, &escape);
        assert_eq!(presses, [Press::Pause(PauseChoice::Resume)]);

        // The settings over the pause, and Back.
        flow.press(Press::Pause(PauseChoice::Settings));
        let (list, _) = build(&mut overlay, &flow, &quiet);
        assert!(!list.vertices.is_empty(), "the settings are drawn");
        let (_, presses) = build(&mut overlay, &flow, &escape);
        assert!(matches!(presses[..], [Press::Settings(_)]));
        let _ = std::fs::remove_dir_all(&folder);
    }
}
