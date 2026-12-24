//! The developer's part of a frame, none of it in a build without `dev` (ADR 0058).

use crate::play::Play;
use shoal_app::{Ctx, Input};
use shoal_render::{GpuOptions, RendererConfig};

/// From the environment only in a dev build (ADR 0063).
pub fn gpu_options() -> GpuOptions {
    if cfg!(feature = "dev") {
        GpuOptions::from_env()
    } else {
        GpuOptions::default()
    }
}

/// `SHOAL_*` read only in a dev build (ADR 0063); her livery its extension either way (ADR 0066).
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

#[derive(Default)]
pub struct Driven {
    pub shots: Vec<String>,
    pub injected: Option<Input>,
    pub placed: bool,
}

#[derive(Default)]
pub struct Dev {
    #[cfg(feature = "dev")]
    pub playtest: Option<crate::playtest::Playtest>,
    /// `--grab N path`.
    #[cfg(feature = "dev")]
    pub grab: Option<(u64, String)>,
    /// `--record DIR`; saves while a playtest's `rec` has it on.
    #[cfg(feature = "dev")]
    pub recorder: Option<crate::record::Recorder>,
    /// `--draft`: a recorded frame drawn once, as the window's (ADR 0318).
    pub draft: bool,
    /// The run's clock where `--record` has it the frames' (ADR 0121): set at each.
    #[cfg(feature = "dev")]
    pub frames: Option<std::sync::Arc<crate::clock::Frames>>,
    #[cfg(feature = "dev")]
    pub glide: Option<Glide>,
    /// Where the free eye tracking a seat looks, eased as the eye is.
    #[cfg(feature = "dev")]
    pub track_look: Option<glam::Vec3>,
    /// The HUD, the feed and the menus not drawn (`hud off`).
    pub hud_off: bool,
    /// The last frame was not drawn (`Play::skips_ahead`).
    pub skipped: bool,
    /// A script's `fov`, over the settings' (radians, top to bottom).
    pub lens: Option<f32>,
    /// `--view`, `view NAME` and F3's (ADR 0136).
    #[cfg(feature = "dev")]
    pub view: shoal_render::DebugView,
}

/// The free eye's eye and target eased, from a moment of the run's clock.
#[cfg(feature = "dev")]
pub struct Glide {
    from: (glam::Vec3, glam::Vec3),
    to: (glam::Vec3, glam::Vec3),
    start: f64,
    secs: f64,
}

#[cfg(feature = "dev")]
impl Dev {
    pub fn grabs(&self, shown: u64, shots: &mut Vec<String>) {
        if let Some((at, path)) = &self.grab {
            if *at == shown {
                shots.push(path.clone());
            }
        }
    }

    /// A shot's frame saved to `path`, or why not: logged, and told to the playtest.
    pub fn save_shot(&mut self, path: &str, px: &[u8], w: u32, h: u32) -> bool {
        if let Some(dir) = std::path::Path::new(path).parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let failed = image::save_buffer(path, px, w, h, image::ExtendedColorType::Rgba8)
            .err()
            .map(|e| e.to_string());
        if let Some(why) = &failed {
            log::error!("{path}: {why}");
        }
        let saved = failed.is_none();
        if let Some(playtest) = &mut self.playtest {
            playtest.shot_saved(path, failed);
        }
        saved
    }
}

#[cfg(feature = "dev")]
impl Dev {
    pub fn recording(&self) -> bool {
        self.recorder
            .as_ref()
            .is_some_and(crate::record::Recorder::on)
    }

    pub fn record(&mut self, px: Vec<u8>, w: u32, h: u32) {
        if let Some(recorder) = &mut self.recorder {
            recorder.take(px, w, h);
        }
    }

    /// A frame's `Ctx::time`, in seconds.
    pub fn frame_at(&self, seconds: f64) {
        if let Some(frames) = &self.frames {
            frames.set(seconds);
        }
    }

    /// A recorded run is heard by its film alone.
    pub fn tape(&mut self) -> Option<crate::audio::Audio> {
        let recorder = self.recorder.as_mut()?;
        let (mut audio, mixer) = crate::audio::Audio::offline(crate::record::TAPE_RATE);
        audio.wait_loaded();
        recorder.hear(mixer);
        Some(audio)
    }

