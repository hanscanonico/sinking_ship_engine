//! The player's settings as JSON; a file that is not settings reads as the default.

use std::path::{Path, PathBuf};

use drawing::dusk::{self, TimeOfDay};
use drawing::graphics_quality::{self, Preset};
use serde_json::{json, Map, Value};

use crate::language;

pub const FILE_NAME: &str = "settings.json";

/// A file without one is version 0, read as this: nothing renamed or changed in meaning since.
pub const VERSION: i64 = 1;

/// Degrees.
pub const FOV_MIN: f32 = 75.0;
const FOV_MAX: f32 = 110.0;

/// Degrees a pixel.
pub const MOUSE_MIN: f32 = 0.01;
const MOUSE_MAX: f32 = 1.0;

/// Degrees a second, a pad's right stick at its rim.
pub const STICK_MIN: f32 = 60.0;
pub const STICK_MAX: f32 = 360.0;
/// Of a stick's reach.
pub const DEAD_ZONE_MIN: f32 = 0.05;
pub const DEAD_ZONE_MAX: f32 = 0.5;
/// Stops either way of what the meter aims at (ADR 0209).
pub const BRIGHTNESS_MOST: f32 = 1.0;

/// A graphics setting left to the game.
pub const AUTOMATIC: i32 = -1;

/// 0 for none.
pub const MAX_FPS_CHOICES: [i32; 5] = [0, 60, 120, 144, 240];

/// Per cent of the size the window alone gives the interface (ADR 0193).
pub const INTERFACE_SIZES: [i32; 4] = [100, 115, 130, 150];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Window {
    Windowed = 0,
    #[default]
    Borderless = 1,
    Exclusive = 2,
}

impl Window {
    pub fn from_i64(value: i64) -> Option<Window> {
        match value {
            0 => Some(Window::Windowed),
            1 => Some(Window::Borderless),
            2 => Some(Window::Exclusive),
            _ => None,
        }
    }
}

/// A GPU and its best `shoal_render::pass_ms`, kept so that its preset stays the same.
#[derive(Clone, Debug, PartialEq)]
pub struct TimedGpu {
    pub name: String,
    pub pass_ms: f32,
}

/// With the Godot game's defaults.
#[derive(Clone, Debug, PartialEq)]
pub struct GameSettings {
    /// 0…1, as the other volumes.
    pub master: f32,
    pub music: f32,
    pub effects: f32,
    /// The loud held down and the quiet brought up, for low volumes and small speakers.
    pub night_sound: bool,
    pub mono: bool,
    pub mute_in_background: bool,
    /// Sounds told in words on the HUD, each with its side (ADR 0187).
    pub captions: bool,
    pub mouse_deg_per_pixel: f32,
    /// A pad's right stick at its rim.
    pub stick_deg_per_second: f32,
    /// The share of a stick's reach that counts for nothing (ADR 0215).
    pub stick_dead_zone: f32,
    /// The right stick walks and the left looks.
    pub swap_sticks: bool,
    pub invert_y: bool,
    /// Brace and grab pressed once to hold, again to let go (ADR 0210).
    pub press_to_hold: bool,
    pub fov_deg: f32,
    /// How much a hit kicks the view, 0…1.
    pub view_kick: f32,
    /// How hard a pad shakes, 0…1.
    pub vibration: f32,
    pub window: Window,
    pub vsync: bool,
    /// One of [`MAX_FPS_CHOICES`]; 0 for none.
    pub max_fps: i32,
    pub show_fps: bool,
    /// One of [`INTERFACE_SIZES`].
    pub interface_size: i32,
    /// Bits of [`crate::lessons::Lesson`]; all of them, no tips.
    pub learned: u32,
    /// The preset by its number, or [`AUTOMATIC`].
    pub quality: i32,
    pub timed_gpu: Option<TimedGpu>,
    /// The preset where `quality` is [`AUTOMATIC`]: found at each start (`suit`), never saved.
    pub automatic: Preset,
    /// Low's own render scale on this GPU and window, found with it.
    pub low_scale: f32,
    /// [`AUTOMATIC`] for the preset's.
    pub render_scale: f32,
    /// Stops over the frame's own exposure, within [`BRIGHTNESS_MOST`].
    pub brightness: f32,
    /// "" for the system's.
    pub language: String,
    pub time_of_day: String,
    /// Kept as typed; the server's rule cleans it before any use (ADR 0120).
    pub player_name: String,
    /// "" for the server rules' default (`online_link::first_server`).
    pub server_url: String,
}

