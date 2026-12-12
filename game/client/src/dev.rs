//! The developer's part of a frame (ADR 0058): a playtest driving the run, a frame grabbed to a
//! file, the sun's keys, F12 and the window's title, the renderer's `SHOAL_*` switches. A build
//! without `dev` has none of them.

use crate::play::Play;
use shoal_app::{Ctx, Input};
use shoal_render::{GpuOptions, RendererConfig};

/// How the GPU is opened: as `SHOAL_FALLBACK_ADAPTER` and `SHOAL_PROFILE=gpu` say in a dev
/// build (ADR 0063), else the defaults.
pub fn gpu_options() -> GpuOptions {
    if cfg!(feature = "dev") {
        GpuOptions::from_env()
    } else {
        GpuOptions::default()
    }
}

/// What the renderer is made with: as the `SHOAL_*` variables say in a dev build (ADR 0063;
/// `RendererConfig::from_env` lists them), else the renderer as tuned; her livery its material
/// extension either way (ADR 0066).
pub fn renderer_config() -> RendererConfig {
    let config = if cfg!(feature = "dev") {
        RendererConfig::from_env()
    } else {
        RendererConfig::default()
    };
    RendererConfig {
        material_extension: Some(crate::livery::extension()),
        ..config
    }
}

/// What a playtest asks of a frame: the shots to take, the input it plays with, and whether
/// it placed the eye.
#[derive(Default)]
pub struct Driven {
    pub shots: Vec<String>,
    pub injected: Option<Input>,
    pub placed: bool,
}

/// The developer's tools of a run.
#[derive(Default)]
pub struct Dev {
    /// The match played by a script or a bot in the seat (`--drive`, `--autopilot`).
    #[cfg(feature = "dev")]
    pub playtest: Option<crate::playtest::Playtest>,
    /// Save the frame of this number to this file (`--grab N path`).
    #[cfg(feature = "dev")]
    pub grab: Option<(u64, String)>,
    /// The frames saved (`--record DIR`), while a playtest's `rec` has them on.
    #[cfg(feature = "dev")]
    pub recorder: Option<crate::record::Recorder>,
    /// The free eye easing from one place to another (`glide`).
    #[cfg(feature = "dev")]
    pub glide: Option<Glide>,
    /// Where the free eye tracking a seat looks, eased as the eye is.
    #[cfg(feature = "dev")]
    pub track_look: Option<glam::Vec3>,
    /// The HUD, the feed and the menus not drawn (`hud off`).
    pub hud_off: bool,
}

/// The free eye easing from where it was to where it goes, and what it looks at, from a moment
/// of the run's clock over so many seconds.
#[cfg(feature = "dev")]
pub struct Glide {
    from: (glam::Vec3, glam::Vec3),
    to: (glam::Vec3, glam::Vec3),
    start: f64,
    secs: f64,
}

#[cfg(feature = "dev")]
impl Dev {
    /// The frame grabbed, when `shown` is its number.
    pub fn grabs(&self, shown: u64, shots: &mut Vec<String>) {
        if let Some((at, path)) = &self.grab {
            if *at == shown {
                shots.push(path.clone());
            }
        }
    }
}

#[cfg(feature = "dev")]
impl Dev {
    /// This frame is to be saved (`--record`, `rec` on).
    pub fn recording(&self) -> bool {
        self.recorder
            .as_ref()
            .is_some_and(crate::record::Recorder::on)
    }

    /// The frame drawn, handed to the recorder.
    pub fn record(&mut self, px: Vec<u8>, w: u32, h: u32) {
        if let Some(recorder) = &mut self.recorder {
            recorder.take(px, w, h);
        }
    }
}

#[cfg(not(feature = "dev"))]
impl Dev {
    pub fn grabs(&self, _shown: u64, _shots: &mut Vec<String>) {}

    pub fn recording(&self) -> bool {
        false
    }

    pub fn record(&mut self, _px: Vec<u8>, _w: u32, _h: u32) {}
}

#[cfg(feature = "dev")]
impl Play {
    /// The playtest's part of a frame, if one drives the run.
    pub fn drive(&mut self, ctx: &mut Ctx, dt: f64) -> Driven {
        use crate::playtest;
        use glam::Vec3;
        use shoal_render::Camera;
        let Some(playtest) = &mut self.dev.playtest else {
            return Driven::default();
        };
        let renderer = &*ctx.renderer;
        let exposure = || renderer.read_exposure().1;
        let note = playtest::FrameNote {
            fps: self.counted.fps,
            frame_ms: dt * 1e3,
            exposure: &exposure,
            labels: self
                .overlay
                .as_ref()
                .map_or_else(Vec::new, crate::overlay::Overlay::labels),
        };
        let asked = playtest.frame(self.view.game.as_ref(), dt, note);
        if let Some(free) = asked.free {
            self.view.free = free || self.view.game.is_none();
        }
        match asked.place {
            Some(playtest::Place::Outside) => {
                self.camera = Camera {
                    fov_y: self.camera.fov_y,
                    ..crate::dressing::outside_camera(&self.config.ship)
                };
            }
            Some(playtest::Place::At(at, to)) => {
                self.camera = Camera {
                    fov_y: self.camera.fov_y,
                    ..Camera::look_at(Vec3::from(at), Vec3::from(to))
                };
            }
            None => {}
        }
        self.shoot_film(ctx, dt, &asked);
        if asked.quit {
            ctx.exit();
        }
        let size = ctx.renderer.size();
        let driven = Driven {
            shots: asked.shots,
            injected: (self.dev.playtest.as_ref()).and_then(|p| p.input(ctx.input, size)),
            placed: asked.place.is_some(),
        };
        if let Some(ask) = asked.online {
            let ask = shell::online_link::Ask::named(&ask);
            let effects = self
                .flow
                .as_mut()
                .map_or(Vec::new(), |flow| flow.go_online(ask, None));
            self.perform(ctx, effects);
        }
        driven
    }