    /// `kept`: a studio's frames between those asked for are heard by nobody.
    pub fn listen(&mut self, seconds: f64, kept: bool) {
        if let Some(recorder) = &mut self.recorder {
            recorder.listen(seconds, kept);
        }
    }

    /// Frames to come go into `folder`, under `--record`'s.
    pub fn record_into(&mut self, folder: &str) {
        if let Some(recorder) = &mut self.recorder {
            recorder.start(Some(folder));
        }
    }
}

#[cfg(not(feature = "dev"))]
impl Play {
    pub fn skips_ahead(&self, _shots: &[String]) -> bool {
        false
    }
}

#[cfg(not(feature = "dev"))]
impl Dev {
    pub fn grabs(&self, _shown: u64, _shots: &mut Vec<String>) {}

    pub fn save_shot(&mut self, _path: &str, _px: &[u8], _w: u32, _h: u32) -> bool {
        false
    }

    pub fn frame_at(&self, _seconds: f64) {}

    pub fn recording(&self) -> bool {
        false
    }

    pub fn record(&mut self, _px: Vec<u8>, _w: u32, _h: u32) {}

    pub fn tape(&mut self) -> Option<crate::audio::Audio> {
        None
    }

    pub fn listen(&mut self, _seconds: f64, _kept: bool) {}

    pub fn record_into(&mut self, _folder: &str) {}
}

/// From this pace a film's script is on its way to a moment, not showing one.
#[cfg(feature = "dev")]
const SKIPS_FROM: f64 = 4.0;

#[cfg(feature = "dev")]
impl Play {
    /// A draft's frame neither kept nor pressed on, its match sped up: heard, not drawn (ADR 0371).
    pub fn skips_ahead(&self, shots: &[String]) -> bool {
        let sped = (self.view.ticking.as_ref()).is_some_and(|t| t.pace() >= SKIPS_FROM);
        sped && self.dev.draft
            && self.dev.recorder.is_some()
            && !self.dev.recording()
            && self.dev.hud_off
            && self.dev.grab.is_none()
            && self.view.game.is_some()
            && shots.is_empty()
    }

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
            eye: self.camera.position.to_array(),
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
            injected: (self.dev.playtest.as_ref())
                .and_then(|p| p.input(ctx.input, size, self.grab_asked)),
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

    /// The eye eased, never cut: the frames before stay in its history.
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
            if !ticking.control(crate::match_loop::Control::Pace(pace)) {
                log::warn!("pace: an online match is 1x");
            }
        }
        if let Some(on) = asked.hud {
            self.dev.hud_off = !on;
        }
        if let Some(view) = asked.view {
            self.dev.view = view;
        }
        if let Some(deg) = asked.fov {
            self.dev.lens = Some((deg as f32).to_radians());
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

    pub fn driven(&self) -> bool {
        self.dev.playtest.is_some()
    }

    /// No playtest, or one that holds a key (the keys then go through the player's bindings).
    pub fn keys_drive(&self) -> bool {
        self.dev
            .playtest
            .as_ref()
            .is_none_or(crate::playtest::Playtest::keyed)
    }

    pub fn autopilot(&self) -> bool {
        self.dev.playtest.as_ref().is_some_and(|p| p.autopilot)
    }

    /// F12 quits; F3 the next debug view, `]` and `[` move the sun (-1 to 1) unless bound.
    pub fn dev_keys(&mut self, ctx: &mut Ctx, input: &Input) -> f32 {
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
        if input.pressed(KeyCode::F3) && !bound(KeyCode::F3) {
            self.dev.view = self.dev.view.next();
            log::info!("debug view: {}", self.dev.view.name());
        }
        f32::from(u8::from(held(KeyCode::BracketRight)))
            - f32::from(u8::from(held(KeyCode::BracketLeft)))
    }

    /// The film's frames too, which no key steers.
    pub fn show_buffers(&self, ctx: &mut Ctx) {
        ctx.renderer.debug_view = self.dev.view;
    }

    /// Once a second.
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

    pub fn dev_keys(&mut self, _ctx: &mut Ctx, _input: &Input) -> f32 {
        0.0
    }

    pub fn show_buffers(&self, _ctx: &mut Ctx) {}

    pub fn title(&self, _ctx: &mut Ctx, _stats: Option<shoal_render::FrameStats>) {}
}