impl Default for GameSettings {
    fn default() -> GameSettings {
        GameSettings {
            master: 0.8,
            music: 0.6,
            effects: 1.0,
            night_sound: false,
            mono: false,
            mute_in_background: true,
            captions: false,
            mouse_deg_per_pixel: 0.12,
            stick_deg_per_second: 180.0,
            stick_dead_zone: 0.2,
            swap_sticks: false,
            invert_y: false,
            press_to_hold: false,
            fov_deg: 100.0,
            view_kick: 1.0,
            vibration: 1.0,
            // A page takes the whole screen only at a click: the setting's own.
            window: match cfg!(target_family = "wasm") {
                true => Window::Windowed,
                false => Window::Borderless,
            },
            vsync: true,
            max_fps: 0,
            show_fps: false,
            interface_size: 100,
            learned: 0,
            quality: AUTOMATIC,
            timed_gpu: None,
            automatic: graphics_quality::UNTIMED,
            low_scale: graphics_quality::row(Preset::Low).render_scale,
            render_scale: AUTOMATIC as f32,
            brightness: 0.0,
            language: String::new(),
            time_of_day: "afternoon".to_string(),
            player_name: String::new(),
            server_url: String::new(),
        }
    }
}

impl GameSettings {
    pub fn path_in(folder: &Path) -> PathBuf {
        folder.join(FILE_NAME)
    }

