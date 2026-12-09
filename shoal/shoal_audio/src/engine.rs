//! Where the mix goes: a sound card through cpal, or nowhere at the pace of one.

use std::ops::{Deref, DerefMut};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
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
    /// Kept alive: dropping it closes the device. None while the device is lost and no other
    /// has been opened yet.
    Device {
        stream: Option<cpal::Stream>,
        /// The default device watched: its name as opened, and the watcher's stop.
        watcher: Option<(Arc<AtomicBool>, JoinHandle<()>)>,
    },
    Silent {
        stop: Arc<AtomicBool>,
        thread: Option<JoinHandle<()>>,
    },
}

/// The mixer, shared between the engine and whatever renders it: the device's callback only
/// ever tries its lock (never waits on it); the engine takes it only to hand it to a stream
/// opened anew, so the voices play on through a device lost and found again.
type SharedMixer = Arc<Mutex<Mixer>>;

/// How often the default output device is asked for, to follow it when it changes.
const WATCH_EVERY: Duration = Duration::from_secs(1);

/// How long after a failed attempt a lost device is looked for again.
const RETRY_EVERY: Duration = Duration::from_secs(2);

/// The game's audio: a [`Controller`] (every method of which it derefs to) whose mixer
/// runs on the sound card's callback, or — with no card, or [`SILENT_ENV`] set — on a
/// thread that pulls and discards samples in real time, so voices start, play out and end
/// exactly as they would aloud. A device that fails (unplugged) or stops being the default is
/// replaced at the next [`AudioEngine::update`] by the default one, the mix carrying on. Not
/// `Send`: keep it on the thread that made it.
pub struct AudioEngine {
    controller: Controller,
    backend: String,
    output: Output,
    mixer: SharedMixer,
    config: EngineConfig,
    /// Raised by the stream's error callback or the default device's watcher.
    lost: Arc<AtomicBool>,
    /// When a lost device may be looked for again.
    retry_at: Option<Instant>,
    rebuilt: u32,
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
        let device = default_device()?;
        let supported = device
            .default_output_config()
            .map_err(|e| AudioError::Device(e.to_string()))?;
        let (controller, mixer) = mixer(MixerConfig {
            sample_rate: supported.sample_rate().0,
            max_voices: config.max_voices,
            command_capacity: config.command_capacity,
        });
        let mixer = Arc::new(Mutex::new(mixer));
        let lost = Arc::new(AtomicBool::new(false));
        let (stream, backend) = open(&device, &mixer, &lost)?;
        let watcher = watch(device_name(&device), &lost);
        Ok(AudioEngine {
            controller,
            backend,
            output: Output::Device {
                stream: Some(stream),
                watcher: Some(watcher),
            },
            mixer,
            config,
            lost,
            retry_at: None,
            rebuilt: 0,
        })
    }

    /// The null backend: a thread renders and discards `silent_period` frames each
    /// period, so time passes as with a device. For tests, benchmarks and CI.
    pub fn silent(config: EngineConfig) -> AudioEngine {
        let rate = config.silent_rate;
        let (controller, mixer) = mixer(MixerConfig {
            sample_rate: rate,
            max_voices: config.max_voices,
            command_capacity: config.command_capacity,
        });
        let mixer = Arc::new(Mutex::new(mixer));
        let (stop, thread) = silently(&mixer, config);
        AudioEngine {
            controller,
            backend: format!("silent ({rate} Hz)"),
            output: Output::Silent {
                stop,
                thread: Some(thread),
            },
            mixer,
            config,
            lost: Arc::new(AtomicBool::new(false)),
            retry_at: None,
            rebuilt: 0,
        }
    }

    /// Once a frame: the output opened anew if it was lost (see [`AudioEngine::recover`]),
    /// then the controller's own update (the clips of voices that ended taken back).
    pub fn update(&mut self) {
        self.recover();
        self.controller.update();
    }

    /// If the device failed or another became the default: a stream opened on the default
    /// device as it is now, the mix carrying on into it at its rate (the silent backend's
    /// thread started anew, for it has no device). Looked for again every couple of seconds
    /// while there is none. Whether an output was opened anew.
    pub fn recover(&mut self) -> bool {
        if !self.lost.load(Ordering::Relaxed) || self.retry_at.is_some_and(|at| Instant::now() < at)
        {
            return false;
        }
        let reopened = match &mut self.output {
            Output::Silent { stop, thread } => {
                stop.store(true, Ordering::Relaxed);
                if let Some(thread) = thread.take() {
                    let _ = thread.join();
                }
                let (new_stop, new_thread) = silently(&self.mixer, self.config);
                *stop = new_stop;
                *thread = Some(new_thread);
                Ok(())
            }
            Output::Device { stream, watcher } => {
                // The old stream closed first: its device may be gone, or still sounding.
                *stream = None;
                if let Some((stop, _)) = watcher.take() {
                    stop.store(true, Ordering::Relaxed);
                }
                self.lost.store(false, Ordering::Relaxed);
                default_device()
                    .and_then(|device| {
                        let (opened, backend) = open(&device, &self.mixer, &self.lost)?;
                        *watcher = Some(watch(device_name(&device), &self.lost));
                        Ok((opened, backend))
                    })
                    .map(|(opened, backend)| {
                        *stream = Some(opened);
                        self.backend = backend;
                    })
            }
        };
        match reopened {
            Ok(()) => {
                self.lost.store(false, Ordering::Relaxed);
                self.retry_at = None;
                self.rebuilt += 1;
                eprintln!("shoal_audio: output opened anew: {}", self.backend);
                true
            }
            Err(error) => {
                eprintln!("shoal_audio: no output device yet ({error})");
                self.lost.store(true, Ordering::Relaxed);
                self.retry_at = Some(Instant::now() + RETRY_EVERY);
                false
            }
        }
    }

    /// Says the output is lost, as a failing stream does: the next [`AudioEngine::update`]
    /// opens it anew. For a device known to have gone, and for the tests.
    pub fn lose(&self) {
        self.lost.store(true, Ordering::Relaxed);
    }

    /// How many times the output has been opened anew.
    pub fn rebuilt(&self) -> u32 {
        self.rebuilt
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
        match &mut self.output {
            Output::Silent { stop, thread } => {
                stop.store(true, Ordering::Relaxed);
                if let Some(thread) = thread.take() {
                    let _ = thread.join();
                }
            }
            Output::Device { watcher, .. } => {
                if let Some((stop, _)) = watcher.take() {
                    stop.store(true, Ordering::Relaxed);
                }
            }
        }
    }
}

