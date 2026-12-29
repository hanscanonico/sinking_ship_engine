//! Shoal's audio: clips decoded at load, a mixer that never allocates or locks, 3D voices.
//! ```
//! use shoal_audio::{AudioEngine, Bus, Clip, EngineConfig, Listener, Spatial, VoiceParams};
//! use glam::Vec3;
//!
//! let mut audio = AudioEngine::silent(EngineConfig::default()); // AudioEngine::new for a sound card
//! let beep: Vec<f32> = (0..4800).map(|i| (i as f32 * 0.06).sin() * 0.2).collect();
//! let clip = Clip::from_interleaved(1, 48_000, &beep, audio.sample_rate());
//! audio.set_bus_volume(Bus::Sfx, 0.8, 0.0);
//! audio.set_listener(Listener { position: Vec3::ZERO, forward: Vec3::NEG_Z, up: Vec3::Y });
//! let voice = audio.play(&clip, VoiceParams::on(Bus::Sfx).at(Spatial::new(Vec3::new(3.0, 0.0, 0.0), 2.0, 30.0)));
//! audio.set_position(voice, Vec3::new(-3.0, 0.0, 0.0));
//! audio.update(); // once a frame: takes back the clips of voices that ended
//! ```

mod clip;
#[cfg_attr(target_family = "wasm", path = "page.rs")]
mod device;
mod engine;
mod limiter;
mod mixer;
mod range;
mod reverb;
mod spatial;

pub use clip::{Clip, Format};
pub use engine::{AudioEngine, EngineConfig, SILENT_ENV};
pub use limiter::{Limiter, LIMIT_AHEAD, LIMIT_CEILING, LIMIT_RELEASE};
pub use mixer::{
    mixer, Bus, Controller, Mixer, MixerConfig, MixerStats, OutputSample, StatsSnapshot, VoiceId,
    VoiceParams, BLOCK_FRAMES, DUCKED, MIN_STOP_FADE,
};
pub use range::Squeeze;
pub use reverb::{Space, REACH_MOST};
pub use spatial::{
    air_hz, distance_gain, one_pole_coefficient, pan_gains, Listener, Placed, Spatial, EAR_GAP,
    OPEN_HZ, SPATIAL_WIDTH,
};

#[derive(Debug)]
pub enum AudioError {
    Io(String, std::io::Error),
    Decode(String),
    Device(String),
}

impl std::fmt::Display for AudioError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            AudioError::Io(path, e) => write!(f, "reading {path}: {e}"),
            AudioError::Decode(why) => write!(f, "decoding: {why}"),
            AudioError::Device(why) => write!(f, "audio device: {why}"),
        }
    }
}

impl std::error::Error for AudioError {}