    /// Over the defaults, kept to their ranges.
    pub fn read(path: &Path) -> GameSettings {
        let mut settings = GameSettings::default();
        if let Some(saved) = crate::files::read_saved(path) {
            settings.overwrite(&saved);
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
        set(&mut self.stick_deg_per_second, "stickDegPerSecond");
        set(&mut self.stick_dead_zone, "stickDeadZone");
        set(&mut self.fov_deg, "fovDeg");
        set(&mut self.view_kick, "viewKick");
        set(&mut self.vibration, "vibration");
        set(&mut self.render_scale, "renderScale");
        set(&mut self.brightness, "brightness");
        if let Some(value) = flag("nightSound") {
            self.night_sound = value;
        }
        if let Some(value) = flag("mono") {
            self.mono = value;
        }
        if let Some(value) = flag("muteInBackground") {
            self.mute_in_background = value;
        }
        if let Some(value) = flag("soundCaptions") {
            self.captions = value;
        }
        if let Some(value) = flag("swapSticks") {
            self.swap_sticks = value;
        }
        if let Some(value) = flag("invertY") {
            self.invert_y = value;
        }
        if let Some(value) = flag("pressToHold") {
            self.press_to_hold = value;
        }
        if let Some(value) = flag("vsync") {
            self.vsync = value;
        }
        if let Some(value) = flag("showFps") {
            self.show_fps = value;
        }
        if let Some(value) = whole("learned") {
            self.learned = u32::try_from(value).unwrap_or(0) & crate::lessons::ALL;
        }
        if let Some(value) = whole("window") {
            self.window = Window::from_i64(value).unwrap_or_default();
        }
        if let Some(value) = whole("maxFps") {
            self.max_fps = value.clamp(i32::MIN as i64, i32::MAX as i64) as i32;
        }
        if let Some(value) = whole("interfaceSize") {
            self.interface_size = value.clamp(0, 1000) as i32;
        }
        if let Some(value) = whole("quality") {
            self.quality = value.clamp(i32::MIN as i64, i32::MAX as i64) as i32;
        }
        if let (Some(name), Some(pass_ms)) = (text("gpuName"), number("gpuPassMs")) {
            let pass_ms = pass_ms as f32;
            self.timed_gpu = (pass_ms > 0.0).then_some(TimedGpu { name, pass_ms });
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

    /// Under the Unity game's names.
    pub fn to_json(&self) -> String {
        let value = json!({
            "version": VERSION,
            "master": self.master,
            "music": self.music,
            "effects": self.effects,
            "nightSound": self.night_sound,
            "mono": self.mono,
            "muteInBackground": self.mute_in_background,
            "soundCaptions": self.captions,
            "mouseDegPerPixel": self.mouse_deg_per_pixel,
            "stickDegPerSecond": self.stick_deg_per_second,
            "stickDeadZone": self.stick_dead_zone,
            "swapSticks": self.swap_sticks,
            "invertY": self.invert_y,
            "pressToHold": self.press_to_hold,
            "fovDeg": self.fov_deg,
            "viewKick": self.view_kick,
            "vibration": self.vibration,
            "window": self.window as i32,
            "vsync": self.vsync,
            "maxFps": self.max_fps,
            "showFps": self.show_fps,
            "interfaceSize": self.interface_size,
            "learned": self.learned,
            "quality": self.quality,
            "gpuName": self.timed_gpu.as_ref().map(|gpu| &gpu.name),
            "gpuPassMs": self.timed_gpu.as_ref().map(|gpu| gpu.pass_ms),
            "renderScale": self.render_scale,
            "brightness": self.brightness,
            "language": self.language,
            "timeOfDay": self.time_of_day,
            "playerName": self.player_name,
            "serverUrl": self.server_url,
        });
        serde_json::to_string_pretty(&value).unwrap_or_default()
    }

    pub fn save(&mut self, path: &Path) -> std::io::Result<()> {
        self.clamp();
        crate::files::write_whole(path, self.to_json().as_bytes())
    }

    /// A language not on offer is none, a time of day unknown the afternoon.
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
        self.vibration = unit(self.vibration);
        self.mouse_deg_per_pixel = self.mouse_deg_per_pixel.clamp(MOUSE_MIN, MOUSE_MAX);
        self.stick_deg_per_second = self.stick_deg_per_second.clamp(STICK_MIN, STICK_MAX);
        self.stick_dead_zone = if self.stick_dead_zone.is_nan() {
            0.2
        } else {
            // Whole hundredths: the menu says it as a percentage.
            (self.stick_dead_zone * 100.0).round().clamp(5.0, 50.0) / 100.0
        };
        self.fov_deg = self.fov_deg.clamp(FOV_MIN, FOV_MAX);
        if !MAX_FPS_CHOICES.contains(&self.max_fps) {
            self.max_fps = 0;
        }
        if !INTERFACE_SIZES.contains(&self.interface_size) {
            self.interface_size = 100;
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
        self.brightness = if self.brightness.is_nan() {
            0.0
        } else {
            // Tenths, so that the slider's middle is none exactly.
            (self.brightness * 10.0).round().clamp(-10.0, 10.0) / 10.0 * BRIGHTNESS_MOST
        };
        let time = dusk::parse(Some(&self.time_of_day)).unwrap_or(TimeOfDay::Afternoon);
        self.time_of_day = dusk::code(time).to_string();
        if !language::offered(&self.language) {
            self.language.clear();
        }
    }

    pub fn preset(&self) -> Preset {
        if self.quality == AUTOMATIC {
            self.automatic
        } else {
            graphics_quality::of(self.quality)
        }
    }

    /// Finds what `gpu` can hold over `pixels`; `time` it if new, or if left on less than High.
    pub fn suit(&mut self, gpu: &str, pixels: u32, time: impl FnOnce() -> f32) {
        let suited = |ms| graphics_quality::suited(ms, pixels);
        let known = self.timed_gpu.as_ref().filter(|timed| timed.name == gpu);
        let mut pass_ms = known.map_or(f32::MAX, |timed| timed.pass_ms);
        let settled = self.quality != AUTOMATIC || suited(pass_ms) == Preset::High;
        // The best is kept: a GPU busy elsewhere reads slower than it is, never faster.
        if known.is_none() || !settled {
            pass_ms = pass_ms.min(time());
        }
        self.automatic = suited(pass_ms);
        self.low_scale = graphics_quality::low_scale(pass_ms, pixels);
        self.timed_gpu = Some(TimedGpu {
            name: gpu.to_string(),
            pass_ms,
        });
    }

    pub fn render_scale(&self) -> f32 {
        if self.render_scale > 0.0 {
            graphics_quality::scale(self.render_scale)
        } else if self.preset() == Preset::Low {
            self.low_scale
        } else {
            graphics_quality::row(self.preset()).render_scale
        }
    }

    pub fn mouse_radians(&self) -> f64 {
        self.mouse_deg_per_pixel as f64 * std::f64::consts::PI / 180.0
    }

    pub fn time_of_day(&self) -> TimeOfDay {
        dusk::parse(Some(&self.time_of_day)).unwrap_or(TimeOfDay::Afternoon)
    }
}