fn default_device() -> Result<cpal::Device, AudioError> {
    cpal::default_host()
        .default_output_device()
        .ok_or_else(|| AudioError::Device("no default output device".into()))
}

fn device_name(device: &cpal::Device) -> String {
    device.name().unwrap_or_else(|_| "unnamed device".into())
}

/// The config a device is opened with: its default, at `rate` where it takes that rate in its
/// default's channels and sample format (the mix's rate kept), else its default's rate.
pub(crate) fn pick_config(
    default: cpal::SupportedStreamConfig,
    ranges: impl IntoIterator<Item = cpal::SupportedStreamConfigRange>,
    rate: u32,
) -> cpal::SupportedStreamConfig {
    ranges
        .into_iter()
        .find(|range| {
            range.channels() == default.channels()
                && range.sample_format() == default.sample_format()
                && range.min_sample_rate().0 <= rate
                && rate <= range.max_sample_rate().0
        })
        .map_or(default, |range| {
            range.with_sample_rate(cpal::SampleRate(rate))
        })
}

/// A stream on `device` rendering the shared mixer, its rate the mixer's where the device
/// takes it (else the mixer moved to the device's); its errors raise `lost`. And a log line.
fn open(
    device: &cpal::Device,
    mixer: &SharedMixer,
    lost: &Arc<AtomicBool>,
) -> Result<(cpal::Stream, String), AudioError> {
    let default = device
        .default_output_config()
        .map_err(|e| AudioError::Device(e.to_string()))?;
    let rate = mixer
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .sample_rate();
    let ranges = device
        .supported_output_configs()
        .map(|ranges| ranges.collect::<Vec<_>>())
        .unwrap_or_default();
    let supported = pick_config(default, ranges, rate);
    let stream_config: cpal::StreamConfig = supported.config();
    mixer
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .set_sample_rate(stream_config.sample_rate.0);
    let stream = match supported.sample_format() {
        cpal::SampleFormat::F32 => build::<f32>(device, &stream_config, mixer, lost),
        cpal::SampleFormat::I16 => build::<i16>(device, &stream_config, mixer, lost),
        cpal::SampleFormat::U16 => build::<u16>(device, &stream_config, mixer, lost),
        cpal::SampleFormat::I32 => build::<i32>(device, &stream_config, mixer, lost),
        other => Err(AudioError::Device(format!(
            "unsupported sample format {other}"
        ))),
    }?;
    stream
        .play()
        .map_err(|e| AudioError::Device(e.to_string()))?;
    let backend = format!(
        "{} / {} ({} Hz, {} ch, {})",
        cpal::default_host().id().name(),
        device_name(device),
        stream_config.sample_rate.0,
        stream_config.channels,
        supported.sample_format()
    );
    Ok((stream, backend))
}

