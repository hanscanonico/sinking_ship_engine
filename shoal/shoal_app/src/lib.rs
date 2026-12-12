//! Window, input, the fixed-step game loop and frame timing. A [`Game`] is ticked at a fixed rate
//! and drawn once per display frame with how far the next tick has come, so drawing can
//! interpolate; vsync and the frame cap ([`FramePacer`]) are set in [`AppConfig`] and [`Ctx`].

mod fixed_step;
pub mod fullscreen;
pub mod input;
pub mod pacing;

use std::sync::Arc;
use std::time::{Duration, Instant};

pub use fixed_step::FixedStep;
pub use input::Input;
pub use pacing::FramePacer;
use shoal_render::{GpuContext, GpuError, GpuOptions, JobPool, Renderer, RendererConfig};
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
    /// The window gained or lost the focus. Lost, the pointer is already let go and the keys
    /// cleared; no frame may follow while it is hidden.
    fn focus(&mut self, _ctx: &mut Ctx, _focused: bool) {}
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
    /// How the GPU is opened, and what the renderer is made with (ADR 0063).
    pub gpu: GpuOptions,
    pub renderer: RendererConfig,
    /// The pool the renderer culls, batches and records on, which the game may share
    /// (`Renderer::job_pool`); `None` for one of a thread per core.
    pub jobs: Option<Arc<JobPool>>,
    /// What the window shows from the moment the GPU is opened until the game's first frame,
    /// while the renderer is made (ADR 0091); `None` leaves it blank.
    pub splash: Option<shoal_render::Splash>,
    /// Every frame this many seconds long, whatever the wall clock says, and `Ctx::time` the
    /// frames' sum: a run recorded frame by frame plays back smooth. `None`: the wall's.
    pub fixed_frame: Option<f64>,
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
        }
    }
}

/// Why a run ended in failure.
#[derive(Debug)]
pub enum AppError {
    EventLoop(winit::error::EventLoopError),
    Window(winit::error::OsError),
    Gpu(GpuError),
    /// The GPU stopped drawing while running: its device lost, or out of memory.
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

/// Frame-time statistics gathered over a run: the last [`FrameTimes::KEPT`] frames at most.
#[derive(Clone, Debug, Default)]
pub struct FrameTimes {
    pub frames: Vec<f32>,
    /// How many frames before `frames[0]` were let go to keep the memory bounded.
    pub dropped: usize,
}

impl FrameTimes {
    /// About five hours at 60 frames a second (4 MiB).
    pub const KEPT: usize = 1 << 20;

    /// One more frame, `ms` long: the oldest half is let go when [`FrameTimes::KEPT`] are held.
    pub fn push(&mut self, ms: f32) {
        if self.frames.len() >= Self::KEPT {
            let half = self.frames.len() / 2;
            self.frames.drain(..half);
            self.dropped += half;
        }
        self.frames.push(ms);
    }