    /// A playtest's camera work and recording: frames saved or not, the eye glided or tracking
    /// a seat (eased, never cut: the frames before stay in its history), the pace, the HUD.
    fn shoot_film(&mut self, ctx: &Ctx, dt: f64, asked: &crate::playtest::Asked) {
        use glam::Vec3;
        use shoal_render::Camera;
        if asked.place.is_some() {
            // A cut ends a glide under way.
            self.dev.glide = None;
        }
        if let Some(into) = &asked.record {
            match &mut self.dev.recorder {
                Some(recorder) => recorder.start(into.as_deref()),
                None => log::warn!("rec: nothing records without --record DIR"),
            }
        }
        if let (Some(pace), Some(ticking)) = (asked.pace, &self.view.ticking) {
            if self.flow.as_ref().is_some_and(|flow| flow.is_online()) {
                // A server's match runs at its own pace (ADR 0118 item 6), as `--speed` does.
                log::warn!("pace: an online match is 1x");
            } else {
                ticking.set_pace(pace);
            }
        }
        if let Some(on) = asked.hud {
            self.dev.hud_off = !on;
        }
        if let Some(deg) = asked.fov {
            self.camera.fov_y = (deg as f32).to_radians();
        }
        let aim = |camera: &Camera, eye: Vec3, at: Vec3| Camera {
            fov_y: camera.fov_y,
            near: camera.near,
            ..Camera::look_at(eye, at)
        };
        if let Some((secs, to, at)) = asked.glide {
            let from = self.camera.position;
            let reach = (Vec3::from(at) - from).length().max(1.0);
            self.dev.glide = Some(Glide {
                from: (from, from + self.camera.forward() * reach),
                to: (Vec3::from(to), Vec3::from(at)),
                start: ctx.time,
                secs,
            });
        }
        if let Some(glide) = &self.dev.glide {
            let t = ((ctx.time - glide.start) / glide.secs.max(1e-6)).clamp(0.0, 1.0) as f32;
            // Eased in and out (smootherstep): no jolt as it sets off or stops.
            let e = t * t * t * (t * (t * 6.0 - 15.0) + 10.0);
            let eye = glide.from.0.lerp(glide.to.0, e);
            let at = glide.from.1.lerp(glide.to.1, e);
            self.camera = aim(&self.camera, eye, at);
            if t >= 1.0 {
                self.dev.glide = None;
            }
        }
        match asked.tracked {
            Some(crate::playtest::Place::At(eye, at)) if self.dev.glide.is_none() => {
                let k = 1.0 - (-dt as f32 * 2.5).exp();
                let look = self.dev.track_look.unwrap_or(Vec3::from(at));
                let look = look.lerp(Vec3::from(at), k);
                let eye = self.camera.position.lerp(Vec3::from(eye), k);
                self.dev.track_look = Some(look);
                self.camera = aim(&self.camera, eye, look);
            }
            _ => self.dev.track_look = None,
        }
    }

    /// A playtest drives the run.
    pub fn driven(&self) -> bool {
        self.dev.playtest.is_some()
    }

    /// The keys drive the local seat: no playtest, or one that holds a key (then the keys
    /// drive it through the bindings, as a player's).
    pub fn keys_drive(&self) -> bool {
        self.dev
            .playtest
            .as_ref()
            .is_none_or(crate::playtest::Playtest::keyed)
    }

    /// The local seat is a bot's (a playtest's `--autopilot`).
    pub fn autopilot(&self) -> bool {
        self.dev.playtest.as_ref().is_some_and(|p| p.autopilot)
    }

    /// The developer's keys: F12 quits; `]` and `[` move the sun up and down (the way it moves,
    /// -1 to 1), unless the player bound them to an action.
    pub fn dev_keys(&self, ctx: &mut Ctx, input: &Input) -> f32 {
        use crate::bindings::{KeyBindings, KeyInput};
        use shoal_app::KeyCode;
        if input.pressed(KeyCode::F12) {
            ctx.exit();
        }
        let games = KeyBindings::new();
        let keys = self.flow.as_ref().map_or(&games, |f| f.bindings());
        let bound = |code: KeyCode| {
            shell::keys::ACTIONS
                .iter()
                .any(|action| keys.keys_of(action).contains(&KeyInput::Key(code)))
        };
        let held = |code: KeyCode| input.key(code) && !bound(code);
        f32::from(u8::from(held(KeyCode::BracketRight)))
            - f32::from(u8::from(held(KeyCode::BracketLeft)))
    }

    /// The window's title, once a second: the tick, the frame rate and the frame's counts.
    pub fn title(&self, ctx: &mut Ctx, stats: Option<shoal_render::FrameStats>) {
        let tick = self.view.game.as_ref().map_or(-1, |g| g.now.tick);
        ctx.window.set_title(&format!(
            "Last One Dry — tick {tick} — {} fps — {:?}",
            self.counted.frames,
            stats.unwrap_or_default()
        ));
    }
}

#[cfg(not(feature = "dev"))]
impl Play {
    pub fn drive(&mut self, _ctx: &mut Ctx, _dt: f64) -> Driven {
        Driven::default()
    }

    pub fn driven(&self) -> bool {
        false
    }

    pub fn keys_drive(&self) -> bool {
        true
    }

    pub fn autopilot(&self) -> bool {
        false
    }

    pub fn dev_keys(&self, _ctx: &mut Ctx, _input: &Input) -> f32 {
        0.0
    }

    pub fn title(&self, _ctx: &mut Ctx, _stats: Option<shoal_render::FrameStats>) {}
}
