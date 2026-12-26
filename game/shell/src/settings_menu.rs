//! The settings screen as a model: four pages of controls over [`GameSettings`].

use drawing::dusk;
use drawing::graphics_quality;

use crate::game_settings::{
    GameSettings, Window, BRIGHTNESS_MOST, DEAD_ZONE_MAX, DEAD_ZONE_MIN, INTERFACE_SIZES,
    MAX_FPS_CHOICES, STICK_MAX, STICK_MIN,
};
use crate::keys::{ACTIONS, PAD_ACTIONS};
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
        action: String,
        title: String,
        /// The key or button as bound, or "Press a key…", or "Replay's key" when refused.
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
    Listen(String),
    /// Refused unbound when it clashes with a replay's key.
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
    Listen(String),
    StopListening,
    ResetKeys,
    /// Save the settings and the keys, and close.
    Close,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SettingsMenu {
    pub page: usize,
    /// The action whose row waits for a key, if any.
    pub rebinding: Option<String>,
    /// The key last heard clashed with a replay's.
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
        key_word: &dyn Fn(&str) -> String,
        key_title: &dyn Fn(&str) -> String,
        pad_word: &dyn Fn(&str) -> String,
    ) -> Vec<Control> {
        let t = |text: &str| lang.t(text);
        let slider = |setting, name: &str, low, high, value: f32, said: String| Control::Slider {
            setting,
            name: t(name),
            low,
            high,
            value,
            said,
        };
        let toggle = |setting, name: &str, on| Control::Toggle {
            setting,
            name: t(name),
            on,
        };
        let list =
            |setting, name: &str, shown: Vec<String>, index: usize, hint: String| Control::List {
                setting,
                name: t(name),
                shown,
                index,
                hint,
            };
        let mut controls = match self.page {
            0 => vec![
                slider(
                    Setting::Master,
                    "Master volume",
                    0.0,
                    1.0,
                    settings.master,
                    percent(settings.master),
                ),
                slider(
                    Setting::Music,
                    "Music",
                    0.0,
                    1.0,
                    settings.music,
                    percent(settings.music),
                ),
                slider(
                    Setting::Effects,
                    "Effects",
                    0.0,
                    1.0,
                    settings.effects,
                    percent(settings.effects),
                ),
                toggle(Setting::NightSound, "Night mode", settings.night_sound),
                toggle(Setting::Mono, "Mono sound", settings.mono),
                toggle(
                    Setting::MuteInBackground,
                    "Mute in background",
                    settings.mute_in_background,
                ),
                toggle(Setting::Captions, "Sound captions", settings.captions),
            ],
            1 => vec![
                slider(
                    Setting::Mouse,
                    "Mouse sensitivity",
                    0.01,
                    0.5,
                    settings.mouse_deg_per_pixel,
                    lang.decimal(settings.mouse_deg_per_pixel as f64, 2, false) + "°",
                ),
                slider(
                    Setting::Stick,
                    "Stick sensitivity",
                    STICK_MIN,
                    STICK_MAX,
                    settings.stick_deg_per_second,
                    format!("{}°/s", settings.stick_deg_per_second.round() as i32),
                ),
                slider(
                    Setting::DeadZone,
                    "Stick dead zone",
                    DEAD_ZONE_MIN,
                    DEAD_ZONE_MAX,
                    settings.stick_dead_zone,
                    percent(settings.stick_dead_zone),
                ),
                toggle(Setting::SwapSticks, "Swap sticks", settings.swap_sticks),
                toggle(Setting::InvertY, "Invert Y", settings.invert_y),
                slider(
                    Setting::Fov,
                    "Field of view",
                    75.0,
                    110.0,
                    settings.fov_deg,
                    format!("{}°", settings.fov_deg.round() as i32),
                ),
                slider(
                    Setting::ViewKick,
                    "View kick",
                    0.0,
                    1.0,
                    settings.view_kick,
                    percent(settings.view_kick),
                ),
                slider(
                    Setting::Vibration,
                    "Vibration",
                    0.0,
                    1.0,
                    settings.vibration,
                    percent(settings.vibration),
                ),
                toggle(
                    Setting::PressToHold,
                    "Toggle brace and grab",
                    settings.press_to_hold,
                ),
                toggle(
                    Setting::Tips,
                    "Tips for new players",
                    settings.learned != lessons::ALL,
                ),
            ],
            2 => ACTIONS
                .iter()
                .map(|action| {
                    let waiting = self.rebinding.as_deref() == Some(*action);
                    Control::Key {
                        action: action.to_string(),
                        title: key_title(action),
                        said: match (waiting, self.refused) {
                            (true, true) => t("Replay's key"),
                            (true, false) => t("Press a key…"),
                            _ => key_word(action),
                        },
                        waiting,
                    }
                })
                .collect(),
            PAD_PAGE => PAD_ACTIONS
                .iter()
                .map(|action| {
                    let waiting = self.rebinding.as_deref() == Some(*action);
                    Control::Key {
                        action: action.to_string(),
                        title: key_title(action),
                        said: if waiting {
                            t("Press a button…")
                        } else {
                            pad_word(action)
                        },
                        waiting,
                    }
                })
                .collect(),
            _ => {
                let preset = settings.preset();
                vec![
                    list(
                        Setting::Window,
                        "Window mode",
                        WINDOWS.iter().map(|name| t(name)).collect(),
                        settings.window as usize,
                        String::new(),
                    ),
                    toggle(Setting::Vsync, "VSync", settings.vsync),
                    list(
                        Setting::MaxFps,
                        "Max FPS",
                        MAX_FPS_CHOICES
                            .iter()
                            .map(|fps| {
                                if *fps == 0 {
                                    t("Unlimited")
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
                    toggle(Setting::ShowFps, "Show FPS", settings.show_fps),
                    list(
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
                        Setting::Quality,
                        "Quality",
                        graphics_quality::ROWS
                            .iter()
                            .map(|row| t(row.name))
                            .collect(),
                        preset as usize,
                        t(graphics_quality::row(preset).summary),
                    ),
                    slider(
                        Setting::RenderScale,
                        "Render scale",
                        graphics_quality::SCALE_MIN,
                        graphics_quality::SCALE_MAX,
                        settings.render_scale(),
                        percent(settings.render_scale()),
                    ),
                    slider(
                        Setting::Brightness,
                        "Brightness",
                        -BRIGHTNESS_MOST,
                        BRIGHTNESS_MOST,
                        settings.brightness,
                        signed_tenths(settings.brightness),
                    ),
                    list(
                        Setting::TimeOfDay,
                        "Time of day",
                        dusk::NAMES.iter().map(|name| t(name)).collect(),
                        settings.time_of_day() as usize,
                        String::new(),
                    ),
                ]
            }
        };
        let code = if settings.language.is_empty() {
            lang.code()
        } else {
            &settings.language
        };
        controls.push(list(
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
        ));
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
                let rows: &[&str] = if self.hears_pad() {
                    &PAD_ACTIONS
                } else {
                    &ACTIONS
                };
                if !rows.contains(&action.as_str()) {
                    return None;
                }
                self.rebinding = Some(action.clone());
                self.refused = false;
                Some(SettingsAction::Listen(action))
            }
            SettingsInput::Heard { bound, clashes } => {
                self.rebinding.as_ref()?;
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
                // A reset of the look and the sound does not unsay the menu's language, nor the GPU.
                *settings = GameSettings {
                    language: settings.language.clone(),
                    timed_gpu: settings.timed_gpu.clone(),
                    automatic: settings.automatic,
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