    /// The frames from the `first`th of the run on (none if there are not so many; those let
    /// go are left out).
    pub fn since(&self, first: usize) -> FrameTimes {
        let from = first.saturating_sub(self.dropped);
        FrameTimes {
            frames: self.frames.get(from..).unwrap_or_default().to_vec(),
            dropped: self.dropped.max(first),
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

/// How long the window's thread sleeps between two looks at the renderer being made.
const MAKING_POLL: Duration = Duration::from_millis(4);

struct App<G: Game> {
    config: AppConfig,
    game: G,
    window: Option<Arc<Window>>,
    renderer: Option<Renderer>,
    /// The renderer being made, on a thread of its own (ADR 0092): seconds of shader
    /// compiling the window answers through.
    making: Option<std::thread::JoinHandle<Renderer>>,
    input: Input,
    start: Instant,
    last: Instant,
    clock: FixedStep,
    frames: u64,
    exit: bool,
    initialised: bool,
    times: FrameTimes,
    pacer: FramePacer,
    /// Minimised (no size) or hidden behind other windows: not drawn, the loop asleep.
    minimised: bool,
    occluded: bool,
    error: Option<AppError>,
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
            time: match self.config.fixed_frame {
                Some(dt) => self.frames as f64 * dt,
                None => self.start.elapsed().as_secs_f64(),
            },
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
        let dt = match self.config.fixed_frame {
            Some(dt) => dt,
            None => (now - self.last).as_secs_f64().min(fixed_step::MAX_DT),
        };
        self.last = now;
        if !self.initialised {
            self.ctx_call(|g, c| g.init(c));
            self.initialised = true;
        }
        let tick = self.clock.tick();
        for _ in 0..self.clock.advance(dt) {
            self.ctx_call(|g, c| g.tick(c, tick));
            self.input.end_tick();
        }
        let alpha = self.clock.alpha();
        self.ctx_call(|g, c| g.frame(c, dt, alpha));
        self.input.end_frame();
        self.frames += 1;
        if self.frames > 5 {
            self.times.push(dt as f32 * 1000.0);
        }
    }

    /// The renderer taken from the thread that makes it, once made: sized to the window as it
    /// is by then, the run's clock started. False while it is still being made.
    fn take_renderer(&mut self) -> bool {
        if self.renderer.is_some() {
            return true;
        }
        if !self
            .making
            .as_ref()
            .is_some_and(|making| making.is_finished())
        {
            return false;
        }
        let Some(making) = self.making.take() else {
            return false;
        };
        // A panic making it is the run's own: it goes on from the window's thread.
        let mut renderer = making
            .join()
            .unwrap_or_else(|panic| std::panic::resume_unwind(panic));
        renderer.set_vsync(self.config.vsync);
        if let Some(window) = &self.window {
            let size = window.inner_size();
            renderer.resize(size.width, size.height);
        }
        self.renderer = Some(renderer);
        self.start = Instant::now();
        self.last = Instant::now();
        true
    }

    /// After a frame: a surface lost is made again on the window; a failed device ends the run.
    fn recover(&mut self) -> Result<(), AppError> {
        let (Some(window), Some(renderer)) = (&self.window, &mut self.renderer) else {
            return Ok(());
        };
        if let Some(why) = renderer.device_failure() {
            return Err(AppError::GpuFailed(why));
        }
        if renderer.surface_lost() {
            let surface = renderer
                .ctx
                .instance
                .create_surface(Arc::clone(window))
                .map_err(|e| AppError::Gpu(GpuError::Surface(e)))?;
            renderer.set_surface(surface);
        }
        Ok(())
    }

    /// Sleeps the loop while the window cannot be seen, and wakes it when it can.
    fn watch_visibility(&mut self, el: &ActiveEventLoop, ev: &WindowEvent) {
        let was_hidden = self.hidden();
        match ev {
            WindowEvent::Occluded(occluded) => self.occluded = *occluded,
            WindowEvent::Resized(s) => self.minimised = s.width == 0 || s.height == 0,
            _ => return,
        }
        if self.hidden() == was_hidden {
            return;
        }
        if self.hidden() {
            el.set_control_flow(ControlFlow::Wait);
        } else {
            el.set_control_flow(ControlFlow::Poll);
            // The time hidden is not played: the first frame back is one frame long.
            self.last = Instant::now();
            if let Some(w) = &self.window {
                w.request_redraw();
            }
        }
    }

    fn hidden(&self) -> bool {
        self.minimised || self.occluded
    }

    fn fail(&mut self, el: &ActiveEventLoop, error: AppError) {
        self.error.get_or_insert(error);
        el.exit();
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
        let window = match el.create_window(attrs) {
            Ok(w) => Arc::new(w),
            Err(e) => return self.fail(el, AppError::Window(e)),
        };
        let size = window.inner_size();
        let ctx = match GpuContext::with_options(Some(window.clone().into()), self.config.gpu) {
            Ok(ctx) => ctx,
            Err(e) => return self.fail(el, AppError::Gpu(e)),
        };
        println!("shoal: GPU {} ({})", ctx.info.name, ctx.info.backend);
        if let Some(splash) = &self.config.splash {
            let shown = Instant::now();
            if splash.show(&ctx, size.width, size.height) {
                println!("shoal: splash shown in {:.0?}", shown.elapsed());
            }
        }
        let jobs = (self.config.jobs.clone()).unwrap_or_else(shoal_render::pool_per_core);
        // Off the window's thread: the window answers (and is not held unresponsive by the
        // system) while the pipelines compile. `take_renderer` finds it made.
        let config = self.config.renderer.clone();
        let making = std::thread::Builder::new()
            .name("renderer".into())
            .spawn(move || Renderer::with_config(ctx, size.width, size.height, jobs, &config));
        self.making = Some(making.expect("a thread to make the renderer on"));
        window.request_redraw();
        self.window = Some(window);
        self.start = Instant::now();
        self.last = Instant::now();
        el.set_control_flow(ControlFlow::Poll);
    }

    fn window_event(&mut self, el: &ActiveEventLoop, _id: WindowId, ev: WindowEvent) {
        self.input.window_event(&ev);
        self.watch_visibility(el, &ev);
        match ev {
            WindowEvent::CloseRequested => el.exit(),
            WindowEvent::Resized(s) => {
                if let Some(r) = &mut self.renderer {
                    r.resize(s.width, s.height);
                }
            }
            WindowEvent::Focused(focused) => {
                if !focused {
                    if let Some(w) = &self.window {
                        set_grab(w, false);
                        self.input.grabbed = false;
                    }
                }
                if self.initialised {
                    self.ctx_call(|g, ctx| g.focus(ctx, focused));
                }
            }
            WindowEvent::RedrawRequested => {
                if !self.take_renderer() {
                    // Still being made: nothing to draw yet, asked again shortly. What was
                    // pressed meanwhile presses nothing of a menu not yet seen.
                    self.input.end_tick();
                    self.input.end_frame();
                    std::thread::sleep(MAKING_POLL);
                    if let Some(w) = &self.window {
                        w.request_redraw();
                    }
                    return;
                }
                if self.hidden() {
                    return;
                }
                self.step();
                if let Err(e) = self.recover() {
                    return self.fail(el, e);
                }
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

/// Run `game` until the window closes. Returns the frame times seen, or why the window or the
/// GPU could not go on.
pub fn run<G: Game>(config: AppConfig, game: G) -> Result<FrameTimes, AppError> {
    let el = EventLoop::new().map_err(AppError::EventLoop)?;
    let pacer = FramePacer::new(config.max_fps);
    let clock = FixedStep::new(config.tick_hz);
    let mut app = App {
        config,
        game,
        window: None,
        renderer: None,
        making: None,
        input: Input::default(),
        start: Instant::now(),
        last: Instant::now(),
        clock,
        frames: 0,
        exit: false,
        initialised: false,
        times: FrameTimes::default(),
        pacer,
        minimised: false,
        occluded: false,
        error: None,
    };
    el.run_app(&mut app).map_err(AppError::EventLoop)?;
    // Let the GPU finish before the device drops (avoids teardown races in drivers).
    if let Some(r) = &app.renderer {
        let _ = r.ctx.device.poll(wgpu::PollType::Wait {
            submission_index: None,
            timeout: Some(Duration::from_secs(2)),
        });
    }
    match app.error {
        Some(e) => Err(e),
        None => Ok(app.times),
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
