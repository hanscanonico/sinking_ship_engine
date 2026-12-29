//! The mix to a browser's page: a thread keeps a ring ahead of the page's audio worklet.

use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::Arc;
use std::time::Duration;

use crate::mixer::SharedMixer;
use crate::AudioError;

/// Stereo frames, a power of two: `page/speaker.js` reads the ring as it lies here.
const FRAMES: usize = 8192;
/// Mixed at a time.
const PERIOD: usize = 256;

/// The page's own number of frames a second, which it tells before the game starts.
static RATE: AtomicU32 = AtomicU32::new(48_000);
/// Frames kept ahead of the speaker, 43 ms at 48 kHz: a worker is woken late at times.
const AHEAD: u32 = 2048;

/// What both ends share: how many frames were ever written and read, and the frames.
#[repr(C)]
struct Ring {
    written: AtomicU32,
    read: AtomicU32,
    frames: [[AtomicU32; 2]; FRAMES],
}

static RING: Ring = Ring {
    written: AtomicU32::new(0),
    read: AtomicU32::new(0),
    frames: [const { [const { AtomicU32::new(0) }; 2] }; FRAMES],
};

/// The page's speaker, the one device a browser gives.
pub(crate) struct Speaker;

/// Dropped, it stops.
pub(crate) struct Stream(Arc<AtomicBool>);

impl Drop for Stream {
    fn drop(&mut self) {
        self.0.store(true, Ordering::Relaxed);
    }
}

#[expect(clippy::unnecessary_wraps, reason = "as the sound card's")]
pub(crate) fn default_device() -> Result<Speaker, AudioError> {
    Ok(Speaker)
}

#[expect(clippy::unnecessary_wraps, reason = "as the sound card's")]
pub(crate) fn rate_of(_device: &Speaker) -> Result<u32, AudioError> {
    Ok(RATE.load(Ordering::Relaxed))
}

pub(crate) fn device_name(_device: &Speaker) -> String {
    "the page".into()
}

/// The browser moves its sound to another card by itself.
pub(crate) fn watch(_opened: Option<String>, _lost: &Arc<AtomicBool>) -> Arc<AtomicBool> {
    Arc::default()
}

mod exported {
    use super::{Ordering, FRAMES, RATE, RING};
    use wasm_bindgen::prelude::*;

    /// Where the ring lies in the game's memory; its frames are `speaker_frames` long.
    #[wasm_bindgen]
    pub fn speaker_ring(rate: u32) -> usize {
        RATE.store(rate, Ordering::Relaxed);
        &raw const RING as usize
    }

    #[wasm_bindgen]
    pub fn speaker_frames() -> usize {
        FRAMES
    }
}

/// A page that does not play yet reads nothing, and the mix stands still with it.
pub(crate) fn open(
    device: &Speaker,
    mixer: &SharedMixer,
    _lost: &Arc<AtomicBool>,
) -> Result<(Stream, String), AudioError> {
    let stop = Arc::new(AtomicBool::new(false));
    let (over, mixer) = (Arc::clone(&stop), Arc::clone(mixer));
    shoal_os::thread::spawn(move || {
        let mut mixed = [0.0f32; PERIOD * 2];
        while !over.load(Ordering::Relaxed) {
            let written = RING.written.load(Ordering::Relaxed);
            let ahead = written.wrapping_sub(RING.read.load(Ordering::Acquire));
            if ahead >= AHEAD {
                shoal_os::thread::sleep(Duration::from_millis(3));
                continue;
            }
            match mixer.try_lock() {
                Ok(mut mixer) => mixer.render(&mut mixed),
                Err(_) => mixed.fill(0.0),
            }
            for (n, frame) in mixed.as_chunks::<2>().0.iter().enumerate() {
                let at = (written as usize + n) % FRAMES;
                for (to, sample) in RING.frames[at].iter().zip(frame) {
                    to.store(sample.to_bits(), Ordering::Relaxed);
                }
            }
            let written = written.wrapping_add(PERIOD as u32);
            RING.written.store(written, Ordering::Release);
        }
    });
    let backend = format!("{} ({} Hz)", device_name(device), rate_of(device)?);
    Ok((Stream(stop), backend))
}
