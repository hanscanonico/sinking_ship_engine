//! What is drawn over the frame (the shell's screens on `shoal_ui`): the flow's screens over the
//! HUD and the knockout feed. It only draws the models and gives back what was pressed, as the
//! flow's [`Press`]es; built on the CPU ([`Overlay::build`]), its renderer made on first draw.

use crate::bindings::KeyInput;
use crate::flow::{Flow, Press, ReplayPress, State, WatchedFrom};
use crate::hud;
use crate::match_loop::Shown;
use crate::menus::{self, MenuView, Screen, Typed};
use crate::results::{self, ResultsView};
use crate::ui_look::{self, UiLook};
use shell::match_results::{ResultsModel, ResultsPress};
use shoal_app::KeyCode;
use shoal_render::OverlayTarget;
use shoal_ui::{DrawList, Id, Nav, UiContext, UiRenderer, Vec2};
use sound::ui::UiEvent;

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
    /// Space was pressed: a replay's pause.
    pub space: bool,
    /// The mouse wheel turned this frame (lines, up positive): a list's scroll.
    pub wheel: f32,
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
    /// What the Finder of the seat looked through shows (ADR 0112), if it holds one.
    pub finder: Option<&'a crate::finder::FinderSeen>,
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
    Won,
    Replays,
    Online,
    Room,
}

pub struct Overlay {
    ctx: UiContext,
    look: UiLook,
    gpu: Option<UiRenderer>,
    /// The swimmer's frost and dark as pictures, made with the GPU's UI.
    veils: Option<crate::veil::VeilImages>,
    up: Option<Up>,
    credits_scroll: f32,
    /// The screen's size in the UI's logical pixels at the last frame.
    screen: (f32, f32),
    replays_scroll: f32,
    /// The control under the pointer and the one focused, at the last frame.
    pointed: (Option<Id>, Option<Id>),
    /// The menus' sounds the last frame built asked for (UiSounds): a control pointed at or
    /// reached with the keys, a control pressed.
    pub sounds: Vec<UiEvent>,
}

