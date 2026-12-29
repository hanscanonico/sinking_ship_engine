//! The sound card, through cpal.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
pub(crate) use cpal::Stream;

use crate::mixer::{OutputSample, SharedMixer};
use crate::AudioError;

pub(crate) const WATCH_EVERY: Duration = Duration::from_secs(1);

pub(crate) fn rate_of(device: &cpal::Device) -> Result<u32, AudioError> {
    let config = device.default_output_config();
    config
        .map(|config| config.sample_rate().0)
        .map_err(|e| AudioError::Device(e.to_string()))
}

pub(crate) fn default_device() -> Result<cpal::Device, AudioError> {
    cpal::default_host()
        .default_output_device()
        .ok_or_else(|| AudioError::Device("no default output device".into()))
}

pub(crate) fn device_name(device: &cpal::Device) -> String {
    device.name().unwrap_or_else(|_| "unnamed device".into())
}

/// The device's default config, at the mix's `rate` where it takes it in those channels and format.
fn pick_config(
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
pub(crate) fn open(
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
pub(crate) fn watch(opened: Option<String>, lost: &Arc<AtomicBool>) -> Arc<AtomicBool> {
    let stop = Arc::new(AtomicBool::new(false));
    let (stopped, lost) = (Arc::clone(&stop), Arc::clone(lost));
    shoal_os::thread::Builder::new()
        .name("shoal_audio device watch".into())
        .spawn(move || {
            let host = cpal::default_host();
            while !stopped.load(Ordering::Relaxed) {
                shoal_os::thread::sleep(WATCH_EVERY);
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
}
