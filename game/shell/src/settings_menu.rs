//! The settings screen as a model (the Unity game's SettingsMenu): four pages — sound,
//! controls, keys, graphics — of sliders, toggles and lists over [`GameSettings`], the
//! language under them all, and the keys' rows while one waits for a key. What each control
//! shows and what a change does; the client draws the controls, applies the settings
//! (volume, window, vsync) and binds the keys (KeyBindings is the client's).

use drawing::dusk;
use drawing::graphics_quality;

use crate::game_settings::{GameSettings, Window, MAX_FPS_CHOICES};
use crate::keys::ACTIONS;
use crate::language::{self, Language};

/// The pages, in order, as `--settings=` names them.
pub const PAGES: [&str; 4] = ["sound", "controls", "keys", "graphics"];

/// The pages' tabs, in English.
pub const PAGE_TITLES: [&str; 4] = ["Sound", "Controls", "Keys", "Graphics"];

/// The window modes as the list says them, in English, in [`Window`]'s order.
pub const WINDOWS: [&str; 3] = ["Windowed", "Borderless fullscreen", "Exclusive fullscreen"];

/// A setting the screen shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Setting {
    /// The master volume.
    Master,
    /// The music's volume.
    Music,
    /// The effects' volume.
    Effects,
    /// The mouse's turn.
    Mouse,
    /// The mouse's up is the view's down.
    InvertY,
    /// The field of view.
    Fov,
    /// How much a hit kicks the view.
    ViewKick,
    /// The window's mode.
    Window,
    /// VSync.
    Vsync,
    /// The frame cap.
    MaxFps,
    /// The frame rate's readout.
    ShowFps,
    /// The graphics preset.
    Quality,
    /// The render scale.
    RenderScale,
    /// The time of day.
    TimeOfDay,
    /// The language.
    Language,
}

/// What a control is and shows.
#[derive(Clone, Debug, PartialEq)]
pub enum Control {
    /// A slider: its range, its value, and the value as its label says it ("80%", "0,12°").
    Slider {
        /// The setting.
        setting: Setting,
        /// Its name, in the language.
        name: String,
        /// The slider's low end.
        low: f32,
        /// The slider's high end.
        high: f32,
        /// Its value.
        value: f32,
        /// The value as said.
        said: String,
    },
    /// A toggle.
    Toggle {
        /// The setting.
        setting: Setting,
        /// Its name, in the language.
        name: String,
        /// On.
        on: bool,
    },
    /// A list to pick one of.
    List {
        /// The setting.
        setting: Setting,
        /// Its name, in the language.
        name: String,
        /// The entries, in the language.
        shown: Vec<String>,
        /// The one picked.
        index: usize,
        /// A line under it: the preset's summary.
        hint: String,
    },
    /// A key's row: the action's title and the key bound, or that it waits for one.
    Key {
        /// The action.
        action: String,
        /// Its title, in the language.
        title: String,
        /// The key as bound, or "Press a key…", or "Replay's key" when refused.
        said: String,
    },
}

/// A change made on the screen.
#[derive(Clone, Debug, PartialEq)]
pub enum SettingsInput {
    /// A page's tab.
    Page(usize),
    /// A slider moved.
    Slider(Setting, f32),
    /// A toggle flipped.
    Toggle(Setting, bool),
    /// A list's entry picked.
    List(Setting, usize),
    /// A key's row pressed: it waits for a key.
    Listen(String),
    /// The waiting row heard a key: bound, or refused as clashing with a replay's.
    Heard {
        /// It was bound.
        bound: bool,
        /// It clashes with a replay's key.
        clashes: bool,
    },
    /// The keys' reset.
    ResetKeys,
    /// The settings' reset (all but the language).
    Defaults,
    /// Back, Escape or Start.
    Back,
}

/// What a change asks of the game.
#[derive(Clone, Debug, PartialEq)]
pub enum SettingsAction {
    /// The settings changed: apply them (volume, vsync); the window too where it changed.
    Apply {
        /// The window's mode changed.
        window: bool,
    },
    /// Speak another language from now on.
    UseLanguage(String),
    /// Bind the next key or button heard to an action.
    Listen(String),
    /// Stop waiting for a key.
    StopListening,
    /// Put the keys back to the game's.
    ResetKeys,
    /// Save the settings and the keys, and close.
    Close,
}

/// The screen's state: the page up, and the key row waiting.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SettingsMenu {
    /// The page up.
    pub page: usize,
    /// The action whose row waits for a key, if any.
    pub rebinding: Option<String>,
    /// The key last heard clashed with a replay's.
    pub refused: bool,
}

fn percent(value: f32) -> String {
    format!("{}%", (value * 100.0).round() as i32)
}

impl SettingsMenu {
    /// The screen opened on a page (clamped to the pages there are).
    pub fn open(page: usize) -> SettingsMenu {
        SettingsMenu {
            page: page.min(PAGES.len() - 1),
            ..SettingsMenu::default()
        }
    }

    /// The page `--settings=` names, if any.
    pub fn argued(name: &str) -> Option<usize> {
        PAGES.iter().position(|page| *page == name)
    }

    /// The page up's controls, then the language's, as the settings stand. `key_word` names an action's key as bound.
    pub fn controls(
        &self,
        lang: &Language,
        settings: &GameSettings,
        key_word: &dyn Fn(&str) -> String,
        key_title: &dyn Fn(&str) -> String,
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
            ],
            2 => ACTIONS
                .iter()
                .map(|action| Control::Key {
                    action: action.to_string(),
                    title: key_title(action),
                    said: if self.rebinding.as_deref() == Some(*action) {
                        t(if self.refused {
                            "Replay's key"
                        } else {
                            "Press a key…"
                        })
                    } else {
                        key_word(action)
                    },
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

    /// A change: the settings changed as it says, kept to their ranges, and what it asks of the game.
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
                    Setting::Fov => settings.fov_deg = value.round(),
                    Setting::ViewKick => settings.view_kick = value,
                    Setting::RenderScale => settings.render_scale = graphics_quality::scale(value),
                    _ => return None,
                }
                changed(settings)
            }
            SettingsInput::Toggle(setting, on) => {
                match setting {
                    Setting::InvertY => settings.invert_y = on,
                    Setting::Vsync => settings.vsync = on,
                    Setting::ShowFps => settings.show_fps = on,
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
                if !ACTIONS.contains(&action.as_str()) {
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
                // The language stays as it was chosen: a reset of the look and the sound does not unsay the menu.
                *settings = GameSettings {
                    language: settings.language.clone(),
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
