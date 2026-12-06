//! Window, input, the fixed-step game loop and frame timing.
//!
//! A game implements [`Game`]; [`run`] opens the window, makes the [`Renderer`] on the discrete
//! GPU and calls the game: `tick` at a fixed rate (the sim's 30 Hz), `frame` once per display
//! frame with how far the next tick has come, so drawing can interpolate. Frames wait on the
//! screen (vsync) or not, and may be capped to a rate ([`FramePacer`]): both set in
//! [`AppConfig`] and changed at run time through [`Ctx`].

pub mod input;
pub mod pacing;

use std::sync::Arc;
use std::time::{Duration, Instant};

pub use input::Input;
pub use pacing::FramePacer;
use shoal_render::{GpuContext, Renderer};
use winit::application::ApplicationHandler;
pub use winit::event::MouseButton;
use winit::event::{DeviceEvent, DeviceId, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
pub use winit::keyboard::KeyCode;
/// For `ctx.window.set_fullscreen` (the settings' window mode).
pub use winit::window::Fullscreen;
use winit::window::{CursorGrabMode, Window, WindowId};

/// What the loop hands the game each call.
pub struct Ctx<'a> {
    pub renderer: &'a mut Renderer,
    pub input: &'a Input,
    pub window: &'a Window,
    /// Seconds since the app started.
    pub time: f64,
    exit: &'a mut bool,
    grab: &'a mut Option<bool>,
    pacer: &'a mut FramePacer,
}

impl Ctx<'_> {
    pub fn exit(&mut self) {
        *self.exit = true;
    }
    /// Capture (hide and lock) the mouse for mouse-look, or give it back.
    pub fn grab_cursor(&mut self, grab: bool) {
        *self.grab = Some(grab);
    }
    /// Frames wait on the screen's refresh (vsync), or are shown as soon as drawn.
    pub fn set_vsync(&mut self, vsync: bool) {
        self.renderer.set_vsync(vsync);
    }
    /// Frames at most `max_fps` a second (slept for before a frame that would come early);
    /// `None` for no cap.
    pub fn set_max_fps(&mut self, max_fps: Option<f64>) {
        self.pacer.set_max_fps(max_fps);
    }
}

pub trait Game {
    /// Called once, with the renderer ready, before the first tick.
    fn init(&mut self, ctx: &mut Ctx);
    /// One fixed step of `dt` seconds.
    fn tick(&mut self, ctx: &mut Ctx, dt: f64);
    /// Draw. `alpha` in [0, 1) is how far time has gone from the last tick towards the next.
    fn frame(&mut self, ctx: &mut Ctx, frame_dt: f64, alpha: f64);
}

/// How the app runs.
#[derive(Clone, Debug)]
pub struct AppConfig {
    pub title: String,
    pub width: u32,
    pub height: u32,
    pub tick_hz: f64,
    /// Quit after this many frames (smoke tests and benchmarks).
    pub max_frames: Option<u64>,
    pub fullscreen: bool,
    /// Frames wait on the screen's refresh ([`Ctx::set_vsync`] changes it).
    pub vsync: bool,
    /// Frames at most so many a second; `None` for no cap ([`Ctx::set_max_fps`]).
    pub max_fps: Option<f64>,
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
        }
    }
}

/// Frame-time statistics gathered over a run.
#[derive(Clone, Debug, Default)]
pub struct FrameTimes {
    pub frames: Vec<f32>,
}

impl FrameTimes {
    /// The frames from the `first`th on (none if there are not so many).
    pub fn since(&self, first: usize) -> FrameTimes {
        FrameTimes {
            frames: self.frames.get(first..).unwrap_or_default().to_vec(),
        }
    }

    /// (median, p99, max) in milliseconds.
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

struct App<G: Game> {
    config: AppConfig,
    game: G,
    window: Option<Arc<Window>>,
    renderer: Option<Renderer>,
    input: Input,
    start: Instant,
    last: Instant,
    accumulator: f64,
    frames: u64,
    exit: bool,
    initialised: bool,
    times: FrameTimes,
    pacer: FramePacer,
}

impl<G: Game> App<G> {
    fn ctx_call(&mut self, f: impl FnOnce(&mut G, &mut Ctx)) {
        let (Some(window), Some(renderer)) = (&self.window, &mut self.renderer) else {
            return;
        };
        let mut grab = None;
        let mut ctx = Ctx {
            renderer,
            input: &self.input,
            window,
            time: self.start.elapsed().as_secs_f64(),
            exit: &mut self.exit,
            grab: &mut grab,
            pacer: &mut self.pacer,
        };
        f(&mut self.game, &mut ctx);
        if let Some(g) = grab {
            set_grab(window, g);
            self.input.grabbed = g;
        }
    }

