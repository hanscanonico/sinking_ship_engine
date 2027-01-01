//! A game run a frame at a time, whatever shows it: a window, or a browser's page.

use std::sync::Arc;

use shoal_os::time::Instant;
use shoal_render::Renderer;

use crate::pads::Pads;
use crate::{
    fixed_step, screen_on, set_grab, AppConfig, AppError, Ctx, FixedStep, FramePacer, FrameTimes,
    Game, Input, Window,
};

pub(crate) struct Running<G: Game> {
    pub config: AppConfig,
    pub game: G,
    pub window: Option<Arc<Window>>,
    pub renderer: Option<Renderer>,
    pub input: Input,
    pub pads: Pads,
    /// Asked for by the frame being made.
    rumble: (f32, f32),
    /// As `rumble`.
    screen_asked: bool,
    pub screen: screen_on::ScreenOn,
    /// Pads speak to every window, so another's presses are left to it.
    pub focused: bool,
    pub start: Instant,
    pub last: Instant,
    clock: FixedStep,
    pub frames: u64,
    pub exit: bool,
    pub initialised: bool,
    pub times: FrameTimes,
    pacer: FramePacer,
}

impl<G: Game> Running<G> {
    pub fn new(config: AppConfig, game: G) -> Running<G> {
        Running {
            pacer: FramePacer::new(config.max_fps),
            clock: FixedStep::new(config.tick_hz),
            focused: !config.unseen,
            config,
            game,
            window: None,
            renderer: None,
            input: Input::default(),
            pads: Pads::none(),
            rumble: (0.0, 0.0),
            screen_asked: false,
            screen: screen_on::ScreenOn::default(),
            start: Instant::now(),
            last: Instant::now(),
            frames: 0,
            exit: false,
            initialised: false,
            times: FrameTimes::default(),
        }
    }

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
        // Behind another window the cursor is that one's: taken once back in front (`Game::focus`).
        if let Some(g) = grab.filter(|&g| self.focused || self.config.unseen || !g) {
            if !self.config.unseen {
                set_grab(window, g);
            }
            self.input.grab(g);
        }
    }

    /// Once, before the first step.
    pub fn begin(&mut self) {
        if !self.initialised {
            self.ctx_call(|g, c| g.init(c));
            self.initialised = true;
            // Left while it loaded, when there was no game to tell.
            if !self.focused && !self.config.unseen {
                self.ctx_call(|g, c| g.focus(c, false));
            }
        }
    }

    pub fn step(&mut self) {
        let wait = self.pacer.wait(Instant::now());
        if !wait.is_zero() {
            shoal_os::thread::sleep(wait);
        }
        let now = Instant::now();
        let dt = match self.config.fixed_frame {
            Some(dt) => dt,
            None => (now - self.last).as_secs_f64().min(fixed_step::MAX_DT),
        };
        self.last = now;
        self.begin();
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

    /// Lost, the pointer is let go.
    pub fn focus(&mut self, focused: bool) {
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

    pub fn resize(&mut self, width: u32, height: u32) {
        if let Some(r) = &mut self.renderer {
            r.resize(width, height);
        }
    }

    /// A surface lost is made again on the window; a failed device ends the run.
    pub fn recover(&mut self) -> Result<(), AppError> {
        let (Some(window), Some(renderer)) = (&self.window, &mut self.renderer) else {
            return Ok(());
        };
        if let Some(why) = renderer.device_failure() {
            return Err(AppError::GpuFailed(why));
        }
        // A canvas's surface goes only with its device.
        #[cfg(target_family = "wasm")]
        let _ = window;
        #[cfg(not(target_family = "wasm"))]
        if renderer.surface_lost() {
            let surface = renderer
                .ctx
                .instance
                .create_surface(crate::surface_of(window))
                .map_err(|e| AppError::Gpu(crate::GpuError::Surface(e)))?;
            renderer.set_surface(surface);
        }
        Ok(())
    }
}
