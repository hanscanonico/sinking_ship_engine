//! Sounds decoded once, at load, into f32 frames at the mixer's rate.

use std::fmt;
use std::io::Cursor;
use std::path::Path;
use std::sync::Arc;

use crate::AudioError;

/// A decoded sound: interleaved f32 frames, one or two channels, at the rate it was
/// resampled to. Cheap to clone (an `Arc`); the mixer plays it without copying.
#[derive(Clone)]
pub struct Clip(pub(crate) Arc<ClipData>);

pub(crate) struct ClipData {
    pub(crate) samples: Box<[f32]>,
    pub(crate) channels: usize,
    pub(crate) frames: usize,
    pub(crate) sample_rate: u32,
}

impl fmt::Debug for Clip {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Clip")
            .field("channels", &self.0.channels)
            .field("frames", &self.0.frames)
            .field("sample_rate", &self.0.sample_rate)
            .finish()
    }
}

/// What a file holds, told by its extension or its first bytes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Format {
    /// RIFF WAVE, 8/16/24/32-bit integer or 32-bit float (decoded by `hound`).
    Wav,
    /// Ogg Vorbis (decoded by `lewton`).
    OggVorbis,
}

impl Format {
    /// The format of a file's first bytes, if it is one of ours.
    pub fn sniff(bytes: &[u8]) -> Option<Format> {
        if bytes.len() >= 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WAVE" {
            Some(Format::Wav)
        } else if bytes.len() >= 4 && &bytes[0..4] == b"OggS" {
            Some(Format::OggVorbis)
        } else {
            None
        }
    }
}

impl Clip {
    /// Reads and decodes a `.wav` or `.ogg` file, resampled to `sample_rate`.
    pub fn load(path: impl AsRef<Path>, sample_rate: u32) -> Result<Clip, AudioError> {
        let path = path.as_ref();
        let bytes =
            std::fs::read(path).map_err(|e| AudioError::Io(path.display().to_string(), e))?;
        Clip::decode(&bytes, sample_rate).map_err(|e| match e {
            AudioError::Decode(why) => AudioError::Decode(format!("{}: {why}", path.display())),
            other => other,
        })
    }

    /// Decodes a WAV or Ogg Vorbis file's bytes (told apart by their header), resampled to `sample_rate`.
    pub fn decode(bytes: &[u8], sample_rate: u32) -> Result<Clip, AudioError> {
        let (channels, rate, samples) = match Format::sniff(bytes) {
            Some(Format::Wav) => decode_wav(bytes)?,
            Some(Format::OggVorbis) => decode_ogg(bytes)?,
            None => return Err(AudioError::Decode("neither RIFF WAVE nor Ogg".into())),
        };
        Ok(Clip::from_interleaved(
            channels,
            rate,
            &samples,
            sample_rate,
        ))
    }

    /// A clip from interleaved samples of any channel count at `source_rate`, resampled to
    /// `sample_rate`. More than two channels keep the first two.
    pub fn from_interleaved(
        channels: usize,
        source_rate: u32,
        samples: &[f32],
        sample_rate: u32,
    ) -> Clip {
        let channels = channels.max(1);
        let kept = channels.min(2);
        let frames = samples.len() / channels;
        let mut planar: Vec<f32> = Vec::with_capacity(frames * kept);
        for frame in 0..frames {
            for c in 0..kept {
                planar.push(samples[frame * channels + c]);
            }
        }
        let resampled = if source_rate == sample_rate || frames == 0 {
            planar
        } else {
            resample(&planar, kept, source_rate, sample_rate)
        };
        let frames = resampled.len() / kept;
        Clip(Arc::new(ClipData {
            samples: resampled.into_boxed_slice(),
            channels: kept,
            frames,
            sample_rate,
        }))
    }

    /// One or two.
    pub fn channels(&self) -> usize {
        self.0.channels
    }

    /// Frames (samples per channel).
    pub fn frames(&self) -> usize {
        self.0.frames
    }

    /// The rate the frames are at: the mixer's.
    pub fn sample_rate(&self) -> u32 {
        self.0.sample_rate
    }

    /// Length in seconds.
    pub fn duration(&self) -> f32 {
        self.0.frames as f32 / self.0.sample_rate as f32
    }

    /// The interleaved samples.
    pub fn samples(&self) -> &[f32] {
        &self.0.samples
    }
}

