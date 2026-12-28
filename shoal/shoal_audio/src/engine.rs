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

#[derive(Clone, Copy, Debug)]
pub struct EngineConfig {
    pub max_voices: usize,
    /// Commands that can wait between two callbacks.
    pub command_capacity: usize,
    /// A device uses its own.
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
    /// Dropping the stream closes the device; None only while another is opened.
    Device(Option<cpal::Stream>),
    Silent {
        stop: Arc<AtomicBool>,
        thread: Option<JoinHandle<()>>,
    },
}

/// The callback only tries the lock; the engine takes it to hand the voices to a new stream.
type SharedMixer = Arc<Mutex<Mixer>>;

const WATCH_EVERY: Duration = Duration::from_secs(1);

const RETRY_EVERY: Duration = Duration::from_secs(2);

/// Derefs to its [`Controller`]; silent, it renders in real time so voices end as aloud.
pub struct AudioEngine {
    controller: Controller,
    backend: String,
    output: Output,
    mixer: SharedMixer,
    config: EngineConfig,
    /// Raised by the stream's error callback or the default device's watcher.
    lost: Arc<AtomicBool>,
    /// Stops the watcher; None where the engine is silent by choice.
    watcher: Option<Arc<AtomicBool>>,
    retry_at: Option<Instant>,
    rebuilt: u32,
}

impl AudioEngine {
    /// The default output device, else silent until there is one.
    pub fn new(config: EngineConfig) -> AudioEngine {
        let silent =
            std::env::var(SILENT_ENV).is_ok_and(|v| matches!(v.as_str(), "silent" | "0" | "off"));
        if !silent {
            match AudioEngine::with_device(config) {
                Ok(engine) => return engine,
                Err(error) => {
                    eprintln!("shoal_audio: no output device ({error}); playing silently");
                    return AudioEngine::waiting(config);
                }
            }
        }
        AudioEngine::silent(config)
    }

    fn with_device(config: EngineConfig) -> Result<AudioEngine, AudioError> {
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
        let watcher = watch(Some(device_name(&device)), &lost);
        Ok(AudioEngine {
            controller,
            backend,
            output: Output::Device(Some(stream)),
            mixer,
            config,
            lost,
            watcher: Some(watcher),
            retry_at: None,
            rebuilt: 0,
        })
    }

    /// Silent until the system has an output device.
    fn waiting(config: EngineConfig) -> AudioEngine {
        let mut engine = AudioEngine::silent(config);
        engine.watcher = Some(watch(None, &engine.lost));
        engine
    }

    /// A thread renders and discards frames at a device's pace: for tests, benchmarks and CI.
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
            watcher: None,
            retry_at: None,
            rebuilt: 0,
        }
    }

    /// Once a frame.
    pub fn update(&mut self) {
        self.recover();
        self.controller.update();
    }

    /// Reopens a lost or no longer default device, the mix carrying on; true if it did.
    pub fn recover(&mut self) -> bool {
        if !self.lost.load(Ordering::Relaxed) || self.retry_at.is_some_and(|at| Instant::now() < at)
        {
            return false;
        }
        let by_choice = self.watcher.is_none();
        self.unwatch();
        // The old stream closed first: its device may be gone, or still sounding.
        if let Output::Device(stream) = &mut self.output {
            *stream = None;
        }
        self.lost.store(false, Ordering::Relaxed);
        if by_choice {
            self.play_silently();
            self.rebuilt += 1;
            return true;
        }
        let opened = default_device().and_then(|device| {
            let (stream, backend) = open(&device, &self.mixer, &self.lost)?;
            Ok((stream, backend, device_name(&device)))
        });
        match opened {
            Ok((stream, backend, name)) => {
                self.hush();
                self.output = Output::Device(Some(stream));
                self.backend = backend;
                self.watcher = Some(watch(Some(name), &self.lost));
                self.retry_at = None;
                self.rebuilt += 1;
                eprintln!("shoal_audio: output opened anew: {}", self.backend);
                true
            }
            Err(error) => {
                if matches!(self.output, Output::Device(_)) {
                    eprintln!("shoal_audio: no output device ({error}); playing silently");
                    self.play_silently();
                }
                self.watcher = Some(watch(None, &self.lost));
                self.retry_at = Some(Instant::now() + RETRY_EVERY);
                false
            }
        }
    }

    /// The voices go on and end as aloud, so none wait for a device to be heard late.
    fn play_silently(&mut self) {
        self.hush();
        let (stop, thread) = silently(&self.mixer, self.config);
        self.output = Output::Silent {
            stop,
            thread: Some(thread),
        };
    }

    /// Ends the thread that plays to no device.
    fn hush(&mut self) {
        if let Output::Silent { stop, thread } = &mut self.output {
            stop.store(true, Ordering::Relaxed);
            if let Some(thread) = thread.take() {
                let _ = thread.join();
            }
        }
    }

    fn unwatch(&mut self) {
        if let Some(stop) = self.watcher.take() {
            stop.store(true, Ordering::Relaxed);
        }
    }

    /// The next [`AudioEngine::update`] opens the output anew.
    pub fn lose(&self) {
        self.lost.store(true, Ordering::Relaxed);
    }

    pub fn rebuilt(&self) -> u32 {
        self.rebuilt
    }

    /// For a log line.
    pub fn backend(&self) -> &str {
        &self.backend
    }

    pub fn load(&self, path: impl AsRef<Path>) -> Result<Clip, AudioError> {
        Clip::load(path, self.controller.sample_rate())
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
        self.unwatch();
        self.hush();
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

/// The device's default config, at the mix's `rate` where it takes it in those channels and format.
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

/// The mixer moves to the device's rate if it must; stream errors raise `lost`.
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

/// Raises `lost` once the default output device is no longer the one named `opened`, None for none.
fn watch(opened: Option<String>, lost: &Arc<AtomicBool>) -> Arc<AtomicBool> {
    let stop = Arc::new(AtomicBool::new(false));
    let (stopped, lost) = (Arc::clone(&stop), Arc::clone(lost));
    std::thread::Builder::new()
        .name("shoal_audio device watch".into())
        .spawn(move || {
            let host = cpal::default_host();
            while !stopped.load(Ordering::Relaxed) {
                std::thread::sleep(WATCH_EVERY);
                let now = host.default_output_device().map(|d| device_name(&d));
                if !stopped.load(Ordering::Relaxed) && now != opened {
                    lost.store(true, Ordering::Relaxed);
                    return;
                }
            }
        })
        .expect("spawn the audio device's watcher");
    stop
}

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

    /// On a machine with a device it is opened; on one with none the engine goes on waiting.
    #[test]
    fn started_with_no_device_it_plays_silently_until_there_is_one() {
        let mut audio = AudioEngine::waiting(EngineConfig::default());
        assert!(audio.backend().starts_with("silent"));
        let clip = Clip::from_interleaved(1, 48_000, &[0.0; 480], audio.sample_rate());
        let voice = audio.play(&clip, VoiceParams::on(Bus::Sfx));
        let there = default_device().is_ok_and(|d| d.default_output_config().is_ok());
        let started = Instant::now();
        while started.elapsed() < WATCH_EVERY * 4 && (audio.rebuilt() == 0 || !there) {
            audio.update();
            std::thread::sleep(Duration::from_millis(5));
        }
        assert!(!audio.is_playing(voice), "ended meanwhile, unheard");
        assert_eq!(audio.rebuilt() == 1, there);
        assert_eq!(matches!(audio.output, Output::Device(Some(_))), there);
        assert!(audio.watcher.is_some(), "still watched");
    }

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