impl Overlay {
    /// The last frame's words and where to press each, as fractions of the window across
    /// and down: what a playtest's `press` looks through.
    #[cfg(feature = "dev")]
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
        let (ctx, look) = UiLook::context()
            .unwrap_or_else(|e| crate::crash::fatal(&format!("the UI's fonts: {e:?}")));
        Self {
            ctx,
            look,
            gpu: None,
            veils: None,
            up: None,
            credits_scroll: 0.0,
            screen: (0.0, 0.0),
            replays_scroll: 0.0,
            pointed: (None, None),
            sounds: Vec::new(),
        }
    }

    /// The HUD and the feed of a match shown, over the frame, and no screen (a shot).
    #[cfg(feature = "dev")]
    pub fn draw(
        &mut self,
        target: &mut OverlayTarget,
        shown: Option<&Shown>,
        finder: Option<&crate::finder::FinderSeen>,
    ) {
        let heard = Heard::default();
        let view = View {
            flow: None,
            shown,
            heard: &heard,
            fps: None,
            finder,
        };
        self.screens(target, &view);
    }

    /// The flow's screens over the HUD and the feed, over the frame; returns what was
    /// pressed, for `Flow::press`.
    pub fn screens(&mut self, target: &mut OverlayTarget, view: &View) -> Vec<Press> {
        let gpu = self
            .gpu
            .get_or_insert_with(|| UiRenderer::new(target.device, target.format));
        if self.veils.is_none() {
            self.veils = Some(crate::veil::VeilImages::make(|w, h, rgba| {
                gpu.add_image_rgba8(target.device, target.queue, w, h, rgba, true)
            }));
        }
        let (list, presses) = self.build([target.size.0, target.size.1], view);
        let Some(gpu) = self.gpu.as_mut() else {
            return presses;
        };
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
                Some(Up::Won) => Some(results::win_button_id(ResultsPress::Continue)),
                Some(Up::Online) => Some(menus::first_focus(Screen::Online)),
                Some(Up::Room) => Some(menus::first_focus(Screen::Room)),
                Some(Up::Replays) => {
                    let rows = view.flow.map_or(0, |flow| flow.replays().rows.len());
                    Some(menus::replays_focus(rows))
                }
                None => None,
            };
            self.ctx.set_focus(focus);
            // A screen opening on its first control is not a control reached.
            self.pointed.1 = focus;
            if up == Some(Up::Credits) {
                self.credits_scroll = 0.0;
            }
            if up == Some(Up::Replays) {
                self.replays_scroll = 0.0;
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
        // The presses of keys, not of the screens' controls: they make no click.
        let mut keyed = Vec::new();

        // The match's HUD and feed, under every screen of it.
        if let Some(shown) = view.shown {
            if view.flow.is_none_or(Flow::in_match) {
                let mut boxes = match &shown.now.hud {
                    Some(model) => hud::draw_hud(&mut ui, look, model, self.veils.as_ref()),
                    None => Vec::new(),
                };
                hud::draw_feed(&mut ui, look, &shown.now.feed);
                boxes.push(hud::feed_area(&mut ui, look));
                boxes.extend(hud::draw_prompt(&mut ui, look, &shown.now.prompt));
                // The Finder's marks over the world, clear of every box the HUD drew (ADR 0112).
                if let Some(finder) = view.finder {
                    let size = glam::Vec2::new(screen.w, screen.h);
                    let keep: Vec<_> = boxes
                        .iter()
                        .map(|r| drawing::finder_marks::Keep {
                            min: r.min(),
                            max: r.max(),
                        })
                        .collect();
                    let marks = drawing::finder_marks::clear_of(finder.marks(size), &keep, size);
                    hud::draw_finder(&mut ui, look, &marks, &finder.bonuses.kinds);
                }
                if let Some(flow) = view.flow {
                    hud::draw_wedges(&mut ui, &shown.wedges(flow.settings().fov_deg));
                }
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
                        version: format!(
                            "{} · {}",
                            shell::menu_text::version(env!("CARGO_PKG_VERSION")),
                            env!("LAST_ONE_DRY_COMMIT")
                        ),
                        typed: heard.typed.clone(),
                    };
                    presses.extend(
                        menus::draw_main_menu(&mut ui, look, lang, flow.menu(), &menu_view)
                            .into_iter()
                            .map(Press::Menu),
                    );
                }
                State::Online => {
                    let view = menus::OnlineView {
                        rule: shell::online_menu::OnlineMenu::rule(flow.server_rules(), lang),
                        server: flow.server().to_string(),
                        typed: heard.typed.clone(),
                    };
                    presses.extend(
                        menus::draw_online(&mut ui, look, lang, flow.online_menu(), &view)
                            .into_iter()
                            .map(Press::Online),
                    );
                }
                State::Room | State::Joining => {
                    if let Some(model) = flow.room_model() {
                        if let Some(input) =
                            menus::draw_room(&mut ui, look, lang, model, flow.room_menu())
                        {
                            presses.push(Press::Room(input));
                        }
                    }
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
                State::Replays => {
                    if let Some(choice) = menus::draw_replays(
                        &mut ui,
                        look,
                        lang,
                        flow.replays(),
                        &mut self.replays_scroll,
                        heard.wheel,
                    ) {
                        presses.push(Press::Replays(choice));
                    }
                }
                State::Replaying => {
                    if let (Some(replay), Some(shown)) = (flow.watching(), view.shown) {
                        let plate = menus::ReplayPlate::of(
                            lang,
                            flow.keys(),
                            replay,
                            shown.now.tick,
                            shown.now.eyes,
                            (flow.replay_paused(), flow.replay_pace()),
                            flow.watched_from() == Some(WatchedFrom::List),
                        );
                        if let Some(press) = menus::draw_replay_plate(&mut ui, look, lang, &plate) {
                            presses.push(Press::Replay(press));
                        }
                    }
                    if heard.escape {
                        keyed.push(Press::Replay(ReplayPress::Leave));
                    } else if heard.space {
                        keyed.push(Press::Replay(ReplayPress::Pause));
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
                            keyed.push(Press::Bind(*key));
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
                        // Skipping, the plate says how far the match has got (ADR 0108).
                        let skipped = view.shown.filter(|_| flow.skipping()).map(|shown| {
                            lang.f(
                                "Skipping to the result · %s",
                                &[
                                    sim::match_transcript::MatchTranscript::clock(shown.now.tick)
                                        .into(),
                                ],
                            )
                        });
                        let plate = results::OutView {
                            ready,
                            baking,
                            skipped,
                            online: flow.is_online(),
                        };
                        if let Some(press) =
                            results::draw_out_plate(&mut ui, look, lang, model, &plate)
                        {
                            presses.push(Press::Results(press));
                        }
                    }
                    if let (true, Some(model)) = (screen.won_up(), flow.win()) {
                        let ready = screen.ready(now);
                        if let Some(press) =
                            results::draw_win_plate(&mut ui, look, lang, model, ready)
                        {
                            presses.push(Press::Results(press));
                        }
                    } else if screen.won() {
                        let line = shell::Words::new(lang, flow.keys(), &shell::Seats::offline())
                            .won_line();
                        hud::draw_won_line(&mut ui, look, &line);
                    }
                    let pause = flow.bindings().keys_of("pause");
                    if heard.escape || heard.pressed.iter().any(|k| pause.contains(k)) {
                        keyed.push(Press::PauseKey);
                    } else if heard.click {
                        keyed.push(Press::Click);
                    }
                    keys(heard, &mut keyed);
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
                            replay_playable: flow.replay_playable() && !baking,
                            online: flow.is_online(),
                        };
                        if let Some(press) =
                            results::draw_results(&mut ui, look, lang, &shown, &results_view)
                        {
                            presses.push(Press::Results(press));
                        }
                    }
                    keys(heard, &mut keyed);
                }
            }
        }
        let moved = heard.nav.up || heard.nav.down || heard.nav.left || heard.nav.right;
        let list = ui.finish();
        self.sounds.clear();
        let pointed = (self.ctx.hovered(), self.ctx.focused());
        let reached = |now: Option<Id>, was: Option<Id>| now.is_some() && now != was;
        if reached(pointed.0, self.pointed.0) || (moved && reached(pointed.1, self.pointed.1)) {
            self.sounds.push(UiEvent::Selected);
        }
        self.pointed = pointed;
        if presses.iter().any(clicks) {
            self.sounds.push(UiEvent::Pressed);
        }
        presses.extend(keyed);
        (list, presses)
    }
}