fn decode_wav(bytes: &[u8]) -> Result<(usize, u32, Vec<f32>), AudioError> {
    let reader =
        hound::WavReader::new(Cursor::new(bytes)).map_err(|e| AudioError::Decode(e.to_string()))?;
    let spec = reader.spec();
    let samples: Result<Vec<f32>, hound::Error> = match spec.sample_format {
        hound::SampleFormat::Float => reader.into_samples::<f32>().collect(),
        hound::SampleFormat::Int => {
            let scale = 1.0 / (1u64 << (spec.bits_per_sample - 1)) as f32;
            reader
                .into_samples::<i32>()
                .map(|s| s.map(|v| v as f32 * scale))
                .collect()
        }
    };
    let samples = samples.map_err(|e| AudioError::Decode(e.to_string()))?;
    Ok((spec.channels as usize, spec.sample_rate, samples))
}

fn decode_ogg(bytes: &[u8]) -> Result<(usize, u32, Vec<f32>), AudioError> {
    let mut reader = lewton::inside_ogg::OggStreamReader::new(Cursor::new(bytes))
        .map_err(|e| AudioError::Decode(e.to_string()))?;
    let channels = reader.ident_hdr.audio_channels as usize;
    let rate = reader.ident_hdr.audio_sample_rate;
    let mut samples = Vec::new();
    while let Some(packet) = reader
        .read_dec_packet_itl()
        .map_err(|e| AudioError::Decode(e.to_string()))?
    {
        samples.extend(packet.iter().map(|&s| s as f32 / 32768.0));
    }
    Ok((channels, rate, samples))
}

/// Resamples interleaved frames by Catmull-Rom (cubic Hermite) interpolation: smooth
/// enough for 44.1 → 48 kHz on game sounds, and done once at load.
pub(crate) fn resample(samples: &[f32], channels: usize, from: u32, to: u32) -> Vec<f32> {
    let frames = samples.len() / channels;
    let out_frames = ((frames as u64 * to as u64).div_ceil(from as u64)) as usize;
    let step = from as f64 / to as f64;
    let at = |frame: isize, c: usize| -> f32 {
        let frame = frame.clamp(0, frames as isize - 1) as usize;
        samples[frame * channels + c]
    };
    let mut out = Vec::with_capacity(out_frames * channels);
    for o in 0..out_frames {
        let pos = o as f64 * step;
        let i = pos.floor() as isize;
        let t = (pos - i as f64) as f32;
        for c in 0..channels {
            let (p0, p1, p2, p3) = (at(i - 1, c), at(i, c), at(i + 1, c), at(i + 2, c));
            let a = -0.5 * p0 + 1.5 * p1 - 1.5 * p2 + 0.5 * p3;
            let b = p0 - 2.5 * p1 + 2.0 * p2 - 0.5 * p3;
            let d = -0.5 * p0 + 0.5 * p2;
            out.push(((a * t + b) * t + d) * t + p1);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wav_bytes(channels: u16, rate: u32, samples: &[i16]) -> Vec<u8> {
        let spec = hound::WavSpec {
            channels,
            sample_rate: rate,
            bits_per_sample: 16,
            sample_format: hound::SampleFormat::Int,
        };
        let mut out = Cursor::new(Vec::new());
        let mut writer = hound::WavWriter::new(&mut out, spec).unwrap();
        for &s in samples {
            writer.write_sample(s).unwrap();
        }
        writer.finalize().unwrap();
        out.into_inner()
    }

    #[test]
    fn a_wav_decodes_to_floats() {
        let bytes = wav_bytes(1, 48_000, &[0, 16384, -16384, 32767]);
        let clip = Clip::decode(&bytes, 48_000).unwrap();
        assert_eq!(clip.channels(), 1);
        assert_eq!(clip.frames(), 4);
        assert_eq!(clip.samples()[1], 0.5);
        assert_eq!(clip.samples()[2], -0.5);
    }

    #[test]
    fn resampling_keeps_length_and_a_slow_sine() {
        let from = 44_100;
        let to = 48_000;
        let sine: Vec<f32> = (0..from)
            .map(|i| (i as f32 * 440.0 * std::f32::consts::TAU / from as f32).sin())
            .collect();
        let clip = Clip::from_interleaved(1, from, &sine, to);
        assert_eq!(clip.frames(), to as usize);
        for (i, &s) in clip.samples().iter().enumerate().skip(4).take(1000) {
            let want = (i as f32 * 440.0 * std::f32::consts::TAU / to as f32).sin();
            assert!((s - want).abs() < 1e-3, "frame {i}: {s} vs {want}");
        }
    }

    #[test]
    fn more_than_two_channels_keep_the_first_two() {
        let clip = Clip::from_interleaved(3, 48_000, &[0.1, 0.2, 0.3, 0.4, 0.5, 0.6], 48_000);
        assert_eq!(clip.channels(), 2);
        assert_eq!(clip.samples(), &[0.1, 0.2, 0.4, 0.5]);
    }

    #[test]
    fn garbage_is_an_error() {
        assert!(Clip::decode(b"not a sound at all", 48_000).is_err());
    }
}
