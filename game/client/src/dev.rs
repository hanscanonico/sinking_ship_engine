//! The developer's part of a frame, none of it in a build without `dev` (ADR 0058).

use shoal_app::Input;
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
    /// `--shaders`' (ADR 0648).
    #[cfg(feature = "dev")]
    pub sets: crate::shader_sets::ShaderSets,
}

/// The free eye's eye and target eased, from a moment of the run's clock.
#[cfg(feature = "dev")]
pub struct Glide {
    pub(crate) from: (glam::Vec3, glam::Vec3),
    pub(crate) to: (glam::Vec3, glam::Vec3),
    pub(crate) start: f64,
    pub(crate) secs: f64,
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

    /// Before the shots' own frame, which then finds the moment as these did (ADR 0648).
    pub fn shoot_sets(
        &mut self,
        r: &mut shoal_render::Renderer,
        items: &[shoal_render::DrawItem],
        seen: (&shoal_render::Camera, &shoal_render::Lighting),
        shots: &[String],
    ) {
        if shots.is_empty() {
            return;
        }
        for (name, (w, h, px)) in self.sets.taken(r, items, seen) {
            for shot in shots {
                self.save_shot(&crate::shader_sets::path_of(shot, &name), &px, w, h);
            }
        }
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
