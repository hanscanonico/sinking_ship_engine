//! The player's settings, kept as JSON in a settings folder the client names. A file that is
//! not settings reads as the default; a setting out of its range is kept to its range.

use std::path::{Path, PathBuf};

use drawing::dusk::{self, TimeOfDay};
use drawing::graphics_quality::{self, Preset};
use serde_json::{json, Map, Value};

use crate::language;

/// The file the settings are kept in, in the settings folder.
pub const FILE_NAME: &str = "settings.json";

/// The settings file's version, written as `"version"`. A file without one is of version 0,
/// read as this one: nothing has been renamed or changed in meaning since.
pub const VERSION: i64 = 1;

/// The field of view's range, degrees.
pub const FOV_MIN: f32 = 75.0;
/// See [`FOV_MIN`].
pub const FOV_MAX: f32 = 110.0;

/// The mouse's range, degrees a pixel.
pub const MOUSE_MIN: f32 = 0.01;
/// See [`MOUSE_MIN`].
pub const MOUSE_MAX: f32 = 1.0;

/// A graphics setting left to the game.
pub const AUTOMATIC: i32 = -1;

/// The frame caps on offer; 0 for none.
pub const MAX_FPS_CHOICES: [i32; 5] = [0, 60, 120, 144, 240];

/// How the game's window stands.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Window {
    /// A window on the desktop.
    Windowed = 0,
    /// The whole screen, borderless.
    #[default]
    Borderless = 1,
    /// The whole screen, exclusive.
    Exclusive = 2,
}

impl Window {
    /// The window by its number; `None` for no such.
    pub fn from_i64(value: i64) -> Option<Window> {
        match value {
            0 => Some(Window::Windowed),
            1 => Some(Window::Borderless),
            2 => Some(Window::Exclusive),
            _ => None,
        }
    }
}

/// The settings, with the Godot game's defaults.
#[derive(Clone, Debug, PartialEq)]
pub struct GameSettings {
    /// The master volume, 0…1.
    pub master: f32,
    /// The music's volume, 0…1.
    pub music: f32,
    /// The effects' volume, 0…1.
    pub effects: f32,
    /// The mouse's turn, degrees a pixel.
    pub mouse_deg_per_pixel: f32,
    /// The mouse's up is the view's down.
    pub invert_y: bool,
    /// The field of view, degrees.
    pub fov_deg: f32,
    /// How much a hit kicks the view, 0…1.
    pub view_kick: f32,
    /// How the window stands.
    pub window: Window,
    /// Frames wait on the screen.
    pub vsync: bool,
    /// The frame cap, one of [`MAX_FPS_CHOICES`]; 0 for none.
    pub max_fps: i32,
    /// The frame rate's readout is up.
    pub show_fps: bool,
    /// The graphics preset by its number, or [`AUTOMATIC`].
    pub quality: i32,
    /// The render scale, or [`AUTOMATIC`] for the preset's.
    pub render_scale: f32,
    /// The language's code, or "" for the system's.
    pub language: String,
    /// The time of day's code.
    pub time_of_day: String,
    /// The display name last played online under (ADR 0120), "" until one has been: kept only
    /// as typed; the server's rule cleans it before any use (`online_link`).
    pub player_name: String,
    /// The server last played on, as typed on the Online screen (ADR 0120); "" for the server
    /// rules' default (`online_link::first_server`).
    pub server_url: String,
}

impl Default for GameSettings {
    fn default() -> GameSettings {
        GameSettings {
            master: 0.8,
            music: 0.6,
            effects: 1.0,
            mouse_deg_per_pixel: 0.12,
            invert_y: false,
            fov_deg: 90.0,
            view_kick: 1.0,
            window: Window::Borderless,
            vsync: true,
            max_fps: 0,
            show_fps: true,
            quality: AUTOMATIC,
            render_scale: AUTOMATIC as f32,
            language: String::new(),
            time_of_day: "afternoon".to_string(),
            player_name: String::new(),
            server_url: String::new(),
        }
    }
}

impl GameSettings {
    /// Where the settings are kept in a settings folder.
    pub fn path_in(folder: &Path) -> PathBuf {
        folder.join(FILE_NAME)
    }

    /// The settings a file holds, over the defaults; the defaults for no file or one that is not settings. Kept to their ranges.
    pub fn read(path: &Path) -> GameSettings {
        let mut settings = GameSettings::default();
        if let Ok(text) = std::fs::read_to_string(path) {
            if let Ok(Value::Object(saved)) = serde_json::from_str::<Value>(&text) {
                settings.overwrite(&saved);
            }
        }
        settings.clamp();
        settings
    }