    fn step(&mut self) {
        let wait = self.pacer.wait(Instant::now());
        if !wait.is_zero() {
            std::thread::sleep(wait);
        }
        let now = Instant::now();
        let dt = (now - self.last).as_secs_f64().min(0.25);
        self.last = now;
        if !self.initialised {
            self.ctx_call(|g, c| g.init(c));
            self.initialised = true;
        }
        let tick = 1.0 / self.config.tick_hz;
        self.accumulator += dt;
        while self.accumulator >= tick {
            self.ctx_call(|g, c| g.tick(c, tick));
            self.input.end_tick();
            self.accumulator -= tick;
        }
        let alpha = self.accumulator / tick;
        let t0 = Instant::now();
        self.ctx_call(|g, c| g.frame(c, dt, alpha));
        self.input.end_frame();
        self.frames += 1;
        if self.frames > 5 {
            self.times.frames.push(dt as f32 * 1000.0);
        }
        let _ = t0;
    }
}

fn set_grab(window: &Window, grab: bool) {
    if grab {
        let _ = window
            .set_cursor_grab(CursorGrabMode::Confined)
            .or_else(|_| window.set_cursor_grab(CursorGrabMode::Locked));
    } else {
        let _ = window.set_cursor_grab(CursorGrabMode::None);
    }
    window.set_cursor_visible(!grab);
}

impl<G: Game> ApplicationHandler for App<G> {
    fn resumed(&mut self, el: &ActiveEventLoop) {
        if self.window.is_some() {
            return;
        }
        let mut attrs = Window::default_attributes()
            .with_title(self.config.title.clone())
            .with_inner_size(winit::dpi::PhysicalSize::new(
                self.config.width,
                self.config.height,
            ));
        if self.config.fullscreen {
            attrs = attrs.with_fullscreen(Some(winit::window::Fullscreen::Borderless(None)));
        }
        let window = Arc::new(el.create_window(attrs).expect("window"));
        let size = window.inner_size();
        let ctx = GpuContext::new(Some(window.clone().into()));
        println!("shoal: GPU {} ({})", ctx.info.name, ctx.info.backend);
        let mut renderer = Renderer::new(ctx, size.width, size.height);
        renderer.set_vsync(self.config.vsync);
        self.renderer = Some(renderer);
        window.request_redraw();
        self.window = Some(window);
        self.start = Instant::now();
        self.last = Instant::now();
        el.set_control_flow(ControlFlow::Poll);
    }

    fn window_event(&mut self, el: &ActiveEventLoop, _id: WindowId, ev: WindowEvent) {
        self.input.window_event(&ev);
        match ev {
            WindowEvent::CloseRequested => el.exit(),
            WindowEvent::Resized(s) => {
                if let Some(r) = &mut self.renderer {
                    r.resize(s.width, s.height);
                }
            }
            WindowEvent::Focused(false) => {
                if let Some(w) = &self.window {
                    set_grab(w, false);
                    self.input.grabbed = false;
                }
            }
            WindowEvent::RedrawRequested => {
                self.step();
                if self.exit || self.config.max_frames.is_some_and(|m| self.frames >= m) {
                    el.exit();
                    return;
                }
                if let Some(w) = &self.window {
                    w.request_redraw();
                }
            }
            _ => {}
        }
    }

    fn device_event(&mut self, _el: &ActiveEventLoop, _id: DeviceId, ev: DeviceEvent) {
        self.input.device_event(&ev);
    }
}

/// Run `game` until the window closes. Returns the frame times seen.
pub fn run<G: Game>(config: AppConfig, game: G) -> FrameTimes {
    let el = EventLoop::new().expect("event loop");
    let pacer = FramePacer::new(config.max_fps);
    let mut app = App {
        config,
        game,
        window: None,
        renderer: None,
        input: Input::default(),
        start: Instant::now(),
        last: Instant::now(),
        accumulator: 0.0,
        frames: 0,
        exit: false,
        initialised: false,
        times: FrameTimes::default(),
        pacer,
    };
    el.run_app(&mut app).expect("run");
    // Let the GPU finish before the device drops (avoids teardown races in drivers).
    if let Some(r) = &app.renderer {
        let _ = r.ctx.device.poll(wgpu::PollType::Wait {
            submission_index: None,
            timeout: Some(Duration::from_secs(2)),
        });
    }
    app.times
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn summary_picks_quantiles() {
        let t = FrameTimes {
            frames: (1..=100).map(|x| x as f32).collect(),
        };
        let (med, p99, max) = t.summary();
        assert!((med - 50.0).abs() <= 1.0);
        assert!((p99 - 99.0).abs() <= 1.0);
        assert_eq!(max, 100.0);
    }
}
