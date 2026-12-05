//! Where the mix goes: a sound card through cpal, or nowhere at the pace of one.

use std::ops::{Deref, DerefMut};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};

use crate::mixer::{mixer, Controller, Mixer, MixerConfig, OutputSample};
use crate::{AudioError, Clip};

/// Set to `silent` (or `0`/`off`) to make [`AudioEngine::new`] skip the sound card.
pub const SILENT_ENV: &str = "SHOAL_AUDIO";

/// What the engine is made with.
#[derive(Clone, Copy, Debug)]
pub struct EngineConfig {
    /// Voices that can sound at once.
    pub max_voices: usize,
    /// Commands that can wait between two callbacks.
    pub command_capacity: usize,
    /// The silent backend's rate (a device uses its own).
    pub silent_rate: u32,
    /// Frames the silent backend renders at a time.
    pub silent_period: usize,
}

impl Default for EngineConfig {
    fn default() -> Self {
        EngineConfig {
            max_voices: 64,
            command_capacity: 1024,
            silent_rate: 48_000,
            silent_period: 512,
        }
    }
}

enum Output {
    /// Kept alive: dropping it closes the device.
    Device { _stream: cpal::Stream },
    Silent {
        stop: Arc<AtomicBool>,
        thread: Option<JoinHandle<()>>,
    },
}

/// The game's audio: a [`Controller`] (every method of which it derefs to) whose mixer
/// runs on the sound card's callback, or — with no card, or [`SILENT_ENV`] set — on a
/// thread that pulls and discards samples in real time, so voices start, play out and end
/// exactly as they would aloud. Not `Send`: keep it on the thread that made it.
pub struct AudioEngine {
    controller: Controller,
    backend: String,
    output: Output,
}

impl AudioEngine {
    /// The default output device, or the silent backend if there is none (or it fails, or
    /// [`SILENT_ENV`] asks for silence).
    pub fn new(config: EngineConfig) -> AudioEngine {
        let silent =
            std::env::var(SILENT_ENV).is_ok_and(|v| matches!(v.as_str(), "silent" | "0" | "off"));
        if !silent {
            match AudioEngine::with_device(config) {
                Ok(engine) => return engine,
                Err(error) => {
                    eprintln!("shoal_audio: no output device ({error}); playing silently")
                }
            }
        }
        AudioEngine::silent(config)
    }

    /// The default output device through cpal (WASAPI on Windows).
    pub fn with_device(config: EngineConfig) -> Result<AudioEngine, AudioError> {
        let host = cpal::default_host();
        let device = host
            .default_output_device()
            .ok_or_else(|| AudioError::Device("no default output device".into()))?;
        let supported = device
            .default_output_config()
            .map_err(|e| AudioError::Device(e.to_string()))?;
        let stream_config: cpal::StreamConfig = supported.config();
        let (controller, mixer) = mixer(MixerConfig {
            sample_rate: stream_config.sample_rate.0,
            max_voices: config.max_voices,
            command_capacity: config.command_capacity,
        });
        let name = device.name().unwrap_or_else(|_| "unnamed device".into());
        let stream = match supported.sample_format() {
            cpal::SampleFormat::F32 => build::<f32>(&device, &stream_config, mixer),
            cpal::SampleFormat::I16 => build::<i16>(&device, &stream_config, mixer),
            cpal::SampleFormat::U16 => build::<u16>(&device, &stream_config, mixer),
            cpal::SampleFormat::I32 => build::<i32>(&device, &stream_config, mixer),
            other => Err(AudioError::Device(format!(
                "unsupported sample format {other}"
            ))),
        }?;
        stream
            .play()
            .map_err(|e| AudioError::Device(e.to_string()))?;
        Ok(AudioEngine {
            controller,
            backend: format!(
                "{} / {name} ({} Hz, {} ch, {})",
                host.id().name(),
                stream_config.sample_rate.0,
                stream_config.channels,
                supported.sample_format()
            ),
            output: Output::Device { _stream: stream },
        })
    }

    /// The null backend: a thread renders and discards `silent_period` frames each
    /// period, so time passes as with a device. For tests, benchmarks and CI.
    pub fn silent(config: EngineConfig) -> AudioEngine {
        let rate = config.silent_rate;
        let (controller, mut mixer) = mixer(MixerConfig {
            sample_rate: rate,
            max_voices: config.max_voices,
            command_capacity: config.command_capacity,
        });
        let stop = Arc::new(AtomicBool::new(false));
        let period = config.silent_period.max(1);
        let thread = {
            let stop = stop.clone();
            std::thread::Builder::new()
                .name("shoal_audio silent".into())
                .spawn(move || {
                    let mut buffer = vec![0.0f32; period * 2];
                    let every = Duration::from_secs_f64(period as f64 / rate as f64);
                    let mut next = Instant::now();
                    while !stop.load(Ordering::Relaxed) {
                        mixer.render(&mut buffer);
                        next += every;
                        let now = Instant::now();
                        if next > now {
                            std::thread::sleep(next - now);
                        } else {
                            next = now;
                        }
                    }
                })
                .expect("spawn the silent audio thread")
        };
        AudioEngine {
            controller,
            backend: format!("silent ({rate} Hz)"),
            output: Output::Silent {
                stop,
                thread: Some(thread),
            },
        }
    }

    /// What the mix goes to, for a log line.
    pub fn backend(&self) -> &str {
        &self.backend
    }

    /// Whether the mix is going nowhere.
    pub fn is_silent(&self) -> bool {
        matches!(self.output, Output::Silent { .. })
    }

    /// Reads and decodes a `.wav` or `.ogg` at the mixer's rate.
    pub fn load(&self, path: impl AsRef<Path>) -> Result<Clip, AudioError> {
        Clip::load(path, self.controller.sample_rate())
    }

    /// Decodes a `.wav` or `.ogg` file's bytes at the mixer's rate.
    pub fn decode(&self, bytes: &[u8]) -> Result<Clip, AudioError> {
        Clip::decode(bytes, self.controller.sample_rate())
    }
}

impl Deref for AudioEngine {
    type Target = Controller;
    fn deref(&self) -> &Controller {
        &self.controller
    }
}

impl DerefMut for AudioEngine {
    fn deref_mut(&mut self) -> &mut Controller {
        &mut self.controller
    }
}

impl Drop for AudioEngine {
    fn drop(&mut self) {
        if let Output::Silent { stop, thread } = &mut self.output {
            stop.store(true, Ordering::Relaxed);
            if let Some(thread) = thread.take() {
                let _ = thread.join();
            }
        }
    }
}

fn build<T>(
    device: &cpal::Device,
    config: &cpal::StreamConfig,
    mut mixer: Mixer,
) -> Result<cpal::Stream, AudioError>
where
    T: cpal::SizedSample + OutputSample + Send + 'static,
{
    let channels = config.channels as usize;
    device
        .build_output_stream::<T, _, _>(
            config,
            move |data: &mut [T], _| mixer.render_to(data, channels),
            |error| eprintln!("shoal_audio: stream error: {error}"),
            None,
        )
        .map_err(|e| AudioError::Device(e.to_string()))
}
