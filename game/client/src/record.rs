//! A run recorded frame by frame (`--record DIR`, dev only): each frame the same length of the
//! run's clock ([`now`], else the wall's), the match stepped to it first, so the frames play
//! back smooth. A playtest's `rec` / `rec off` say which are saved (`000001.png`…).

use std::sync::atomic::{AtomicU64, Ordering};
#[cfg(feature = "dev")]
use std::sync::mpsc::{sync_channel, SyncSender};
use std::sync::OnceLock;
#[cfg(feature = "dev")]
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// The run's clock when recording: from when, and how many nanoseconds of frames since.
struct Virtual {
    base: Instant,
    nanos: AtomicU64,
}

static VIRTUAL: OnceLock<Virtual> = OnceLock::new();

#[cfg(feature = "dev")]
/// From now on the run's clock is the frames' (`set` moves it), not the wall's.
pub fn virtual_clock() {
    VIRTUAL.get_or_init(|| Virtual {
        base: Instant::now(),
        nanos: AtomicU64::new(0),
    });
}

/// Whether the run's clock is the frames'.
pub fn is_virtual() -> bool {
    VIRTUAL.get().is_some()
}

/// The frames' clock put at so many seconds of the run (a frame's `Ctx::time`).
pub fn set(seconds: f64) {
    if let Some(v) = VIRTUAL.get() {
        v.nanos
            .store((seconds.max(0.0) * 1e9) as u64, Ordering::SeqCst);
    }
}

/// Now, by the run's clock: the frames' when recording, else the wall's.
pub fn now() -> Instant {
    match VIRTUAL.get() {
        Some(v) => v.base + Duration::from_nanos(v.nanos.load(Ordering::SeqCst)),
        None => Instant::now(),
    }
}

#[cfg(feature = "dev")]
/// How many frames may wait to be saved before the window waits for them.
const QUEUED: usize = 6;

#[cfg(feature = "dev")]
/// A frame's pixels, its size and the file it goes to.
type Frame = (Vec<u8>, u32, u32, std::path::PathBuf);

#[cfg(feature = "dev")]
/// The frames saved, into a folder, by a few threads.
pub struct Recorder {
    dir: std::path::PathBuf,
    /// The folder saved into now (`rec NAME`), and how many frames went in; `None` off.
    into: Option<(std::path::PathBuf, u64)>,
    /// Frames saved in all.
    count: u64,
    send: Option<SyncSender<Frame>>,
    threads: Vec<std::thread::JoinHandle<()>>,
}

#[cfg(feature = "dev")]
impl Recorder {
    /// Frames saved into `dir` (or folders in it), once a playtest's script says `rec`.
    pub fn new(dir: &str) -> Recorder {
        let (send, take) = sync_channel::<Frame>(QUEUED);
        let take = Arc::new(Mutex::new(take));
        let threads = (0..4)
            .map(|_| {
                let take = Arc::clone(&take);
                std::thread::spawn(move || loop {
                    let next = take.lock().unwrap_or_else(|e| e.into_inner()).recv();
                    let Ok((px, w, h, path)) = next else {
                        return;
                    };
                    if let Err(why) = save(&px, w, h, &path) {
                        log::error!("{}: {why}", path.display());
                    }
                })
            })
            .collect();
        Recorder {
            dir: std::path::PathBuf::from(dir),
            into: None,
            count: 0,
            send: Some(send),
            threads,
        }
    }

    /// Frames saved from now into the folder `name` of its own (its own for `""`), emptied of
    /// the frames a run before left there; `None`, no longer.
    pub fn start(&mut self, name: Option<&str>) {
        self.into = name.map(|name| {
            let dir = self.dir.join(name);
            let _ = std::fs::create_dir_all(&dir);
            for entry in std::fs::read_dir(&dir).into_iter().flatten().flatten() {
                let path = entry.path();
                if path.extension().is_some_and(|e| e == "png") {
                    let _ = std::fs::remove_file(path);
                }
            }
            (dir, 0)
        });
    }

    /// Frames are being saved.
    pub fn on(&self) -> bool {
        self.into.is_some()
    }

    /// A frame drawn while recording, handed to the threads that save it.
    pub fn take(&mut self, px: Vec<u8>, w: u32, h: u32) {
        let Some((dir, count)) = &mut self.into else {
            return;
        };
        *count += 1;
        self.count += 1;
        let path = dir.join(format!("{count:06}.png"));
        if let Some(send) = &self.send {
            let _ = send.send((px, w, h, path));
        }
    }
}

#[cfg(feature = "dev")]
impl Drop for Recorder {
    /// The frames left to save, saved before the run ends.
    fn drop(&mut self) {
        self.send = None;
        for thread in self.threads.drain(..) {
            let _ = thread.join();
        }
        log::info!("record: {} frames in {}", self.count, self.dir.display());
    }
}

#[cfg(feature = "dev")]
/// A frame saved as a PNG, its alpha dropped, quickly compressed.
fn save(px: &[u8], w: u32, h: u32, path: &std::path::Path) -> Result<(), String> {
    use image::ImageEncoder;
    let rgb: Vec<u8> = px
        .as_chunks::<4>()
        .0
        .iter()
        .flat_map(|p| [p[0], p[1], p[2]])
        .collect();
    let file = std::fs::File::create(path).map_err(|e| e.to_string())?;
    let encoder = image::codecs::png::PngEncoder::new_with_quality(
        std::io::BufWriter::new(file),
        image::codecs::png::CompressionType::Fast,
        image::codecs::png::FilterType::Sub,
    );
    encoder
        .write_image(&rgb, w, h, image::ExtendedColorType::Rgb8)
        .map_err(|e| e.to_string())
}
