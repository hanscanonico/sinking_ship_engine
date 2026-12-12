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

#[cfg(not(feature = "dev"))]
impl Dev {
    pub fn grabs(&self, _shown: u64, _shots: &mut Vec<String>) {}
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
        if asked.quit {
            ctx.exit();
        }
        let driven = Driven {
            shots: asked.shots,
            injected: playtest.input(ctx.input, ctx.renderer.size()),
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
