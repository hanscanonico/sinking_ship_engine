//! Window, input, the fixed-step game loop and frame timing.

#[cfg(not(target_family = "wasm"))]
mod desktop;
mod fixed_step;
#[cfg(not(target_family = "wasm"))]
pub mod fullscreen;
pub mod input;
#[cfg(not(target_family = "wasm"))]
mod key_marks;
#[cfg(target_os = "macos")]
mod mac;
pub mod pacing;
pub mod pad;
#[cfg_attr(target_family = "wasm", path = "pads_web.rs")]
mod pads;
#[cfg(target_family = "wasm")]
mod page;
mod running;
mod screen_on;
#[cfg(target_family = "wasm")]
pub mod web;

use std::sync::Arc;

#[cfg(not(target_family = "wasm"))]
pub use desktop::run;
#[cfg(not(target_family = "wasm"))]
use desktop::{set_grab, surface_of};
/// `Fullscreen` for `ctx.window.set_fullscreen` (the settings' window mode).
#[cfg(not(target_family = "wasm"))]
pub use desktop::{Fullscreen, Window};
pub use fixed_step::FixedStep;
pub use input::Input;
#[cfg(not(target_family = "wasm"))]
pub use key_marks::key_mark;
#[cfg(target_os = "macos")]
pub use mac::first_language;
pub use pacing::FramePacer;
pub use pad::{Pad, PadButton, PadFamily};
use shoal_render::{GpuError, GpuOptions, JobPool, Renderer, RendererConfig};
#[cfg(target_family = "wasm")]
use web::set_grab;
#[cfg(target_family = "wasm")]
pub use web::{first_language, fullscreen, key_mark, Fullscreen, Window};
pub use winit::event::MouseButton;
pub use winit::keyboard::KeyCode;

pub struct Ctx<'a> {
    pub renderer: &'a mut Renderer,
    pub input: &'a Input,
    pub window: &'a Window,
    /// Seconds since the app started.
    pub time: f64,
    exit: &'a mut bool,
    grab: &'a mut Option<bool>,
    rumble: &'a mut (f32, f32),
    screen_on: &'a mut bool,
    pacer: &'a mut FramePacer,
}

impl Ctx<'_> {
    pub fn exit(&mut self) {
        *self.exit = true;
    }
    /// Hides and locks the mouse for mouse-look, or gives it back.
    pub fn grab_cursor(&mut self, grab: bool) {
        *self.grab = Some(grab);
    }
    /// The pad in hand's strong motor and its weak one, 0 to 1, until the next frame.
    pub fn rumble(&mut self, strong: f32, weak: f32) {
        *self.rumble = (strong, weak);
    }
    /// Until the next frame, while the window is in front.
    pub fn keep_screen_on(&mut self) {
        *self.screen_on = true;
    }
    pub fn set_vsync(&mut self, vsync: bool) {
        self.renderer.set_vsync(vsync);
    }
    /// Slept for before a frame that would come early; `None` for no cap.
    pub fn set_max_fps(&mut self, max_fps: Option<f64>) {
        self.pacer.set_max_fps(max_fps);
    }
}

pub trait Game {
    /// With the renderer ready, before the first tick.
    fn init(&mut self, ctx: &mut Ctx);
    fn tick(&mut self, ctx: &mut Ctx, dt: f64);
    /// `alpha` in [0, 1): from the last tick toward the next, for drawing to interpolate.
    fn frame(&mut self, ctx: &mut Ctx, frame_dt: f64, alpha: f64);
    /// Lost, the pointer is already let go and the keys cleared; no frame follows while hidden.
    fn focus(&mut self, _ctx: &mut Ctx, _focused: bool) {}
    /// Once, however the run ends: its own exit or the window closed.
    fn closing(&mut self) {}
}