/// Whether a control's press clicks, as UiSounds did for a button clicked and a toggle or a
/// list changed: not a slider dragged, a seed typed, nor a key's row hearing its key.
fn clicks(press: &Press) -> bool {
    !matches!(
        press,
        Press::Menu(shell::main_menu::MenuInput::Seed(_))
            | Press::Settings(
                shell::settings_menu::SettingsInput::Slider(..)
                    | shell::settings_menu::SettingsInput::Heard { .. }
            )
    )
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
        State::Playing if flow.results_screen().won_up() => Some(Up::Won),
        State::Playing => flow.results_screen().out_up().then_some(Up::Out),
        State::Replays => Some(Up::Replays),
        State::Replaying => None,
        State::Online => Some(Up::Online),
        State::Room | State::Joining => Some(Up::Room),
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

    /// A flow over settings of its own, in a folder named for the test.
    fn flow(test: &str) -> (Flow, PathBuf) {
        let folder = std::env::temp_dir().join(format!(
            "last_one_dry-overlay-{test}-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&folder);
        let flow = Flow::new(Setup {
            data_root: PathBuf::from(bots::data_root()),
            settings_folder: folder.clone(),
            credits: crate::flow::credits_register(),
            seed: 3,
            system_language: String::new(),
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
                finder: None,
            },
        )
    }

    /// The menu's sounds: none as it opens, a tick for a control reached with the keys or
    /// pointed at, a click for one pressed, and none for the pause key.
    #[cfg(feature = "dev")]
    #[test]
    fn the_menus_ask_for_their_sounds() {
        let (mut flow, folder) = flow("sounds");
        let mut overlay = Overlay::new();
        let quiet = Heard::default();
        build(&mut overlay, &flow, &quiet);
        assert!(overlay.sounds.is_empty(), "opening on Play is no tick");
        let down = Heard {
            nav: Nav {
                down: true,
                ..Nav::default()
            },
            ..Heard::default()
        };
        build(&mut overlay, &flow, &down);
        assert_eq!(overlay.sounds, [UiEvent::Selected]);
        build(&mut overlay, &flow, &quiet);
        assert!(overlay.sounds.is_empty(), "once");
        let labels = overlay.labels();
        let (_, at, _) = labels
            .iter()
            .find(|(word, _, pressable)| word == "Settings" && *pressable)
            .expect("Settings on the menu");
        let over = Heard {
            mouse: Some((at.0 * SIZE[0] as f64, at.1 * SIZE[1] as f64)),
            ..Heard::default()
        };
        build(&mut overlay, &flow, &over);
        assert_eq!(overlay.sounds, [UiEvent::Selected], "pointed at");
        let up = Heard {
            mouse_down: true,
            ..over.clone()
        };
        build(&mut overlay, &flow, &up);
        let (_, presses) = build(&mut overlay, &flow, &over);
        assert_eq!(presses, [Press::Menu(MenuInput::Settings)]);
        assert_eq!(overlay.sounds, [UiEvent::Pressed]);
        for press in presses {
            flow.press(press);
        }
        let _ = std::fs::remove_dir_all(folder);
    }

    #[test]
    fn each_screen_is_drawn_and_heard_on_the_cpu() {
        let (mut flow, folder) = flow("screens");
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

    /// The out plate's Skip to result clicked, as a playtest clicks it: the flow told, the
    /// match asked to skip (ADR 0108), and the plate saying so.
    #[cfg(feature = "dev")]
    #[test]
    fn the_out_plates_skip_is_clicked_through() {
        use crate::match_loop::Ending;
        use shell::match_results::{OutModel, ResultsPress, PRESS_GUARD};
        let (mut flow, folder) = flow("skip");
        let mut overlay = Overlay::new();
        flow.press(Press::Menu(MenuInput::Play));
        flow.made(Ok(()));
        let out = Ending {
            out_due: true,
            out: Some(std::sync::Arc::new(OutModel {
                title: "Overboard".into(),
                hint: String::new(),
            })),
            ..Ending::default()
        };
        flow.update(1.0, Some(&out));
        flow.update(1.0 + PRESS_GUARD + 0.01, Some(&out));
        let quiet = Heard::default();
        build(&mut overlay, &flow, &quiet);
        build(&mut overlay, &flow, &quiet);
        let labels = overlay.labels();
        let (_, at, _) = labels
            .iter()
            .find(|(word, _, pressable)| word == "Skip to result" && *pressable)
            .unwrap_or_else(|| panic!("Skip to result on the plate: {labels:?}"));
        let over = Heard {
            mouse: Some((at.0 * SIZE[0] as f64, at.1 * SIZE[1] as f64)),
            ..Heard::default()
        };
        build(&mut overlay, &flow, &over);
        let down = Heard {
            mouse_down: true,
            ..over.clone()
        };
        build(&mut overlay, &flow, &down);
        let (_, presses) = build(&mut overlay, &flow, &over);
        assert_eq!(presses, [Press::Results(ResultsPress::Skip)]);
        let effects = flow.press(presses[0].clone());
        assert!(effects.iter().any(|e| matches!(e, Effect::SkipMatch(true))));
        assert!(flow.skipping());
        let _ = std::fs::remove_dir_all(folder);
    }

    /// The Finder's arrows to bonuses off the screen's lower left, where the readouts' plate
    /// stands (ADR 0112): drawn, and none of their distances inside any box the HUD drew.
    #[cfg(feature = "dev")]
    #[test]
    fn the_finders_arrows_keep_clear_of_the_huds_boxes() {
        use crate::finder::FinderSeen;
        use crate::match_loop::{MatchLoop, Shown};
        use drawing::finder_marks::Lying;
        let (mut flow, folder) = flow("finder");
        let effects = flow.press(Press::Menu(MenuInput::Play));
        let (config, local_seat) = effects
            .iter()
            .find_map(|e| match e {
                Effect::StartMatch {
                    config, local_seat, ..
                } => Some((std::sync::Arc::clone(config), *local_seat)),
                _ => None,
            })
            .expect("a match asked for");
        let bonuses = config.bonus_rules.clone().expect("bonuses");
        let pool = std::sync::Arc::new(shoal_jobs::JobPool::new(2));
        let mut game = MatchLoop::begin_in(config, pool, local_seat, None)
            .wait()
            .expect("the match made");
        for _ in 0..3 {
            game.step();
        }
        let shown = Shown::of(&game);
        let model = shown.now.hud.clone().expect("a HUD");
        assert!(model.readouts.is_some(), "the readouts' plate stands");

        // The eye at the origin looking down -z; three bonuses off its lower left.
        let lying = [
            (-30.0, -20.0, -5.0),
            (-25.0, -30.0, 2.0),
            (-40.0, -12.0, -1.0),
        ]
        .map(|(x, y, z)| Lying {
            kind: 0,
            at: glam::Vec3::new(x, y, z),
        })
        .to_vec();
        let finder = FinderSeen {
            camera: shoal_render::Camera {
                position: glam::Vec3::ZERO,
                yaw: 0.0,
                pitch: 0.0,
                ..shoal_render::Camera::default()
            },
            eyes: local_seat,
            finds: 3,
            lying,
            carriers: Vec::new(),
            bonuses,
        };
        let mut overlay = Overlay::new();
        let heard = Heard::default();
        // Twice: what a frame said is read at the next.
        for _ in 0..2 {
            overlay.build(
                SIZE,
                &View {
                    flow: None,
                    shown: Some(&shown),
                    heard: &heard,
                    fps: None,
                    finder: Some(&finder),
                },
            );
        }
        let (w, h) = overlay.screen;
        let far: Vec<glam::Vec2> = overlay
            .labels()
            .into_iter()
            .filter(|(word, _, _)| {
                word.ends_with(" m") && word[..word.len() - 2].parse::<f32>().is_ok()
            })
            .map(|(_, (x, y), _)| glam::Vec2::new(x as f32 * w, y as f32 * h))
            .collect();
        assert_eq!(far.len(), 3, "an arrow each, with its distance");

        // The boxes the HUD draws on the same screen.
        let (mut ctx, look) = UiLook::context().expect("the fonts");
        let mut ui = ctx.begin(SIZE, ui_look::ui_scale(SIZE), shoal_ui::Input::default());
        let mut boxes = hud::draw_hud(&mut ui, &look, &model, None);
        boxes.push(hud::feed_area(&mut ui, &look));
        for at in &far {
            assert!(
                !boxes.iter().any(|b| b.contains(*at)),
                "a distance at {at} inside a HUD box: {boxes:?}"
            );
        }
        let _ = std::fs::remove_dir_all(folder);
    }

    /// Skip to result as the window has it (ADR 0108): the tug's seat out, its match on its
    /// thread, the flow fed its endings, the plate's Skip clicked over the match shown and the
    /// effects done to the match thread: the results come within seconds, not at its pace.
    #[cfg(feature = "dev")]
    #[test]
    fn a_match_skipped_from_its_plate_reaches_its_results() {
        use crate::match_loop::{MatchLoop, Ticking};
        use shell::match_results::PRESS_GUARD;
        use std::time::{Duration, Instant};
        let (mut flow, folder) = flow("skipped");
        let tug = flow
            .menu()
            .ships(flow.lang())
            .shown
            .iter()
            .position(|name| name.to_lowercase().contains("tug"))
            .expect("the tug");
        flow.press(Press::Menu(MenuInput::Ship(tug)));
        let effects = flow.press(Press::Menu(MenuInput::Play));
        let (config, local_seat) = effects
            .iter()
            .find_map(|e| match e {
                Effect::StartMatch {
                    config, local_seat, ..
                } => Some((std::sync::Arc::clone(config), *local_seat)),
                _ => None,
            })
            .expect("a match asked for");
        let pool = std::sync::Arc::new(shoal_jobs::JobPool::new(2));
        let mut game = MatchLoop::begin_in(config, pool, local_seat, None)
            .wait()
            .expect("the match made");
        flow.made(Ok(()));
        // The seat played stands still: stepped here until it is out.
        while !game.now.ending.out_due {
            assert!(!game.done(), "the seat goes out before the end");
            game.step();
        }
        let ticking = Ticking::start_at(game, std::sync::Arc::default(), 1.0);
        let mut overlay = Overlay::new();
        let started = Instant::now();
        let mut frame = |flow: &mut Flow, heard: &Heard| {
            let shown = ticking.shown();
            let now = 100.0 + started.elapsed().as_secs_f64();
            flow.update(now, Some(&shown.now.ending));
            let (_, presses) = overlay.build(
                SIZE,
                &View {
                    flow: Some(flow),
                    shown: Some(&shown),
                    heard,
                    fps: None,
                    finder: None,
                },
            );
            for press in presses {
                for effect in flow.press(press) {
                    match effect {
                        Effect::SkipMatch(skipping) => ticking.skip(skipping),
                        Effect::FinishMatch => ticking.finish(),
                        Effect::PauseMatch(paused) => ticking.pause(paused),
                        _ => {}
                    }
                }
            }
            (shown.now.tick, overlay.labels())
        };
        let quiet = Heard::default();
        let mut at = None;
        while started.elapsed() < Duration::from_secs(5) && at.is_none() {
            let (_, labels) = frame(&mut flow, &quiet);
            at = labels
                .iter()
                .find(|(word, _, pressable)| word == "Skip to result" && *pressable)
                .map(|(_, at, _)| *at);
            std::thread::sleep(Duration::from_millis(10));
        }
        let at = at.expect("Skip to result offered");
        // Its press guard out, on the window's clock.
        std::thread::sleep(Duration::from_secs_f64(PRESS_GUARD + 0.1));
        frame(&mut flow, &quiet);
        let mouse = Some((at.0 * SIZE[0] as f64, at.1 * SIZE[1] as f64));
        let (from, _) = frame(
            &mut flow,
            &Heard {
                mouse,
                mouse_down: true,
                click: true,
                ..Heard::default()
            },
        );
        frame(
            &mut flow,
            &Heard {
                mouse,
                ..Heard::default()
            },
        );
        assert!(flow.skipping(), "the click is Skip's");
        let mut seen = from;
        while started.elapsed() < Duration::from_secs(60) && flow.state() != State::Results {
            seen = frame(&mut flow, &quiet).0;
            std::thread::sleep(Duration::from_millis(10));
        }
        assert_eq!(
            flow.state(),
            State::Results,
            "skipped from {from} to {seen}"
        );
        assert!(
            started.elapsed() < Duration::from_secs(30),
            "{from} to {seen} in {:?}",
            started.elapsed()
        );
        drop(ticking);
        crate::match_loop::finish_leaving();
        let _ = std::fs::remove_dir_all(folder);
    }

    /// The Replays screen: opened on its newest row's Watch, Enter watches it; the replay's
    /// plate over its HUD hears Space and Escape; Escape on the list is Back.
    #[test]
    fn the_replays_list_and_a_replays_plate_are_drawn_and_heard() {
        use crate::match_loop::{MatchLoop, Recording, Shown};
        use shell::replays::ReplaysChoice;
        use sim::match_choices::MatchChoices;

        let folder = std::env::temp_dir().join(format!(
            "last_one_dry-overlay-replays-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&folder);
        let mut flow = Flow::new(Setup {
            data_root: PathBuf::from(bots::data_root()),
            settings_folder: folder.clone(),
            credits: crate::flow::credits_register(),
            seed: 3,
            system_language: String::new(),
        })
        .expect("the flow");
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

        // None kept: the list says so, and opens on Back.
        flow.press(Press::Menu(MenuInput::Replays));
        assert_eq!(flow.state(), State::Replays);
        let (list, _) = build(&mut overlay, &flow, &quiet);
        assert!(!list.vertices.is_empty(), "the empty list is drawn");
        let (_, presses) = build(&mut overlay, &flow, &enter);
        assert_eq!(presses, [Press::Replays(ReplaysChoice::Back)]);
        flow.press(Press::Replays(ReplaysChoice::Back));
        build(&mut overlay, &flow, &quiet);

        // One kept: a watched tug match left after a second.
        let mut choices = MatchChoices::new().with_seed("5");
        choices.ship = "tug".into();
        choices.watch = true;
        let config = crate::flow::config_of(flow.rules(), &choices).expect("the tug");
        let pool = std::sync::Arc::new(shoal_jobs::JobPool::new(2));
        let mut game = MatchLoop::begin_in(config, pool, -1, None)
            .wait()
            .expect("the match made");
        game.recording = Some(Recording {
            choices,
            rules: std::sync::Arc::clone(flow.rules()),
            store: flow.replay_store().clone(),
            keep_newest: 20,
        });
        for _ in 0..30 {
            game.step();
        }
        drop(game);

        flow.press(Press::Menu(MenuInput::Replays));
        assert_eq!(flow.replays().rows.len(), 1);
        build(&mut overlay, &flow, &quiet);
        let (_, presses) = build(&mut overlay, &flow, &enter);
        assert_eq!(presses, [Press::Replays(ReplaysChoice::Watch(0))]);
        let effects = flow.press(presses[0].clone());
        let (config, replay) = effects
            .iter()
            .find_map(|e| match e {
                Effect::WatchReplay { config, replay } => {
                    Some((std::sync::Arc::clone(config), std::sync::Arc::clone(replay)))
                }
                _ => None,
            })
            .expect("a replay asked for");
        let mut game = MatchLoop::replaying(&config, &replay);
        game.step();
        flow.made(Ok(()));
        assert_eq!(flow.state(), State::Replaying);
        let shown = Shown::of(&game);
        let mut frame = |heard: &Heard| {
            overlay.build(
                SIZE,
                &View {
                    flow: Some(&flow),
                    shown: Some(&shown),
                    heard,
                    fps: None,
                    finder: None,
                },
            )
        };
        let (list, presses) = frame(&quiet);
        assert!(!list.vertices.is_empty(), "its HUD and plate are drawn");
        assert!(presses.is_empty());
        let space = Heard {
            space: true,
            ..Heard::default()
        };
        assert_eq!(frame(&space).1, [Press::Replay(ReplayPress::Pause)]);
        assert_eq!(frame(&escape).1, [Press::Replay(ReplayPress::Leave)]);
        flow.press(Press::Replay(ReplayPress::Leave));
        assert_eq!(flow.state(), State::Replays);

        // Escape on the list is Back.
        let (_, presses) = build(&mut overlay, &flow, &escape);
        assert_eq!(presses, [Press::Replays(ReplaysChoice::Back)]);
        let _ = std::fs::remove_dir_all(&folder);
    }
}
