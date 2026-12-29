//! The game in a window, by winit.

use std::sync::Arc;
use std::time::Duration;

use shoal_os::time::Instant;
use shoal_render::{GpuContext, Renderer};
use winit::application::ApplicationHandler;
use winit::event::{DeviceEvent, DeviceId, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::window::{CursorGrabMode, WindowId};
pub use winit::window::{Fullscreen, Window};

use crate::pads::Pads;
use crate::running::Running;
use crate::{AppConfig, AppError, FrameTimes, Game};

const MAKING_POLL: Duration = Duration::from_millis(4);
/// Between a splash's frames while its loader sweeps: enough to look smooth, light on the GPU.
const SWEEP_FRAME: Duration = Duration::from_millis(16);

struct App<G: Game> {
    run: Running<G>,
    /// On a thread of its own, so the window answers through the shader compiling (ADR 0092).
    making: Option<shoal_os::thread::JoinHandle<Renderer>>,
    /// Its surface, given to the renderer once made (ADR 0147).
    splash: Option<shoal_render::Showing>,
    /// Minimised or occluded: not drawn, the loop asleep.
    minimised: bool,
    occluded: bool,
    error: Option<AppError>,
}

pub(crate) fn surface_of(window: &Arc<Window>) -> wgpu::SurfaceTarget<'static> {
    Arc::clone(window).into()
}

pub(crate) fn set_grab(window: &Window, grab: bool) {
    if grab {
        let _ = window
            .set_cursor_grab(CursorGrabMode::Confined)
            .or_else(|_| window.set_cursor_grab(CursorGrabMode::Locked));
    } else {
        let _ = window.set_cursor_grab(CursorGrabMode::None);
    }
    window.set_cursor_visible(!grab);
}

impl<G: Game> App<G> {
    /// Sized to the window as it is by then, the run's clock started; false while being made.
    fn take_renderer(&mut self) -> bool {
        if self.run.renderer.is_some() {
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
        println!("shoal: renderer made in {:.2?}", self.run.start.elapsed());
        if let Some(splash) = self.splash.take() {
            renderer.set_surface(splash.into_surface());
        }
        renderer.set_vsync(self.run.config.vsync);
        renderer.fixed_frame = self.run.config.fixed_frame.map(|s| s as f32);
        if let Some(window) = &self.run.window {
            let size = window.inner_size();
            renderer.resize(size.width, size.height);
        }
        self.run.renderer = Some(renderer);
        self.run.start = Instant::now();
        self.run.last = Instant::now();
        true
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
            self.run.screen.keep(false);
            el.set_control_flow(ControlFlow::Wait);
        } else {
            el.set_control_flow(ControlFlow::Poll);
            // The time hidden is not played: the first frame back is one frame long.
            self.run.last = Instant::now();
            if let Some(w) = &self.run.window {
                w.request_redraw();
            }
        }
    }

    fn sweep_splash(&mut self) {
        let Some(splash) = &self.splash else {
            return;
        };
        if !splash.sweeps() || self.hidden() || self.run.last.elapsed() < SWEEP_FRAME {
            return;
        }
        splash.present(self.run.start.elapsed().as_secs_f32());
        self.run.last = Instant::now();
    }

