//! Window, input, the fixed-step game loop and frame timing.

mod fixed_step;
pub mod fullscreen;
pub mod input;
mod key_marks;
#[cfg(target_os = "macos")]
mod mac;
pub mod pacing;
pub mod pad;
mod screen_on;

use std::sync::Arc;
use std::time::{Duration, Instant};

pub use fixed_step::FixedStep;
pub use input::Input;
pub use key_marks::key_mark;
#[cfg(target_os = "macos")]
pub use mac::first_language;
pub use pacing::FramePacer;
pub use pad::{Pad, PadButton, PadFamily};
use shoal_render::{GpuContext, GpuError, GpuOptions, JobPool, Renderer, RendererConfig};
use winit::application::ApplicationHandler;
pub use winit::event::MouseButton;
use winit::event::{DeviceEvent, DeviceId, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
pub use winit::keyboard::KeyCode;
/// For `ctx.window.set_fullscreen` (the settings' window mode).
pub use winit::window::Fullscreen;
use winit::window::{CursorGrabMode, Window, WindowId};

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

const MAKING_POLL: Duration = Duration::from_millis(4);
/// Between a splash's frames while its loader sweeps: enough to look smooth, light on the GPU.
const SWEEP_FRAME: Duration = Duration::from_millis(16);

struct App<G: Game> {
    config: AppConfig,
    game: G,
    window: Option<Arc<Window>>,
    renderer: Option<Renderer>,
    /// On a thread of its own, so the window answers through the shader compiling (ADR 0092).
    making: Option<std::thread::JoinHandle<Renderer>>,
    /// Its surface, given to the renderer once made (ADR 0147).
    splash: Option<shoal_render::Showing>,
    input: Input,
    pads: pad::Pads,
    /// Asked for by the frame being made.
    rumble: (f32, f32),
    /// As `rumble`.
    screen_asked: bool,
    screen: screen_on::ScreenOn,
    /// Pads speak to every window, so another's presses are left to it.
    focused: bool,
    start: Instant,
    last: Instant,
    clock: FixedStep,
    frames: u64,
    exit: bool,
    initialised: bool,
    times: FrameTimes,
    pacer: FramePacer,
    /// Minimised or occluded: not drawn, the loop asleep.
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
            rumble: &mut self.rumble,
            screen_on: &mut self.screen_asked,
            pacer: &mut self.pacer,
        };
        f(&mut self.game, &mut ctx);
        if let Some(g) = grab {
            if !self.config.unseen {
                set_grab(window, g);
            }
            self.input.grab(g);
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
        self.poll_pads(dt);
        let tick = self.clock.tick();
        for _ in 0..self.clock.advance(dt) {
            self.ctx_call(|g, c| g.tick(c, tick));
        }
        let alpha = self.clock.alpha();
        self.rumble = (0.0, 0.0);
        self.screen_asked = false;
        self.ctx_call(|g, c| g.frame(c, dt, alpha));
        self.screen.keep(self.screen_asked && self.focused);
        self.pads.rumble(if self.focused {
            self.rumble
        } else {
            (0.0, 0.0)
        });
        self.input.end_frame();
        self.frames += 1;
        if self.frames > 5 {
            self.times.push(dt as f32 * 1000.0);
        }
    }

    fn poll_pads(&mut self, dt: f64) {
        if !self.focused {
            return self.pads.skip();
        }
        let gone = self.pads.poll(&mut self.input.pad, dt);
        if gone && self.input.on_pad {
            self.input.lose_pad();
        }
        if self.input.pad.in_hand() {
            self.input.on_pad = true;
        }
    }

    /// Sized to the window as it is by then, the run's clock started; false while being made.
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
        println!("shoal: renderer made in {:.2?}", self.start.elapsed());
        if let Some(splash) = self.splash.take() {
            renderer.set_surface(splash.into_surface());
        }
        renderer.set_vsync(self.config.vsync);
        renderer.fixed_frame = self.config.fixed_frame.map(|s| s as f32);
        if let Some(window) = &self.window {
            let size = window.inner_size();
            renderer.resize(size.width, size.height);
        }
        self.renderer = Some(renderer);
        self.start = Instant::now();
        self.last = Instant::now();
        true
    }

    /// A surface lost is made again on the window; a failed device ends the run.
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
            self.screen.keep(false);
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

    fn sweep_splash(&mut self) {
        let Some(splash) = &self.splash else {
            return;
        };
        if !splash.sweeps() || self.hidden() || self.last.elapsed() < SWEEP_FRAME {
            return;
        }
        splash.present(self.start.elapsed().as_secs_f32());
        self.last = Instant::now();
    }

    fn redraw(&mut self, el: &ActiveEventLoop) {
        if !self.take_renderer() {
            // What was pressed meanwhile presses nothing of a menu not yet seen.
            self.input.end_frame();
            self.pads.skip();
            self.sweep_splash();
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
        if self.config.unseen {
            attrs = attrs.with_visible(false).with_active(false);
        } else if self.config.fullscreen {
            attrs = attrs.with_fullscreen(Some(winit::window::Fullscreen::Borderless(None)));
        }
        let window = match el.create_window(attrs) {
            Ok(w) => Arc::new(w),
            Err(e) => return self.fail(el, AppError::Window(e)),
        };
        let size = window.inner_size();
        let mut ctx = match GpuContext::with_options(Some(window.clone().into()), self.config.gpu) {
            Ok(ctx) => ctx,
            Err(e) => return self.fail(el, AppError::Gpu(e)),
        };
        println!("shoal: GPU {} ({})", ctx.info.name, ctx.info.backend);
        let shown = Instant::now();
        let splash = (self.config.splash.as_ref())
            .and_then(|splash| splash.show(&mut ctx, size.width, size.height));
        if splash.is_some() {
            println!("shoal: splash shown in {:.0?}", shown.elapsed());
        }
        let surface = splash.as_ref().map(|splash| splash.config().clone());
        self.splash = splash;
        let jobs = (self.config.jobs.clone()).unwrap_or_else(shoal_render::pool_per_core);
        // Off the window's thread, lest the system hold it unresponsive while pipelines compile.
        let config = self.config.renderer.clone();
        let making =
            std::thread::Builder::new()
                .name("renderer".into())
                .spawn(move || match surface {
                    Some(surface) => Renderer::for_surface(ctx, surface, jobs, &config),
                    None => Renderer::with_config(ctx, size.width, size.height, jobs, &config),
                });
        self.making = Some(making.expect("a thread to make the renderer on"));
        window.request_redraw();
        self.window = Some(window);
        // After the window: winit wants its thread's COM its own way on Windows.
        self.pads = pad::Pads::open();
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
                self.focused = focused;
                self.pads.skip();
                if !focused {
                    self.pads.rumble((0.0, 0.0));
                    if let Some(w) = &self.window {
                        set_grab(w, false);
                        self.input.grabbed = false;
                    }
                }
                if self.initialised {
                    self.ctx_call(|g, ctx| g.focus(ctx, focused));
                }
            }
            WindowEvent::RedrawRequested => self.redraw(el),
            _ => {}
        }
    }

    fn device_event(&mut self, _el: &ActiveEventLoop, _id: DeviceId, ev: DeviceEvent) {
        self.input.device_event(&ev);
    }

    fn about_to_wait(&mut self, el: &ActiveEventLoop) {
        // Windows asks no window that is not shown to redraw.
        if self.config.unseen && self.window.is_some() && self.error.is_none() {
            self.redraw(el);
        }
    }
}

/// Until the window closes; returns the frame times seen.
pub fn run<G: Game>(config: AppConfig, game: G) -> Result<FrameTimes, AppError> {
    let el = EventLoop::new().map_err(AppError::EventLoop)?;
    let pacer = FramePacer::new(config.max_fps);
    let clock = FixedStep::new(config.tick_hz);
    let focused = !config.unseen;
    let mut app = App {
        config,
        game,
        window: None,
        renderer: None,
        making: None,
        splash: None,
        input: Input::default(),
        pads: pad::Pads::none(),
        rumble: (0.0, 0.0),
        screen_asked: false,
        screen: screen_on::ScreenOn::default(),
        focused,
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
    let ran = el.run_app(&mut app);
    app.game.closing();
    ran.map_err(AppError::EventLoop)?;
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