/// A thread asking every [`WATCH_EVERY`] for the default output device, raising `lost` once it
/// is no longer the one named `opened` (another chosen, or none left).
fn watch(opened: String, lost: &Arc<AtomicBool>) -> (Arc<AtomicBool>, JoinHandle<()>) {
    let stop = Arc::new(AtomicBool::new(false));
    let thread = {
        let (stop, lost) = (Arc::clone(&stop), Arc::clone(lost));
        std::thread::Builder::new()
            .name("shoal_audio device watch".into())
            .spawn(move || {
                let host = cpal::default_host();
                while !stop.load(Ordering::Relaxed) {
                    std::thread::sleep(WATCH_EVERY);
                    let now = host.default_output_device().map(|d| device_name(&d));
                    if !stop.load(Ordering::Relaxed) && now.as_deref() != Some(opened.as_str()) {
                        lost.store(true, Ordering::Relaxed);
                        return;
                    }
                }
            })
            .expect("spawn the audio device's watcher")
    };
    (stop, thread)
}

/// The silent backend's thread over the shared mixer.
fn silently(mixer: &SharedMixer, config: EngineConfig) -> (Arc<AtomicBool>, JoinHandle<()>) {
    let rate = mixer
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .sample_rate();
    let stop = Arc::new(AtomicBool::new(false));
    let period = config.silent_period.max(1);
    let thread = {
        let (stop, mixer) = (Arc::clone(&stop), Arc::clone(mixer));
        std::thread::Builder::new()
            .name("shoal_audio silent".into())
            .spawn(move || {
                let mut buffer = vec![0.0f32; period * 2];
                let every = Duration::from_secs_f64(period as f64 / rate as f64);
                let mut next = Instant::now();
                while !stop.load(Ordering::Relaxed) {
                    if let Ok(mut mixer) = mixer.try_lock() {
                        mixer.render(&mut buffer);
                    }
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
    (stop, thread)
}

fn build<T>(
    device: &cpal::Device,
    config: &cpal::StreamConfig,
    mixer: &SharedMixer,
    lost: &Arc<AtomicBool>,
) -> Result<cpal::Stream, AudioError>
where
    T: cpal::SizedSample + OutputSample + Send + 'static,
{
    let channels = config.channels as usize;
    let (mixer, lost) = (Arc::clone(mixer), Arc::clone(lost));
    device
        .build_output_stream::<T, _, _>(
            config,
            move |data: &mut [T], _| match mixer.try_lock() {
                Ok(mut mixer) => mixer.render_to(data, channels),
                // Only while a stream is opened anew: a buffer of silence.
                Err(_) => data.fill(T::from_f32(0.0)),
            },
            move |error| {
                eprintln!("shoal_audio: stream error: {error}");
                lost.store(true, Ordering::Relaxed);
            },
            None,
        )
        .map_err(|e| AudioError::Device(e.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Bus, Clip, VoiceParams};

    fn range(channels: u16, lo: u32, hi: u32) -> cpal::SupportedStreamConfigRange {
        cpal::SupportedStreamConfigRange::new(
            channels,
            cpal::SampleRate(lo),
            cpal::SampleRate(hi),
            cpal::SupportedBufferSize::Unknown,
            cpal::SampleFormat::F32,
        )
    }

    #[test]
    fn a_device_found_again_keeps_the_mix_rate_where_it_can() {
        let default = range(2, 44_100, 44_100).with_sample_rate(cpal::SampleRate(44_100));
        let kept = pick_config(default.clone(), [range(2, 8_000, 96_000)], 48_000);
        assert_eq!(kept.sample_rate().0, 48_000);
        let other_channels = pick_config(default.clone(), [range(6, 8_000, 96_000)], 48_000);
        assert_eq!(other_channels.sample_rate().0, 44_100, "its own default");
        let none = pick_config(default, [], 48_000);
        assert_eq!(none.sample_rate().0, 44_100);
    }

    /// The silent backend lost and opened anew: the voice playing plays on, the controller
    /// unchanged.
    #[test]
    fn an_output_lost_is_opened_anew_and_its_voices_play_on() {
        let mut audio = AudioEngine::silent(EngineConfig::default());
        let tone: Vec<f32> = (0..48_000).map(|i| (i as f32 * 0.05).sin() * 0.1).collect();
        let clip = Clip::from_interleaved(1, 48_000, &tone, audio.sample_rate());
        let voice = audio.play(&clip, VoiceParams::on(Bus::Sfx).looping());
        audio.update();
        assert!(!audio.recover(), "nothing lost");
        audio.lose();
        audio.update();
        assert_eq!(audio.rebuilt(), 1);
        let rendered = audio.stats().frames;
        let started = Instant::now();
        while audio.stats().frames == rendered && started.elapsed().as_secs() < 5 {
            std::thread::sleep(Duration::from_millis(5));
        }
        assert!(audio.stats().frames > rendered, "rendering again");
        assert!(audio.is_playing(voice), "the voice plays on");
    }
}