    fn redraw(&mut self, el: &ActiveEventLoop) {
        if !self.take_renderer() {
            // What was pressed meanwhile presses nothing of a menu not yet seen.
            self.run.input.end_frame();
            self.run.pads.skip();
            self.sweep_splash();
            shoal_os::thread::sleep(MAKING_POLL);
            if let Some(w) = &self.run.window {
                w.request_redraw();
            }
            return;
        }
        if self.hidden() {
            return;
        }
        self.run.step();
        if let Err(e) = self.run.recover() {
            return self.fail(el, e);
        }
        if self.run.exit
            || self
                .run
                .config
                .max_frames
                .is_some_and(|m| self.run.frames >= m)
        {
            el.exit();
            return;
        }
        if let Some(w) = &self.run.window {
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

impl<G: Game> ApplicationHandler for App<G> {
    fn resumed(&mut self, el: &ActiveEventLoop) {
        if self.run.window.is_some() {
            return;
        }
        let mut attrs = Window::default_attributes()
            .with_title(self.run.config.title.clone())
            .with_inner_size(winit::dpi::PhysicalSize::new(
                self.run.config.width,
                self.run.config.height,
            ));
        if self.run.config.unseen {
            attrs = attrs.with_visible(false).with_active(false);
        } else if self.run.config.fullscreen {
            attrs = attrs.with_fullscreen(Some(winit::window::Fullscreen::Borderless(None)));
        }
        let window = match el.create_window(attrs) {
            Ok(w) => Arc::new(w),
            Err(e) => return self.fail(el, AppError::Window(e)),
        };
        let size = window.inner_size();
        let mut ctx =
            match GpuContext::with_options(Some(window.clone().into()), self.run.config.gpu) {
                Ok(ctx) => ctx,
                Err(e) => return self.fail(el, AppError::Gpu(e)),
            };
        println!("shoal: GPU {} ({})", ctx.info.name, ctx.info.backend);
        let shown = Instant::now();
        let splash = (self.run.config.splash.as_ref())
            .and_then(|splash| splash.show(&mut ctx, size.width, size.height));
        if splash.is_some() {
            println!("shoal: splash shown in {:.0?}", shown.elapsed());
        }
        let surface = splash.as_ref().map(|splash| splash.config().clone());
        self.splash = splash;
        let jobs = (self.run.config.jobs.clone()).unwrap_or_else(shoal_render::pool_per_core);
        // Off the window's thread, lest the system hold it unresponsive while pipelines compile.
        let config = self.run.config.renderer.clone();
        let making = shoal_os::thread::Builder::new()
            .name("renderer".into())
            .spawn(move || match surface {
                Some(surface) => Renderer::for_surface(ctx, surface, jobs, &config),
                None => Renderer::with_config(ctx, size.width, size.height, jobs, &config),
            });
        self.making = Some(making.expect("a thread to make the renderer on"));
        window.request_redraw();
        self.run.window = Some(window);
        // After the window: winit wants its thread's COM its own way on Windows.
        self.run.pads = Pads::open();
        self.run.start = Instant::now();
        self.run.last = Instant::now();
        el.set_control_flow(ControlFlow::Poll);
    }

    fn window_event(&mut self, el: &ActiveEventLoop, _id: WindowId, ev: WindowEvent) {
        self.run.input.window_event(&ev);
        self.watch_visibility(el, &ev);
        match ev {
            WindowEvent::CloseRequested => el.exit(),
            WindowEvent::Resized(s) => self.run.resize(s.width, s.height),
            WindowEvent::Focused(focused) => self.run.focus(focused),
            WindowEvent::RedrawRequested => self.redraw(el),
            _ => {}
        }
    }

    fn device_event(&mut self, _el: &ActiveEventLoop, _id: DeviceId, ev: DeviceEvent) {
        self.run.input.device_event(&ev);
    }

    fn about_to_wait(&mut self, el: &ActiveEventLoop) {
        // Windows asks no window that is not shown to redraw.
        if self.run.config.unseen && self.run.window.is_some() && self.error.is_none() {
            self.redraw(el);
        }
    }
}

/// Until the window closes; returns the frame times seen.
pub fn run<G: Game>(config: AppConfig, game: G) -> Result<FrameTimes, AppError> {
    let el = EventLoop::new().map_err(AppError::EventLoop)?;
    let mut app = App {
        run: Running::new(config, game),
        making: None,
        splash: None,
        minimised: false,
        occluded: false,
        error: None,
    };
    let ran = el.run_app(&mut app);
    app.run.game.closing();
    ran.map_err(AppError::EventLoop)?;
    // Let the GPU finish before the device drops (avoids teardown races in drivers).
    if let Some(r) = &app.run.renderer {
        let _ = r.ctx.device.poll(wgpu::PollType::Wait {
            submission_index: None,
            timeout: Some(Duration::from_secs(2)),
        });
    }
    match app.error {
        Some(e) => Err(e),
        None => Ok(app.run.times),
    }
}
