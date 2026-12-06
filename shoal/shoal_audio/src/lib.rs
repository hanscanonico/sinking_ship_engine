//! Shoal's audio: sounds decoded once at load, a mixer on the audio callback that never
//! allocates or locks, buses, 3D voices, and output through cpal (WASAPI on Windows) or a
//! silent backend.
//!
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
//!
//! - [`Clip`]: WAV (`hound`) or Ogg Vorbis (`lewton`) decoded to f32 and resampled (cubic)
//!   to the mixer's rate when loaded.
//! - [`mixer()`] makes a [`Controller`] / [`Mixer`] pair; [`Mixer::render`] pulls samples
//!   directly, which is how the mixer is tested.
//! - The mix leaves through a master [`Limiter`]: no sum of voices clips.
//! - [`AudioEngine`] runs the mixer on a device or the silent backend and derefs to its
//!   [`Controller`].

#![warn(missing_docs)]

mod clip;
mod engine;
mod limiter;
mod mixer;
mod spatial;

pub use clip::{Clip, Format};
pub use engine::{AudioEngine, EngineConfig, SILENT_ENV};
pub use limiter::{Limiter, LIMIT_CEILING, LIMIT_RELEASE};
pub use mixer::{
    mixer, Bus, Controller, Mixer, MixerConfig, MixerStats, OutputSample, StatsSnapshot, VoiceId,
    VoiceParams, BLOCK_FRAMES, MIN_STOP_FADE,
};
pub use spatial::{
    distance_gain, one_pole_coefficient, pan_gains, Listener, Spatial, OPEN_HZ, SPATIAL_WIDTH,
};

/// Converts decibels to a linear gain.
pub fn db_to_linear(db: f32) -> f32 {
    10f32.powf(db / 20.0)
}

/// Converts a linear gain to decibels (silence is -1000).
pub fn linear_to_db(gain: f32) -> f32 {
    if gain <= 0.0 {
        -1000.0
    } else {
        20.0 * gain.log10()
    }
}

/// What can go wrong loading a sound or opening a device.
#[derive(Debug)]
pub enum AudioError {
    /// A file could not be read.
    Io(String, std::io::Error),
    /// The bytes were not a sound we decode.
    Decode(String),
    /// No device, or it would not open.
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