#[derive(Clone, Debug)]
pub struct AppConfig {
    pub title: String,
    pub width: u32,
    pub height: u32,
    pub tick_hz: f64,
    /// Smoke tests and benchmarks.
    pub max_frames: Option<u64>,
    pub fullscreen: bool,
    pub vsync: bool,
    pub max_fps: Option<f64>,
    /// ADR 0063.
    pub gpu: GpuOptions,
    pub renderer: RendererConfig,
    /// The game may share it (`Renderer::job_pool`); `None` for one of a thread per core.
    pub jobs: Option<Arc<JobPool>>,
    /// Shown while the renderer is made (ADR 0091); `None` leaves it blank.
    pub splash: Option<shoal_render::Splash>,
    /// Seconds per frame whatever the wall clock says, so a recorded run plays back smooth.
    pub fixed_frame: Option<f64>,
    /// A run beside someone at the machine: no window shown, no focus, cursor or pad taken.
    pub unseen: bool,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            title: "Shoal".into(),
            width: 1600,
            height: 900,
            tick_hz: 30.0,
            max_frames: None,
            fullscreen: false,
            vsync: true,
            max_fps: None,
            gpu: GpuOptions::default(),
            renderer: RendererConfig::default(),
            jobs: None,
            splash: None,
            fixed_frame: None,
            unseen: false,
        }
    }
}

#[derive(Debug)]
pub enum AppError {
    EventLoop(winit::error::EventLoopError),
    Window(winit::error::OsError),
    Gpu(GpuError),
    /// Its device lost, or out of memory, while running.
    GpuFailed(String),
}

impl std::fmt::Display for AppError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            AppError::EventLoop(e) => write!(f, "the event loop failed: {e}"),
            AppError::Window(e) => write!(f, "the window could not be opened: {e}"),
            AppError::Gpu(e) => e.fmt(f),
            AppError::GpuFailed(why) => f.write_str(why),
        }
    }
}

impl std::error::Error for AppError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            AppError::EventLoop(e) => Some(e),
            AppError::Window(e) => Some(e),
            AppError::Gpu(e) => Some(e),
            AppError::GpuFailed(_) => None,
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct FrameTimes {
    pub frames: Vec<f32>,
    /// Frames before `frames[0]` let go to keep the memory bounded.
    pub dropped: usize,
}

impl FrameTimes {
    /// About five hours at 60 frames a second (4 MiB).
    pub const KEPT: usize = 1 << 20;

    /// The oldest half is let go when [`FrameTimes::KEPT`] are held.
    pub fn push(&mut self, ms: f32) {
        if self.frames.len() >= Self::KEPT {
            let half = self.frames.len() / 2;
            self.frames.drain(..half);
            self.dropped += half;
        }
        self.frames.push(ms);
    }

    /// From the run's `first`th frame on; those let go are left out.
    pub fn since(&self, first: usize) -> FrameTimes {
        let from = first.saturating_sub(self.dropped);
        FrameTimes {
            frames: self.frames.get(from..).unwrap_or_default().to_vec(),
            dropped: self.dropped.max(first),
        }
    }

    /// (median, p99, max), ms.
    pub fn summary(&self) -> (f32, f32, f32) {
        if self.frames.is_empty() {
            return (0.0, 0.0, 0.0);
        }
        let mut v = self.frames.clone();
        v.sort_by(|a, b| a.total_cmp(b));
        let pick = |q: f32| v[((v.len() - 1) as f32 * q).round() as usize];
        (pick(0.5), pick(0.99), *v.last().unwrap())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn summary_picks_quantiles() {
        let t = FrameTimes {
            frames: (1..=100).map(|x| x as f32).collect(),
            dropped: 0,
        };
        let (med, p99, max) = t.summary();
        assert!((med - 50.0).abs() <= 1.0);
        assert!((p99 - 99.0).abs() <= 1.0);
        assert_eq!(max, 100.0);
    }

    #[test]
    fn frame_times_stay_bounded_and_count_from_the_runs_start() {
        let mut t = FrameTimes::default();
        for i in 0..FrameTimes::KEPT + 10 {
            t.push(i as f32);
        }
        assert!(t.frames.len() <= FrameTimes::KEPT);
        assert_eq!(t.dropped + t.frames.len(), FrameTimes::KEPT + 10);
        let late = FrameTimes::KEPT;
        assert_eq!(t.since(late).frames.first(), Some(&(late as f32)));
        assert_eq!(t.since(late).frames.len(), 10);
        // Frames let go are left out, not the frames after them.
        assert_eq!(t.since(0).frames.first(), Some(&(t.dropped as f32)));
    }
}