    fn overwrite(&mut self, saved: &Map<String, Value>) {
        let number = |key: &str| saved.get(key).and_then(Value::as_f64);
        let flag = |key: &str| saved.get(key).and_then(Value::as_bool);
        let whole = |key: &str| saved.get(key).and_then(Value::as_i64);
        let text = |key: &str| saved.get(key).and_then(Value::as_str).map(str::to_string);
        let set = |field: &mut f32, key: &str| {
            if let Some(value) = number(key) {
                *field = value as f32;
            }
        };
        set(&mut self.master, "master");
        set(&mut self.music, "music");
        set(&mut self.effects, "effects");
        set(&mut self.mouse_deg_per_pixel, "mouseDegPerPixel");
        set(&mut self.fov_deg, "fovDeg");
        set(&mut self.view_kick, "viewKick");
        set(&mut self.render_scale, "renderScale");
        if let Some(value) = flag("invertY") {
            self.invert_y = value;
        }
        if let Some(value) = flag("vsync") {
            self.vsync = value;
        }
        if let Some(value) = flag("showFps") {
            self.show_fps = value;
        }
        if let Some(value) = whole("window") {
            self.window = Window::from_i64(value).unwrap_or_default();
        }
        if let Some(value) = whole("maxFps") {
            self.max_fps = value.clamp(i32::MIN as i64, i32::MAX as i64) as i32;
        }
        if let Some(value) = whole("quality") {
            self.quality = value.clamp(i32::MIN as i64, i32::MAX as i64) as i32;
        }
        if let Some(value) = text("language") {
            self.language = value;
        }
        if let Some(value) = text("timeOfDay") {
            self.time_of_day = value;
        }
        if let Some(value) = text("playerName") {
            self.player_name = value;
        }
        if let Some(value) = text("serverUrl") {
            self.server_url = value;
        }
    }

    /// The settings as JSON, under the Unity game's names.
    pub fn to_json(&self) -> String {
        let value = json!({
            "version": VERSION,
            "master": self.master,
            "music": self.music,
            "effects": self.effects,
            "mouseDegPerPixel": self.mouse_deg_per_pixel,
            "invertY": self.invert_y,
            "fovDeg": self.fov_deg,
            "viewKick": self.view_kick,
            "window": self.window as i32,
            "vsync": self.vsync,
            "maxFps": self.max_fps,
            "showFps": self.show_fps,
            "quality": self.quality,
            "renderScale": self.render_scale,
            "language": self.language,
            "timeOfDay": self.time_of_day,
            "playerName": self.player_name,
            "serverUrl": self.server_url,
        });
        serde_json::to_string_pretty(&value).unwrap_or_default()
    }

    /// Keeps the settings to their ranges and writes them to a file, making its folder; whole
    /// or not at all.
    pub fn save(&mut self, path: &Path) -> std::io::Result<()> {
        self.clamp();
        crate::files::write_whole(path, self.to_json().as_bytes())
    }

    /// Every setting kept to its range; a language not on offer is none, a time of day unknown the afternoon.
    pub fn clamp(&mut self) {
        let unit = |value: f32| {
            if value.is_nan() {
                0.0
            } else {
                value.clamp(0.0, 1.0)
            }
        };
        self.master = unit(self.master);
        self.music = unit(self.music);
        self.effects = unit(self.effects);
        self.view_kick = unit(self.view_kick);
        self.mouse_deg_per_pixel = self.mouse_deg_per_pixel.clamp(MOUSE_MIN, MOUSE_MAX);
        self.fov_deg = self.fov_deg.clamp(FOV_MIN, FOV_MAX);
        if !MAX_FPS_CHOICES.contains(&self.max_fps) {
            self.max_fps = 0;
        }
        self.quality = if self.quality < 0 {
            AUTOMATIC
        } else {
            graphics_quality::of(self.quality) as i32
        };
        self.render_scale = if self.render_scale <= 0.0 || self.render_scale.is_nan() {
            AUTOMATIC as f32
        } else {
            graphics_quality::scale(self.render_scale)
        };
        let time = dusk::parse(Some(&self.time_of_day)).unwrap_or(TimeOfDay::Afternoon);
        self.time_of_day = dusk::code(time).to_string();
        if !language::offered(&self.language) {
            self.language.clear();
        }
    }

    /// The graphics preset: the one picked, or the game's own.
    pub fn preset(&self) -> Preset {
        if self.quality == AUTOMATIC {
            graphics_quality::AUTOMATIC
        } else {
            graphics_quality::of(self.quality)
        }
    }

    /// The render scale: the one picked, else the preset's.
    pub fn render_scale(&self) -> f32 {
        if self.render_scale <= 0.0 {
            graphics_quality::row(self.preset()).render_scale
        } else {
            graphics_quality::scale(self.render_scale)
        }
    }

    /// The mouse's turn, radians a pixel.
    pub fn mouse_radians(&self) -> f64 {
        self.mouse_deg_per_pixel as f64 * std::f64::consts::PI / 180.0
    }

    /// The time of day picked.
    pub fn time_of_day(&self) -> TimeOfDay {
        dusk::parse(Some(&self.time_of_day)).unwrap_or(TimeOfDay::Afternoon)
    }
}
