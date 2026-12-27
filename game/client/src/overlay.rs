//! The flow's screens, HUD and feed over the frame; it draws models and gives back [`Press`]es.

use crate::bindings::KeyInput;
use crate::flow::{Flow, Press, ReplayPress, State, WatchedFrom};
use crate::hud;
use crate::match_loop::Shown;
use crate::menus::{self, MenuView, Screen, Typed};
use crate::results::{self, ResultsView};
use crate::ui_look::{self, UiLook};
use shell::match_hud::{HudModel, Veil};
use shell::match_results::{ResultsModel, ResultsPress};
use shell::pause_menu::PauseChoice;
use shoal_app::{KeyCode, PadButton};
use shoal_render::{DebugView, OverlayTarget};
use shoal_ui::{DrawList, Id, Nav, UiContext, UiRenderer, Vec2};
use sound::captions::{Caption, Side};
use sound::ui::UiEvent;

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
    pub quit: bool,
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

impl Heard {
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

pub struct View<'a> {
    /// `None` draws the match's HUD and feed alone (a shot).
    pub flow: Option<&'a Flow>,
    pub shown: Option<&'a Shown>,
    pub heard: &'a Heard,
    pub fps: Option<f32>,
    /// The Finder of the seat looked through (ADR 0112), if it holds one.
    pub finder: Option<&'a crate::finder::FinderSeen>,
    /// Shown in the frame's place: named, the match's HUD left off (ADR 0136).
    pub debug_view: DebugView,
    /// Shown where the settings ask for them (ADR 0187).
    pub captions: &'a [sound::captions::Caption],
    /// Over everything (ADR 0205).
    pub report: Option<&'a crate::bug_report::Panel>,
    /// The intro's black and words, over the menu too while it lifts off it (ADR 0344).
    pub film: Option<&'a crate::intro::plate::Plate>,
}

/// Which screen is up, so a newly opened one gives the focus to its first button.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Up {
    Menu,
    Credits,
    Settings,
    Pause,
    Leave,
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
    /// In the UI's logical pixels, at the last frame.
    screen: (f32, f32),
    replays_scroll: f32,
    settings_scroll: menus::PageScroll,
    /// The control under the pointer and the one focused, at the last frame.
    pointed: (Option<Id>, Option<Id>),
    /// The tip up was done already at the last frame.
    praised: bool,
    /// The menus' sounds the last frame asked for (UiSounds).
    pub sounds: Vec<UiEvent>,
}

