//! The player's settings and keys, changed and kept.

use super::{Effect, Flow, State, Under};
use crate::bindings::{KeyInput, Marks};
use shell::settings_menu::{SettingsAction, SettingsInput, SettingsMenu};
use shell::{GameSettings, Language};
use shoal_app::PadButton;
use std::path::Path;

impl Flow {
    pub(super) fn say_keys(&mut self) {
        self.keys = match self.pad {
            Some(family) => self.bindings.pad.words(&self.lang, family),
            None => self.keyboard_words(),
        };
        if self.pad.is_some() && self.settings.swap_sticks {
            let walks = std::mem::replace(&mut self.keys.looking, self.lang.t("Left stick"));
            for way in shell::keys::WALKING {
                self.keys.set(way, &walks, &walks);
            }
        }
    }

    /// The keys', whatever is in hand.
    pub fn keyboard_words(&self) -> shell::KeyWords {
        self.bindings.words(&self.lang, &self.marks)
    }

    /// The hints name the keys as the keyboard in use prints them (ADR 0592).
    pub fn on_keyboard(&mut self, marks: Marks) {
        if marks != self.marks {
            self.marks = marks;
            self.say_keys();
        }
    }

    /// What quality left to the game is on this GPU and window (ADR 0560); a new time is saved.
    pub fn suit_gpu(&mut self, r: &shoal_render::Renderer) {
        let (width, height) = r.size();
        let timed = self.settings.timed_gpu.clone();
        self.settings.suit(&r.ctx.info.name, width * height, || {
            shoal_render::pass_ms(&r.ctx).unwrap_or(drawing::graphics_quality::TOO_SLOW)
        });
        log::info!(
            "graphics: {:?} suits {:?} at {width}x{height}; drawn on {:?}",
            self.settings.automatic,
            self.settings.timed_gpu,
            self.settings.preset()
        );
        if self.settings.timed_gpu != timed {
            self.save_settings();
        }
    }

    pub(super) fn open_settings(&mut self, under: Under) {
        self.settings_menu = SettingsMenu::open(self.settings_menu.page);
        self.state = State::Settings { under };
    }

    pub(super) fn settings_input(&mut self, under: Under, input: SettingsInput) -> Vec<Effect> {
        match self.settings_menu.input(&mut self.settings, input) {
            Some(SettingsAction::Apply { window }) => {
                // The sticks swapped: the hints name the other.
                self.say_keys();
                self.menu.time = self.settings.time_of_day();
                vec![Effect::ApplySettings { window }]
            }
            Some(SettingsAction::UseLanguage(code)) => {
                self.lang = Language::load(&code, &self.data_root);
                self.say_keys();
                vec![Effect::ApplySettings { window: false }]
            }
            Some(SettingsAction::Close) => {
                self.save_chosen();
                self.state = match under {
                    Under::Menu => State::Menu,
                    Under::Pause => State::Paused,
                };
                Vec::new()
            }
            Some(SettingsAction::ResetKeys) => {
                if self.settings_menu.hears_pad() {
                    self.bindings.pad.reset();
                } else {
                    self.bindings.reset();
                }
                self.say_keys();
                Vec::new()
            }
            // The row waiting is the settings screen's; the overlay hands the key in (Bind).
            Some(SettingsAction::Listen(_) | SettingsAction::StopListening) | None => Vec::new(),
        }
    }

    /// The key for the row waiting, if it is a key's.
    pub(super) fn bind_key(&mut self, under: Under, key: KeyInput) -> Vec<Effect> {
        let waiting = self.settings_menu.rebinding;
        let Some(action) = waiting.filter(|_| !self.settings_menu.hears_pad()) else {
            return Vec::new();
        };
        let clashes = self.bindings.clashes(action, key);
        let bound = self.bindings.bind(action, key);
        self.heard_for_row(under, bound, clashes)
    }

    /// The button for the row waiting, if it is on the gamepad's page.
    pub(super) fn bind_pad(&mut self, under: Under, button: PadButton) -> Vec<Effect> {
        let waiting = self.settings_menu.rebinding;
        let Some(action) = waiting.filter(|_| self.settings_menu.hears_pad()) else {
            return Vec::new();
        };
        let bound = self.bindings.pad.bind(action, button);
        self.heard_for_row(under, bound, false)
    }

    fn heard_for_row(&mut self, under: Under, bound: bool, clashes: bool) -> Vec<Effect> {
        if bound {
            self.say_keys();
        }
        self.settings_input(under, SettingsInput::Heard { bound, clashes })
    }

    /// The game closes: settings still open are kept as if Back were pressed.
    pub fn closing(&mut self) {
        if matches!(self.state, State::Settings { .. }) {
            self.save_chosen();
        }
    }

    fn save_chosen(&mut self) {
        self.save_settings();
        self.save_bindings();
    }

    pub(super) fn save_settings(&mut self) {
        if let Err(why) = self.settings.save(&self.settings_path) {
            log::warn!(
                "the settings could not be saved to {}: {why}",
                self.settings_path.display()
            );
        }
    }

    /// No file written for the game's own keys where there was none.
    fn save_bindings(&self) {
        if self.bindings.is_default() && !shoal_os::exists(&self.bindings_path) {
            return;
        }
        if let Err(why) = self.bindings.save(&self.bindings_path) {
            log::warn!(
                "the keys could not be saved to {}: {why}",
                self.bindings_path.display()
            );
        }
    }
}

/// The settings', else the system's, else English.
pub(super) fn language_of(settings: &GameSettings, system: &str, data_root: &Path) -> Language {
    let code = shell::language::chosen("", &settings.language, system);
    Language::load(&code, data_root)
}
