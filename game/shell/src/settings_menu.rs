//! The settings screen as a model: four pages of controls over [`GameSettings`].

use drawing::dusk;
use drawing::graphics_quality;

use crate::game_settings::{
    GameSettings, Window, BRIGHTNESS_MOST, DEAD_ZONE_MAX, DEAD_ZONE_MIN, INTERFACE_SIZES,
    MAX_FPS_CHOICES, STICK_MAX, STICK_MIN,
};
use crate::keys::{Action, ACTIONS, PAD_ACTIONS};
use crate::language::{self, Language};
use crate::lessons;

/// As `--settings=` names them.
pub const PAGES: [&str; 5] = ["sound", "controls", "keys", "pad", "graphics"];

pub const PAGE_TITLES: [&str; 5] = ["Sound", "Controls", "Keys", "Gamepad", "Graphics"];

const PAD_PAGE: usize = 3;

/// In [`Window`]'s order.
pub const WINDOWS: [&str; 3] = ["Windowed", "Borderless fullscreen", "Exclusive fullscreen"];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Setting {
    Master,
    Music,
    Effects,
    NightSound,
    Mono,
    MuteInBackground,
    Captions,
    Mouse,
    Stick,
    DeadZone,
    SwapSticks,
    Vibration,
    InvertY,
    PressToHold,
    Fov,
    ViewKick,
    Window,
    Vsync,
    MaxFps,
    ShowFps,
    InterfaceSize,
    Tips,
    Quality,
    RenderScale,
    Brightness,
    TimeOfDay,
    Language,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Control {
    Slider {
        setting: Setting,
        name: String,
        low: f32,
        high: f32,
        value: f32,
        /// As its label says it ("80%", "0,12°").
        said: String,
    },
    Toggle {
        setting: Setting,
        name: String,
        on: bool,
    },
    List {
        setting: Setting,
        name: String,
        shown: Vec<String>,
        index: usize,
        /// A line under it: the preset's summary.
        hint: String,
    },
    Key {
        action: Action,
        title: String,
        /// The key or button as bound, or "Press a key…", or why the one pressed was refused.
        said: String,
        waiting: bool,
    },
}

#[derive(Clone, Debug, PartialEq)]
pub enum SettingsInput {
    Page(usize),
    Slider(Setting, f32),
    Toggle(Setting, bool),
    List(Setting, usize),
    /// A key's row pressed: it waits for a key.
    Listen(Action),
    /// Unbound, `clashes` says the row tells why: a replay's key, or for the pause one in use.
    Heard {
        bound: bool,
        clashes: bool,
    },
    ResetKeys,
    /// All but the language.
    Defaults,
    /// Back, Escape or Start.
    Back,
}

#[derive(Clone, Debug, PartialEq)]
pub enum SettingsAction {
    /// Apply them (volume, vsync); the window too where it changed.
    Apply {
        window: bool,
    },
    UseLanguage(String),
    /// Bind the next key or button heard to an action.
    Listen(Action),
    StopListening,
    ResetKeys,
    /// Save the settings and the keys, and close.
    Close,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SettingsMenu {
    pub page: usize,
    /// The action whose row waits for a key, if any.
    pub rebinding: Option<Action>,
    /// The key last heard clashed (`SettingsInput::Heard`).
    pub refused: bool,
}

/// "+3" for 0.3: no decimal mark to translate.
fn signed_tenths(value: f32) -> String {
    match (value * 10.0).round() as i32 {
        0 => "0".to_string(),
        tenths => format!("{tenths:+}"),
    }
}

fn percent(value: f32) -> String {
    format!("{}%", (value * 100.0).round() as i32)
}

fn slider(
    lang: &Language,
    setting: Setting,
    name: &str,
    (low, high): (f32, f32),
    value: f32,
    said: String,
) -> Control {
    Control::Slider {
        setting,
        name: lang.t(name),
        low,
        high,
        value,
        said,
    }
}

/// From none to all of it.
fn share(lang: &Language, setting: Setting, name: &str, value: f32) -> Control {
    slider(lang, setting, name, (0.0, 1.0), value, percent(value))
}

fn toggle(lang: &Language, setting: Setting, name: &str, on: bool) -> Control {
    Control::Toggle {
        setting,
        name: lang.t(name),
        on,
    }
}

fn list(
    lang: &Language,
    setting: Setting,
    name: &str,
    shown: Vec<String>,
    index: usize,
    hint: String,
) -> Control {
    Control::List {
        setting,
        name: lang.t(name),
        shown,
        index,
        hint,
    }
}

fn sounds(lang: &Language, settings: &GameSettings) -> Vec<Control> {
    vec![
        share(lang, Setting::Master, "Master volume", settings.master),
        share(lang, Setting::Music, "Music", settings.music),
        share(lang, Setting::Effects, "Effects", settings.effects),
        toggle(
            lang,
            Setting::NightSound,
            "Night mode",
            settings.night_sound,
        ),
        toggle(lang, Setting::Mono, "Mono sound", settings.mono),
        toggle(
            lang,
            Setting::MuteInBackground,
            "Mute in background",
            settings.mute_in_background,
        ),
        toggle(lang, Setting::Captions, "Sound captions", settings.captions),
    ]
}

fn feel(lang: &Language, settings: &GameSettings) -> Vec<Control> {
    vec![
        slider(
            lang,
            Setting::Mouse,
            "Mouse sensitivity",
            (0.01, 0.5),
            settings.mouse_deg_per_pixel,
            lang.decimal(settings.mouse_deg_per_pixel as f64, 2, false) + "°",
        ),
        slider(
            lang,
            Setting::Stick,
            "Stick sensitivity",
            (STICK_MIN, STICK_MAX),
            settings.stick_deg_per_second,
            format!("{}°/s", settings.stick_deg_per_second.round() as i32),
        ),
        slider(
            lang,
            Setting::DeadZone,
            "Stick dead zone",
            (DEAD_ZONE_MIN, DEAD_ZONE_MAX),
            settings.stick_dead_zone,
            percent(settings.stick_dead_zone),
        ),
        toggle(
            lang,
            Setting::SwapSticks,
            "Swap sticks",
            settings.swap_sticks,
        ),
        toggle(lang, Setting::InvertY, "Invert Y", settings.invert_y),
        slider(
            lang,
            Setting::Fov,
            "Field of view",
            (75.0, 110.0),
            settings.fov_deg,
            format!("{}°", settings.fov_deg.round() as i32),
        ),
        share(lang, Setting::ViewKick, "View kick", settings.view_kick),
        share(lang, Setting::Vibration, "Vibration", settings.vibration),
        toggle(
            lang,
            Setting::PressToHold,
            "Toggle brace and grab",
            settings.press_to_hold,
        ),
        toggle(
            lang,
            Setting::Tips,
            "Tips for new players",
            settings.learned != lessons::ALL,
        ),
    ]
}

fn picture(lang: &Language, settings: &GameSettings) -> Vec<Control> {
    let preset = settings.preset();
    vec![
        list(
            lang,
            Setting::Window,
            "Window mode",
            WINDOWS.iter().map(|name| lang.t(name)).collect(),
            settings.window as usize,
            String::new(),
        ),
        toggle(lang, Setting::Vsync, "VSync", settings.vsync),
        list(
            lang,
            Setting::MaxFps,
            "Max FPS",
            MAX_FPS_CHOICES
                .iter()
                .map(|fps| {
                    if *fps == 0 {
                        lang.t("Unlimited")
                    } else {
                        fps.to_string()
                    }
                })
                .collect(),
            MAX_FPS_CHOICES
                .iter()
                .position(|fps| *fps == settings.max_fps)
                .unwrap_or(0),
            String::new(),
        ),
        toggle(lang, Setting::ShowFps, "Show FPS", settings.show_fps),
        list(
            lang,
            Setting::InterfaceSize,
            "Interface size",
            INTERFACE_SIZES
                .iter()
                .map(|size| format!("{size}%"))
                .collect(),
            INTERFACE_SIZES
                .iter()
                .position(|size| *size == settings.interface_size)
                .unwrap_or(0),
            String::new(),
        ),
        list(
            lang,
            Setting::Quality,
            "Quality",
            graphics_quality::ROWS
                .iter()
                .map(|row| lang.t(row.name))
                .collect(),
            preset as usize,
            lang.t(graphics_quality::row(preset).summary),
        ),
        slider(
            lang,
            Setting::RenderScale,
            "Render scale",
            (graphics_quality::SCALE_MIN, graphics_quality::SCALE_MAX),
            settings.render_scale(),
            percent(settings.render_scale()),
        ),
        slider(
            lang,
            Setting::Brightness,
            "Brightness",
            (-BRIGHTNESS_MOST, BRIGHTNESS_MOST),
            settings.brightness,
            signed_tenths(settings.brightness),
        ),
        list(
            lang,
            Setting::TimeOfDay,
            "Time of day",
            dusk::NAMES.iter().map(|name| lang.t(name)).collect(),
            settings.time_of_day() as usize,
            String::new(),
        ),
    ]
}

fn languages(lang: &Language, settings: &GameSettings) -> Control {
    let code = if settings.language.is_empty() {
        lang.code()
    } else {
        &settings.language
    };
    list(
        lang,
        Setting::Language,
        "Language",
        language::NAMES
            .iter()
            .map(|(_, name)| name.to_string())
            .collect(),
        language::codes()
            .iter()
            .position(|c| *c == code)
            .unwrap_or(0),
        String::new(),
    )
}

impl SettingsMenu {
    pub fn open(page: usize) -> SettingsMenu {
        SettingsMenu {
            page: page.min(PAGES.len() - 1),
            ..SettingsMenu::default()
        }
    }

    /// Its rows are a pad's buttons: one waiting takes the next button, not the next key.
    pub fn hears_pad(&self) -> bool {
        self.page == PAD_PAGE
    }

    /// The page up's controls, then the language's.
    pub fn controls(
        &self,
        lang: &Language,
        settings: &GameSettings,
        key_word: &dyn Fn(Action) -> String,
        key_title: &dyn Fn(Action) -> String,
        pad_word: &dyn Fn(Action) -> String,
    ) -> Vec<Control> {
        let key = |action, asked: &dyn Fn() -> String, word: &dyn Fn(Action) -> String| {
            let waiting = self.rebinding == Some(action);
            Control::Key {
                action,
                title: key_title(action),
                said: if waiting { asked() } else { word(action) },
                waiting,
            }
        };
        let mut controls = match self.page {
            0 => sounds(lang, settings),
            1 => feel(lang, settings),
            2 => ACTIONS
                .into_iter()
                .map(|action| {
                    key(
                        action,
                        &|| match self.refused {
                            true if action == Action::Pause => lang.t("Key in use"),
                            true => lang.t("Replay's key"),
                            false => lang.t("Press a key…"),
                        },
                        key_word,
                    )
                })
                .collect(),
            PAD_PAGE => PAD_ACTIONS
                .into_iter()
                .map(|action| key(action, &|| lang.t("Press a button…"), pad_word))
                .collect(),
            _ => picture(lang, settings),
        };
        controls.push(languages(lang, settings));
        controls
    }

    /// The settings changed as it says, kept to their ranges, and what it asks of the game.
    pub fn input(
        &mut self,
        settings: &mut GameSettings,
        input: SettingsInput,
    ) -> Option<SettingsAction> {
        let changed = |settings: &mut GameSettings| {
            settings.clamp();
            Some(SettingsAction::Apply { window: false })
        };
        match input {
            SettingsInput::Page(page) => {
                self.page = page.min(PAGES.len() - 1);
                let waiting = self.rebinding.take().is_some();
                self.refused = false;
                waiting.then_some(SettingsAction::StopListening)
            }
            SettingsInput::Slider(setting, value) => {
                match setting {
                    Setting::Master => settings.master = value,
                    Setting::Music => settings.music = value,
                    Setting::Effects => settings.effects = value,
                    Setting::Mouse => settings.mouse_deg_per_pixel = value,
                    Setting::Stick => settings.stick_deg_per_second = value.round(),
                    Setting::DeadZone => settings.stick_dead_zone = value,
                    Setting::Fov => settings.fov_deg = value.round(),
                    Setting::ViewKick => settings.view_kick = value,
                    Setting::Vibration => settings.vibration = value,
                    Setting::RenderScale => settings.render_scale = graphics_quality::scale(value),
                    Setting::Brightness => settings.brightness = value,
                    _ => return None,
                }
                changed(settings)
            }
            SettingsInput::Toggle(setting, on) => {
                match setting {
                    Setting::NightSound => settings.night_sound = on,
                    Setting::Mono => settings.mono = on,
                    Setting::MuteInBackground => settings.mute_in_background = on,
                    Setting::Captions => settings.captions = on,
                    Setting::InvertY => settings.invert_y = on,
                    Setting::SwapSticks => settings.swap_sticks = on,
                    Setting::PressToHold => settings.press_to_hold = on,
                    Setting::Vsync => settings.vsync = on,
                    Setting::ShowFps => settings.show_fps = on,
                    Setting::Tips => settings.learned = if on { 0 } else { lessons::ALL },
                    _ => return None,
                }
                changed(settings)
            }
            SettingsInput::List(setting, at) => match setting {
                Setting::Window => {
                    settings.window = Window::from_i64(at as i64).unwrap_or_default();
                    Some(SettingsAction::Apply { window: true })
                }
                Setting::MaxFps => {
                    settings.max_fps = MAX_FPS_CHOICES.get(at).copied().unwrap_or(0);
                    changed(settings)
                }
                Setting::InterfaceSize => {
                    settings.interface_size = INTERFACE_SIZES.get(at).copied().unwrap_or(100);
                    changed(settings)
                }
                Setting::Quality => {
                    // The player's choice from then on; a scale left to the preset follows it.
                    settings.quality = at.min(graphics_quality::ROWS.len() - 1) as i32;
                    changed(settings)
                }
                Setting::TimeOfDay => {
                    settings.time_of_day = dusk::CODES
                        .get(at)
                        .copied()
                        .unwrap_or("afternoon")
                        .to_string();
                    changed(settings)
                }
                Setting::Language => {
                    let codes = language::codes();
                    let code = codes[at.min(codes.len() - 1)].to_string();
                    settings.language = code.clone();
                    Some(SettingsAction::UseLanguage(code))
                }
                _ => None,
            },
            SettingsInput::Listen(action) => {
                let rows: &[Action] = if self.hears_pad() {
                    &PAD_ACTIONS
                } else {
                    &ACTIONS
                };
                if !rows.contains(&action) {
                    return None;
                }
                self.rebinding = Some(action);
                self.refused = false;
                Some(SettingsAction::Listen(action))
            }
            SettingsInput::Heard { bound, clashes } => {
                self.rebinding?;
                if bound {
                    self.rebinding = None;
                    self.refused = false;
                    Some(SettingsAction::StopListening)
                } else {
                    self.refused = clashes;
                    None
                }
            }
            SettingsInput::ResetKeys => {
                self.rebinding = None;
                self.refused = false;
                Some(SettingsAction::ResetKeys)
            }
            SettingsInput::Defaults => {
                // What is not this screen's look, sound or feel stays: a name typed, a GPU timed.
                *settings = GameSettings {
                    language: settings.language.clone(),
                    timed_gpu: settings.timed_gpu.clone(),
                    automatic: settings.automatic,
                    low_scale: settings.low_scale,
                    player_name: settings.player_name.clone(),
                    server_url: settings.server_url.clone(),
                    ..GameSettings::default()
                };
                Some(SettingsAction::Apply { window: true })
            }
            SettingsInput::Back => {
                if self.rebinding.take().is_some() {
                    self.refused = false;
                    return Some(SettingsAction::StopListening);
                }
                Some(SettingsAction::Close)
            }
        }
    }
}