impl Overlay {
    /// Each word and where to press it, as fractions of the window: for a playtest's `press`.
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
            settings_scroll: menus::PageScroll::default(),
            pointed: (None, None),
            praised: false,
            sounds: Vec::new(),
        }
    }

    /// The HUD and feed alone, no screen (a shot).
    #[cfg(feature = "dev")]
    pub fn draw(
        &mut self,
        target: &mut OverlayTarget,
        shown: Option<&Shown>,
        finder: Option<&crate::finder::FinderSeen>,
        debug_view: DebugView,
    ) {
        let heard = Heard::default();
        let view = View {
            flow: None,
            shown,
            heard: &heard,
            fps: None,
            finder,
            debug_view,
            captions: &[],
            report: None,
            film: None,
        };
        self.screens(target, &view);
    }

    /// Returns what was pressed, for `Flow::press`.
    pub fn screens(&mut self, target: &mut OverlayTarget, view: &View) -> Vec<Press> {
        let gpu = self
            .gpu
            .get_or_insert_with(|| UiRenderer::new(target.device, target.format));
        if self.veils.is_none() {
            self.veils = Some(crate::veil::VeilImages::make(|w, h, rgba| {
                gpu.add_image_rgba8(target.device, target.queue, w, h, rgba, true)
            }));
            self.look.art = crate::ui_art::UiArt::load_or_none(|w, h, rgba| {
                gpu.add_image_mipped(target.device, target.queue, w, h, rgba)
            });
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

    /// Built on the CPU, for a frame `size` physical pixels big.
    pub fn build(&mut self, size: [u32; 2], view: &View) -> (DrawList, Vec<Press>) {
        let percent = view.flow.map_or(100, |flow| flow.settings().interface_size);
        let scale = ui_look::sized(size, percent);
        let heard = view.heard;
        let up = view.flow.and_then(screen_up);
        if up != self.up {
            self.up = up;
            let focus = match up {
                Some(Up::Menu) => Some(menus::first_focus(Screen::MainMenu)),
                Some(Up::Credits) => Some(menus::first_focus(Screen::Credits)),
                Some(Up::Settings) => Some(menus::first_focus(Screen::Settings)),
                Some(Up::Pause) => Some(menus::first_focus(Screen::Pause)),
                Some(Up::Leave) => Some(menus::leave_focus()),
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
            self.settings_scroll = menus::PageScroll::default();
        }
        let mut nav = heard.nav;
        match view.flow.map(Flow::state) {
            // A replay's own buttons are heard below, its plate's by the keys alone.
            Some(State::Replaying) => {}
            Some(State::Paused | State::Settings { .. }) => {
                nav = either(nav, heard.pad.nav);
                nav.back |= heard.pad.start;
            }
            _ => nav = either(nav, heard.pad.nav),
        }
        // While a key's row waits, what is heard is the row's; only Back reaches the screen.
        let listening = view.flow.is_some_and(|flow| {
            matches!(flow.state(), State::Settings { .. })
                && flow.settings_menu().rebinding.is_some()
        });
        let hears_pad = listening && view.flow.is_some_and(|f| f.settings_menu().hears_pad());
        let input = shoal_ui::Input {
            mouse: heard
                .mouse
                .map(|(x, y)| Vec2::new(x as f32, y as f32) / scale),
            mouse_down: heard.mouse_down && !listening,
            nav: if listening {
                // A pad's row hears B as a button to give: Start and Escape are its ways out.
                let back = if hears_pad {
                    heard.nav.back || heard.pad.start
                } else {
                    nav.back
                };
                Nav {
                    back,
                    ..Nav::default()
                }
            } else {
                nav
            },
        };
        let look = &self.look;
        let mut ui = self.ctx.begin(size, scale, input);
        let screen = ui.screen();
        self.screen = (screen.w, screen.h);
        let mut presses = Vec::new();
        // The presses of keys, not of the screens' controls: they make no click.
        let mut keyed = Vec::new();
        let mut praised = false;

        if view.debug_view != DebugView::Off {
            hud::draw_debug_view(&mut ui, look, view.debug_view);
        }
        if let (Some(shown), DebugView::Off) = (view.shown, view.debug_view) {
            let photo = view.flow.is_some_and(|flow| flow.state() == State::Photo);
            if view.flow.is_none_or(Flow::in_match) && !photo {
                // Under the HUD: a shove's wedge never hides a word.
                if let Some(flow) = view.flow {
                    hud::draw_wedges(&mut ui, look, &shown.wedges(flow.settings().fov_deg));
                }
                let lesson = view.flow.and_then(Flow::lesson);
                let plate_up = view.flow.is_some_and(|flow| {
                    let screen = flow.results_screen();
                    let results = matches!(
                        flow.state(),
                        State::Results | State::Making { rematch: true }
                    );
                    results || screen.out_up() || screen.won_up()
                });
                let mut boxes = match &shown.now.hud {
                    Some(model) if lesson.is_some() || plate_up => {
                        let mut model = HudModel::clone(model);
                        if lesson.is_some() {
                            // The tip says its own key: the line of them all gives way.
                            model.controls = String::new();
                        }
                        if plate_up {
                            // Another's cold, behind words about the player's own match.
                            model.veil = Veil::default();
                        }
                        hud::draw_hud(&mut ui, look, &model, self.veils.as_ref())
                    }
                    Some(model) => hud::draw_hud(&mut ui, look, model, self.veils.as_ref()),
                    None => Vec::new(),
                };
                hud::draw_feed(&mut ui, look, &shown.now.feed);
                boxes.push(hud::feed_area(&mut ui, look));
                boxes.extend(hud::draw_prompt(&mut ui, look, &shown.now.prompt));
                if let Some((text, done)) = &lesson {
                    boxes.push(hud::draw_lesson(&mut ui, look, text, *done));
                }
                if let Some(flow) = view.flow.filter(|flow| flow.settings().captions) {
                    let told = captioned(flow.lang(), view.captions);
                    boxes.extend(hud::draw_captions(&mut ui, look, &told));
                }
                let done = lesson.is_some_and(|(_, done)| done);
                praised = done && !self.praised;
                self.praised = done;
                // The Finder's marks, clear of every box the HUD drew (ADR 0112).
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
            }
        }
        if let (Some(fps), Some(flow), DebugView::Off) = (view.fps, view.flow, view.debug_view) {
            if flow.settings().show_fps && flow.state() != State::Photo {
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
                        daily: flow.daily_words(),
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
                        flow.page(),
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
                    let mut seek = None;
                    if let (Some(replay), Some(shown)) = (flow.watching(), view.shown) {
                        let free = shown.now.hud.as_ref().is_some_and(|hud| hud.free_eye);
                        let plate = menus::ReplayPlate::of(
                            lang,
                            flow.keys(),
                            replay,
                            shown.now.tick,
                            (shown.now.eyes, free),
                            (flow.replay_paused(), flow.replay_pace()),
                            flow.watched_from() == Some(WatchedFrom::List),
                        );
                        let plate = match flow.photo_saved() {
                            Some(path) => menus::ReplayPlate {
                                hints: lang.f("Saved to %s", &[short(path).into()]),
                                ..plate
                            },
                            None => plate,
                        };
                        let plate = match plate.clock.split_once(" / ") {
                            Some((_, whole)) if flow.seeking() => menus::ReplayPlate {
                                clock: format!("… / {whole}"),
                                ..plate
                            },
                            _ => plate,
                        };
                        if let Some(press) = menus::draw_replay_plate(&mut ui, look, lang, &plate) {
                            presses.push(Press::Replay(press));
                        }
                        let nav = either(heard.nav, heard.pad.nav);
                        let step = i32::from(nav.right) - i32::from(nav.left);
                        if step != 0 && plate.stepped {
                            let (tick, last) = plate.ticks;
                            seek = Some(ReplayPress::Seek {
                                tick: (tick + step * menus::REPLAY_STEP).clamp(0, last),
                                seat: plate.eyes,
                            });
                        }
                    }
                    let pad = heard.pad;
                    if heard.escape || pad.start || pad.nav.back {
                        keyed.push(Press::Replay(ReplayPress::Leave));
                    } else if heard.space || pad.nav.activate {
                        keyed.push(Press::Replay(ReplayPress::Pause));
                    } else if pad.nav.up {
                        keyed.push(Press::Replay(ReplayPress::Pace));
                    } else if let Some(seek) = seek {
                        keyed.push(Press::Replay(seek));
                    }
                }
                State::Settings { .. } => {
                    // Each page's rows bind its own device, whatever is in hand.
                    let keys = flow.bindings().words(lang);
                    let buttons = flow.bindings().pad.words(lang, heard.pad.family);
                    let controls = flow.settings_menu().controls(
                        lang,
                        flow.settings(),
                        &|action| keys.both(action).to_string(),
                        &|action| lang.t(menus::key_title(action)),
                        &|action| buttons.both(action).to_string(),
                    );
                    let scroll = (&mut self.settings_scroll, heard.wheel);
                    let menu = flow.settings_menu();
                    if let Some(input) =
                        menus::draw_settings(&mut ui, look, lang, menu, &controls, scroll)
                    {
                        presses.push(Press::Settings(input));
                    }
                    if hears_pad {
                        if let Some(button) = heard.pad.button {
                            keyed.push(Press::BindPad(button));
                        }
                    } else if listening {
                        if let Some(key) = heard.pressed.iter().find(|k| k.bindable()) {
                            keyed.push(Press::Bind(*key));
                        }
                    }
                }
                State::Paused => match flow.asking() {
                    Some(choice) => match menus::draw_leave(&mut ui, look, lang, choice) {
                        Some(true) => presses.push(Press::Pause(choice)),
                        Some(false) => presses.push(Press::Stay),
                        None => {}
                    },
                    None => {
                        let chosen = menus::draw_pause(&mut ui, look, lang, &flow.pause_model());
                        match chosen {
                            Some(leaves @ (PauseChoice::Menu | PauseChoice::Quit)) => {
                                presses.push(Press::AskLeave(leaves));
                            }
                            Some(choice) => presses.push(Press::Pause(choice)),
                            None => {}
                        }
                    }
                },
                State::Intro => {
                    if skips(heard) {
                        keyed.push(Press::SkipIntro);
                    }
                }
                State::Photo => {
                    let line = match flow.photo_saved() {
                        Some(path) => lang.f("Saved to %s", &[path.display().to_string().into()]),
                        None => lang.t(PHOTO_KEYS),
                    };
                    hud::draw_photo_line(&mut ui, look, &line);
                    let pause = flow.bindings().keys_of("pause");
                    let left = KeyInput::Mouse(shoal_app::MouseButton::Left);
                    if heard.escape
                        || heard.pad.start
                        || heard.pad.nav.back
                        || heard.pressed.iter().any(|k| pause.contains(k))
                    {
                        keyed.push(Press::PauseKey);
                    } else if heard.space
                        || heard.nav.activate
                        || heard.pad.nav.activate
                        || heard.pressed.contains(&left)
                    {
                        keyed.push(Press::Shutter);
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
                    let start = heard.escape || heard.pad.start;
                    if start || heard.pressed.iter().any(|k| pause.contains(k)) {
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
                    if heard.pad.start && !heard.again {
                        keyed.push(Press::Results(ResultsPress::Again));
                    }
                }
            }
        }
        if let (Some(plate), Some(flow)) = (view.film, view.flow) {
            crate::intro::plate::draw(&mut ui, look, flow.lang(), plate);
        }
        if let Some(panel) = view.report {
            crate::bug_report::draw(&mut ui, look, panel);
        }
        let moved = nav.up || nav.down || nav.left || nav.right;
        let list = ui.finish();
        self.sounds.clear();
        let pointed = (self.ctx.hovered(), self.ctx.focused());
        let reached = |now: Option<Id>, was: Option<Id>| now.is_some() && now != was;
        if reached(pointed.0, self.pointed.0) || (moved && reached(pointed.1, self.pointed.1)) {
            self.sounds.push(UiEvent::Selected);
        }
        self.pointed = pointed;
        if presses.iter().any(clicks) || praised {
            self.sounds.push(UiEvent::Pressed);
        }
        presses.extend(keyed);
        (list, presses)
    }
}

/// As UiSounds: no click for a slider dragged, a seed typed, nor a key's row hearing its key.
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

/// Any key but the system's and the F-keys, a mouse's button or a pad's.
fn skips(heard: &Heard) -> bool {
    heard.escape
        || heard.space
        || heard.nav.activate
        || heard.pad.start
        || heard.pad.nav.activate
        || heard.pad.button.is_some()
        || heard
            .pressed
            .iter()
            .any(|key| key.bindable() && !is_tool(*key))
}

/// The report's, the buffers' and the window's own.
fn is_tool(key: KeyInput) -> bool {
    use KeyCode::{F1, F10, F11, F12, F2, F3, F4, F5, F6, F7, F8, F9};
    let tools = [F1, F2, F3, F4, F5, F6, F7, F8, F9, F10, F11, F12];
    tools.iter().any(|tool| key == KeyInput::Key(*tool))
}

/// A path's last three parts, such as `USER/Desktop/FILE`.
fn short(path: &std::path::Path) -> String {
    let parts: Vec<_> = path.components().collect();
    let last: std::path::PathBuf = parts[parts.len().saturating_sub(3)..].iter().collect();
    last.display().to_string()
}

/// Each caption in the player's language, a sound over or under them saying so in words.
fn captioned(lang: &shell::Language, captions: &[Caption]) -> Vec<(String, Side, f32)> {
    captions
        .iter()
        .map(|caption| {
            let words = lang.t(caption.words);
            let told = match caption.side {
                Side::Above => lang.f("%s · above", &[words.into()]),
                Side::Below => lang.f("%s · below", &[words.into()]),
                Side::Here | Side::Around(_) => words,
            };
            (told, caption.side, caption.shows)
        })
        .collect()
}

/// Said while the photo mode waits; the pad's sticks and triggers fly it too.
const PHOTO_KEYS: &str =
    "Photo mode · W A S D, Q, E fly · Shift faster · Wheel zooms · Space takes it · Esc back";

/// The results' keys that are not the UI's: R plays again, Q quits.
fn keys(heard: &Heard, presses: &mut Vec<Press>) {
    if heard.again {
        presses.push(Press::Results(ResultsPress::Again));
    }
    if heard.quit {
        presses.push(Press::Results(ResultsPress::Quit));
    }
}

fn screen_up(flow: &Flow) -> Option<Up> {
    match flow.state() {
        State::Menu | State::Making { rematch: false } => Some(Up::Menu),
        State::Credits => Some(Up::Credits),
        State::Settings { .. } => Some(Up::Settings),
        State::Paused if flow.asking().is_some() => Some(Up::Leave),
        State::Paused => Some(Up::Pause),
        State::Photo | State::Intro => None,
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
    use crate::match_loop::Control;
    use shell::main_menu::MenuInput;
    use std::path::PathBuf;

    const SIZE: [u32; 2] = [1600, 900];

    fn flow(test: &str) -> (Flow, PathBuf) {
        flow_seeded(test, 3)
    }

    fn flow_seeded(test: &str, seed: u64) -> (Flow, PathBuf) {
        let folder = std::env::temp_dir().join(format!(
            "last_one_dry-overlay-{test}-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&folder);
        let flow = Flow::new(Setup {
            data_root: PathBuf::from(bots::data_root()),
            settings_folder: folder.clone(),
            photos: crate::flow::photos_folder(&folder),
            credits: crate::flow::credits_register(),
            seed,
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
                debug_view: DebugView::Off,
                captions: &[],
                report: None,
                film: None,
            },
        )
    }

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
    fn every_caption_is_translated_and_says_what_is_over_or_under() {
        let root = std::path::PathBuf::from(bots::data_root());
        let told: Vec<&str> = sound::CueKind::ALL
            .iter()
            .filter_map(|kind| sound::captions::words(*kind))
            .chain(["Sound captions", "%s · above", "%s · below"])
            .collect();
        for code in ["fr", "es", "de", "it"] {
            let lang = shell::Language::load(code, &root);
            for words in &told {
                assert_ne!(lang.t(words), *words, "{code}: {words}");
            }
        }
        let caption = |side| Caption {
            words: "Glass breaks",
            side,
            shows: 1.0,
        };
        let english = shell::Language::english();
        let said = captioned(
            &english,
            &[caption(Side::Above), caption(Side::Around(1.0))],
        );
        assert_eq!(said[0].0, "Glass breaks · above");
        assert_eq!(
            said[1],
            ("Glass breaks".to_string(), Side::Around(1.0), 1.0)
        );
    }

    #[test]
    fn any_key_or_button_skips_the_intro_but_the_systems_and_the_f_keys() {
        let key = |code| Heard {
            pressed: vec![KeyInput::Key(code)],
            ..Heard::default()
        };
        assert!(!skips(&Heard::default()));
        for code in [KeyCode::F3, KeyCode::F8, KeyCode::SuperLeft] {
            assert!(!skips(&key(code)), "{code:?}");
        }
        assert!(skips(&key(KeyCode::KeyA)));
        let mouse = Heard {
            pressed: vec![KeyInput::Mouse(shoal_app::MouseButton::Left)],
            ..Heard::default()
        };
        assert!(skips(&mouse));
        let escape = Heard {
            escape: true,
            ..Heard::default()
        };
        assert!(skips(&escape));
        let pad = Heard {
            pad: PadHeard {
                button: Some(PadButton::West),
                ..PadHeard::default()
            },
            ..Heard::default()
        };
        assert!(skips(&pad));
    }

    #[test]
    fn the_photo_modes_words_are_translated() {
        let root = std::path::PathBuf::from(bots::data_root());
        for code in ["fr", "es", "de", "it"] {
            let lang = shell::Language::load(code, &root);
            for words in ["Photo mode", PHOTO_KEYS, "Saved to %s"] {
                assert_ne!(lang.t(words), words, "{code}: {words}");
            }
        }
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
            .any(|e| matches!(e, Effect::Control(Control::Pause(true)))));
        let (list, _) = build(&mut overlay, &flow, &quiet);
        assert!(!list.vertices.is_empty(), "the pause is drawn");
        let (_, presses) = build(&mut overlay, &flow, &escape);
        assert_eq!(presses, [Press::Pause(PauseChoice::Resume)]);

        // Menu and Quit are asked again: Stay has the focus, Esc stays, the other goes.
        let down = Heard {
            nav: Nav {
                down: true,
                ..Nav::default()
            },
            ..Heard::default()
        };
        for leaves in [PauseChoice::Menu, PauseChoice::Quit] {
            flow.press(Press::AskLeave(leaves));
            build(&mut overlay, &flow, &quiet);
            let (_, presses) = build(&mut overlay, &flow, &enter);
            assert_eq!(presses, [Press::Stay], "{leaves:?}: Enter on the first");
            let (_, presses) = build(&mut overlay, &flow, &escape);
            assert_eq!(presses, [Press::Stay], "{leaves:?}: Esc");
            build(&mut overlay, &flow, &down);
            let (_, presses) = build(&mut overlay, &flow, &enter);
            assert_eq!(presses, [Press::Pause(leaves)], "{leaves:?}: the second");
            flow.press(Press::Stay);
            build(&mut overlay, &flow, &quiet);
        }

        // The photo mode: one line drawn, Space the shutter, Esc back to the pause.
        flow.press(Press::Pause(PauseChoice::Photo));
        let space = Heard {
            space: true,
            ..Heard::default()
        };
        let (list, presses) = build(&mut overlay, &flow, &quiet);
        assert!(!list.vertices.is_empty(), "its keys are said");
        assert!(presses.is_empty());
        let (_, presses) = build(&mut overlay, &flow, &space);
        assert_eq!(presses, [Press::Shutter]);
        let (_, presses) = build(&mut overlay, &flow, &escape);
        assert_eq!(presses, [Press::PauseKey]);
        flow.press(Press::PauseKey);
        assert_eq!(flow.state(), State::Paused);

        flow.press(Press::Pause(PauseChoice::Settings));
        let (list, _) = build(&mut overlay, &flow, &quiet);
        assert!(!list.vertices.is_empty(), "the settings are drawn");
        let (_, presses) = build(&mut overlay, &flow, &escape);
        assert!(matches!(presses[..], [Press::Settings(_)]));
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[test]
    fn a_pad_alone_plays_pauses_sets_and_resumes() {
        use shell::settings_menu::SettingsInput;
        let (mut flow, folder) = flow("pad");
        let mut overlay = Overlay::new();
        let on_pad = |nav: Nav, start: bool| Heard {
            pad: PadHeard {
                nav,
                start,
                ..PadHeard::default()
            },
            ..Heard::default()
        };
        let south = on_pad(
            Nav {
                activate: true,
                ..Nav::default()
            },
            false,
        );
        let east = on_pad(
            Nav {
                back: true,
                ..Nav::default()
            },
            false,
        );
        let start = on_pad(Nav::default(), true);

        flow.in_hand(Some(shoal_app::PadFamily::Xbox));
        build(&mut overlay, &flow, &Heard::default());
        let (_, presses) = build(&mut overlay, &flow, &start);
        assert!(presses.is_empty(), "Start is no button of the menu's");
        let (_, presses) = build(&mut overlay, &flow, &south);
        assert_eq!(presses, [Press::Menu(MenuInput::Play)]);
        flow.press(Press::Menu(MenuInput::Play));
        flow.made(Ok(()));

        let (_, presses) = build(&mut overlay, &flow, &east);
        assert!(presses.is_empty(), "B pauses nothing");
        let (_, presses) = build(&mut overlay, &flow, &start);
        assert_eq!(presses, [Press::PauseKey]);
        flow.press(Press::PauseKey);
        assert!(flow.pause_model().controls.contains("RT / X shove"));
        for leaves in [&start, &east, &south] {
            let (_, presses) = build(&mut overlay, &flow, leaves);
            assert_eq!(presses, [Press::Pause(PauseChoice::Resume)]);
        }

        flow.press(Press::Pause(PauseChoice::Settings));
        flow.press(Press::Settings(SettingsInput::Page(2)));
        build(&mut overlay, &flow, &Heard::default());
        build(&mut overlay, &flow, &Heard::default());
        let said: Vec<String> = overlay.ctx.labels().into_iter().map(|l| l.text).collect();
        assert!(
            said.iter().any(|word| word == "Space"),
            "the keyboard's rows say its keys: {said:?}"
        );
        let (_, presses) = build(&mut overlay, &flow, &start);
        assert_eq!(presses, [Press::Settings(SettingsInput::Back)]);

        // The gamepad's page says its buttons; a row waiting takes B as a button, Start as Back.
        flow.press(Press::Settings(SettingsInput::Page(3)));
        build(&mut overlay, &flow, &Heard::default());
        build(&mut overlay, &flow, &Heard::default());
        let said: Vec<String> = overlay.ctx.labels().into_iter().map(|l| l.text).collect();
        for word in ["Gamepad", "RT / X", "d-pad left", "L3"] {
            assert!(said.iter().any(|said| said == word), "{word}: {said:?}");
        }
        assert!(!said.iter().any(|said| said == "Forward"), "the stick's");
        flow.press(Press::Settings(SettingsInput::Listen("grab".into())));
        build(&mut overlay, &flow, &Heard::default());
        build(&mut overlay, &flow, &Heard::default());
        let said: Vec<String> = overlay.ctx.labels().into_iter().map(|l| l.text).collect();
        assert!(
            said.iter().any(|said| said == "Press a button…"),
            "{said:?}"
        );
        let pressed = |button| Heard {
            pad: PadHeard {
                button: Some(button),
                ..east.pad
            },
            ..Heard::default()
        };
        let (_, presses) = build(&mut overlay, &flow, &pressed(PadButton::East));
        assert_eq!(presses, [Press::BindPad(PadButton::East)], "not Back");
        flow.press(Press::BindPad(PadButton::East));
        assert_eq!(flow.bindings().pad.shown("grab"), Some(PadButton::East));
        assert!(flow.pause_model().controls.contains("B grab"));
        flow.press(Press::Settings(SettingsInput::Listen("jump".into())));
        let (_, presses) = build(&mut overlay, &flow, &start);
        assert_eq!(presses, [Press::Settings(SettingsInput::Back)]);
        flow.press(Press::Settings(SettingsInput::Back));
        assert_eq!(flow.settings_menu().rebinding, None);
        flow.press(Press::Settings(SettingsInput::ResetKeys));

        flow.in_hand(None);
        flow.press(Press::Settings(SettingsInput::Back));
        assert!(flow.pause_model().controls.contains("Space jump"));
        let _ = std::fs::remove_dir_all(&folder);
    }

    /// ADR 0108.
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
        assert!(effects
            .iter()
            .any(|e| matches!(e, Effect::Control(Control::Skip(true)))));
        assert!(flow.skipping());
        let _ = std::fs::remove_dir_all(folder);
    }

    /// Bonuses off the lower left, where the readouts' plate stands (ADR 0112).
    #[cfg(feature = "dev")]
    #[test]
    fn the_finders_arrows_keep_clear_of_the_huds_boxes() {
        use crate::finder::FinderSeen;
        use crate::match_loop::Shown;
        use crate::match_start;
        use drawing::finder_marks::Lying;
        let (mut flow, folder) = flow("finder");
        let order = match_start::asked(flow.press(Press::Menu(MenuInput::Play)));
        let local_seat = order.local_seat();
        let bonuses = order.config().bonus_rules.clone().expect("bonuses");
        let mut game = match_start::made_here(order).game;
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
                    debug_view: DebugView::Off,
                    captions: &[],
                    report: None,
                    film: None,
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

    /// As the window has it, the match on its thread (ADR 0108), its frames on a clock of their own.
    #[cfg(feature = "dev")]
    #[test]
    fn a_match_skipped_from_its_plate_reaches_its_results() {
        use crate::clock::Frames;
        use crate::match_start;
        use shell::match_results::PRESS_GUARD;
        // A seed whose bots put a seat standing still out on the tug.
        let (mut flow, folder) = flow_seeded("skipped", 8);
        let tug = flow
            .menu()
            .ships(flow.lang())
            .shown
            .iter()
            .position(|name| name.to_lowercase().contains("tug"))
            .expect("the tug");
        flow.press(Press::Menu(MenuInput::Ship(tug)));
        let order = match_start::asked(flow.press(Press::Menu(MenuInput::Play)));
        let mut made = match_start::made_here(order);
        flow.made(Ok(()));
        // The seat played stands still: stepped here until it is out.
        while !made.game.now.ending.out_due {
            assert!(!made.game.done(), "the seat goes out before the end");
            made.game.step();
        }
        let frames = Frames::new();
        let ticking = made.start(frames.clone());
        let mut overlay = Overlay::new();
        let mut drawn = 0;
        let mut frame = |flow: &mut Flow, heard: &Heard| {
            drawn += 1;
            let time = f64::from(drawn) / 30.0;
            frames.set(time);
            let shown = ticking.shown();
            flow.update(100.0 + time, Some(&shown.now.ending));
            let (_, presses) = overlay.build(
                SIZE,
                &View {
                    flow: Some(flow),
                    shown: Some(&shown),
                    heard,
                    fps: None,
                    finder: None,
                    debug_view: DebugView::Off,
                    captions: &[],
                    report: None,
                    film: None,
                },
            );
            for press in presses {
                for effect in flow.press(press) {
                    // As `Play::perform` hands them on; the rest are the window's.
                    if let Effect::Control(control) = effect {
                        ticking.control(control);
                    }
                }
            }
            (shown.now.tick, overlay.labels(), drawn)
        };
        let quiet = Heard::default();
        let mut at = None;
        while at.is_none() {
            let (_, labels, drawn) = frame(&mut flow, &quiet);
            assert!(drawn < 150, "Skip to result offered within five seconds");
            at = labels
                .iter()
                .find(|(word, _, pressable)| word == "Skip to result" && *pressable)
                .map(|(_, at, _)| *at);
        }
        let at = at.expect("Skip to result offered");
        // Its press guard out, on the window's clock.
        for _ in 0..((PRESS_GUARD + 0.1) * 30.0).ceil() as i32 {
            frame(&mut flow, &quiet);
        }
        let mouse = Some((at.0 * SIZE[0] as f64, at.1 * SIZE[1] as f64));
        let (from, ..) = frame(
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
        let (mut seen, mut drawn) = (from, 0);
        // The frames come as fast as they are drawn; the skip runs on whatever their clock says.
        while flow.state() != State::Results && drawn < 1_000_000 {
            (seen, _, drawn) = frame(&mut flow, &quiet);
        }
        assert_eq!(
            flow.state(),
            State::Results,
            "skipped from {from} to {seen}"
        );
        drop(ticking);
        crate::match_loop::finish_leaving();
        let _ = std::fs::remove_dir_all(folder);
    }

    #[test]
    fn the_replays_list_and_a_replays_plate_are_drawn_and_heard() {
        use crate::match_loop::{Recording, Shown};
        use crate::match_start::{self, Order};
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
            photos: crate::flow::photos_folder(&folder),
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
        let recording = Recording {
            choices,
            rules: std::sync::Arc::clone(flow.rules()),
            store: flow.replay_store().clone(),
            keep_newest: 20,
        };
        let order = Order::Played {
            config,
            seat: -1,
            session: None,
            recording: Some(Box::new(recording)),
        };
        let mut game = match_start::made_here(order).game;
        for _ in 0..30 {
            game.step();
        }
        drop(game);

        flow.press(Press::Menu(MenuInput::Replays));
        assert_eq!(flow.replays().rows.len(), 1);
        build(&mut overlay, &flow, &quiet);
        let (_, presses) = build(&mut overlay, &flow, &enter);
        assert_eq!(presses, [Press::Replays(ReplaysChoice::Watch(0))]);
        let order = match_start::asked(flow.press(presses[0].clone()));
        let mut game = match_start::made_here(order).game;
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
                    debug_view: DebugView::Off,
                    captions: &[],
                    report: None,
                    film: None,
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
        let on_pad = |nav: Nav| Heard {
            pad: PadHeard {
                nav,
                ..PadHeard::default()
            },
            ..Heard::default()
        };
        let south = on_pad(enter.nav);
        assert_eq!(
            frame(&south).1,
            [Press::Replay(ReplayPress::Pause)],
            "once: not its plate's button too"
        );
        let up = on_pad(Nav {
            up: true,
            ..Nav::default()
        });
        assert_eq!(frame(&up).1, [Press::Replay(ReplayPress::Pace)]);
        let east = on_pad(Nav {
            back: true,
            ..Nav::default()
        });
        assert_eq!(frame(&east).1, [Press::Replay(ReplayPress::Leave)]);
        // Left and Right: ten seconds back and on, within its match.
        let (tick, seat) = (shown.now.tick, shown.now.eyes);
        assert!(seat >= 0 && tick < menus::REPLAY_STEP);
        let right = Heard {
            nav: Nav {
                right: true,
                ..Nav::default()
            },
            ..Heard::default()
        };
        let log = flow.watching().and_then(|replay| replay.log.as_ref());
        let last = log.map_or(0, |log| log.last_tick() + 1);
        assert!(last > tick);
        let on = ReplayPress::Seek {
            tick: (tick + menus::REPLAY_STEP).min(last),
            seat,
        };
        assert_eq!(frame(&right).1, [Press::Replay(on)]);
        let left = on_pad(Nav {
            left: true,
            ..Nav::default()
        });
        let back = ReplayPress::Seek { tick: 0, seat };
        assert_eq!(frame(&left).1, [Press::Replay(back)]);
        flow.press(Press::Replay(ReplayPress::Leave));
        assert_eq!(flow.state(), State::Replays);

        let (_, presses) = build(&mut overlay, &flow, &escape);
        assert_eq!(presses, [Press::Replays(ReplaysChoice::Back)]);
        let _ = std::fs::remove_dir_all(&folder);
    }
}
