//! `--record DIR` (ADR 0121): frames, and their sound, on the run's own clock (`clock::Frames`).

use std::sync::mpsc::{sync_channel, SyncSender};
use std::sync::{Arc, Mutex};

/// Frames waiting to be saved before the window waits for them.
const QUEUED: usize = 6;

pub const TAPE_RATE: u32 = 48_000;

struct Tape {
    mixer: shoal_audio::Mixer,
    /// Of the frame just drawn, left and right.
    frame: Vec<f32>,
    kept: Vec<i16>,
}

/// Stereo, 16-bit.
fn wav(samples: &[i16]) -> Vec<u8> {
    let bytes = u32::try_from(samples.len() * 2).unwrap_or(u32::MAX);
    let mut out = Vec::with_capacity(samples.len() * 2 + 44);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(bytes + 36).to_le_bytes());
    out.extend_from_slice(b"WAVEfmt ");
    for word in [16, 1 | 2 << 16, TAPE_RATE, TAPE_RATE * 4, 4 | 16 << 16] {
        out.extend_from_slice(&word.to_le_bytes());
    }
    out.extend_from_slice(b"data");
    out.extend_from_slice(&bytes.to_le_bytes());
    out.extend(samples.iter().flat_map(|s| s.to_le_bytes()));
    out
}

type Frame = (Vec<u8>, u32, u32, std::path::PathBuf);

pub struct Recorder {
    dir: std::path::PathBuf,
    /// The folder of `rec NAME` and its frames so far; `None` off.
    into: Option<(std::path::PathBuf, u64)>,
    count: u64,
    tape: Option<Tape>,
    send: Option<SyncSender<Frame>>,
    threads: Vec<std::thread::JoinHandle<()>>,
}

impl Recorder {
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
            tape: None,
            send: Some(send),
            threads,
        }
    }

    pub fn hear(&mut self, mixer: shoal_audio::Mixer) {
        self.tape = Some(Tape {
            mixer,
            frame: Vec::new(),
            kept: Vec::new(),
        });
    }

    /// Mixed whether it is kept or not: what sounds on goes on.
    pub fn listen(&mut self, seconds: f64, kept: bool) {
        let on = self.on() && kept;
        if let Some(tape) = &mut self.tape {
            let samples = (seconds * f64::from(TAPE_RATE)).round() as usize * 2;
            tape.frame.resize(samples, 0.0);
            tape.mixer.render(&mut tape.frame);
            if on {
                let whole = |s: &f32| (s.clamp(-1.0, 1.0) * f32::from(i16::MAX)) as i16;
                tape.kept.extend(tape.frame.iter().map(whole));
            }
        }
    }

    /// Beside the frames it goes with, as `sound.wav`.
    fn save_tape(&mut self) {
        let (Some((dir, _)), Some(tape)) = (&self.into, &mut self.tape) else {
            return;
        };
        let path = dir.join("sound.wav");
        if let Err(why) = std::fs::write(&path, wav(&std::mem::take(&mut tape.kept))) {
            log::error!("{}: {why}", path.display());
        }
    }

    /// The folder is emptied of the frames an earlier run left there; `None` stops.
    pub fn start(&mut self, name: Option<&str>) {
        self.save_tape();
        self.into = name.map(|name| {
            let dir = self.dir.join(name);
            let _ = std::fs::create_dir_all(&dir);
            for entry in std::fs::read_dir(&dir).into_iter().flatten().flatten() {
                let path = entry.path();
                if path.extension().is_some_and(|e| e == "png" || e == "jpg") {
                    let _ = std::fs::remove_file(path);
                }
            }
            (dir, 0)
        });
    }

    pub fn on(&self) -> bool {
        self.into.is_some()
    }

    pub fn take(&mut self, px: Vec<u8>, w: u32, h: u32) {
        let Some((dir, count)) = &mut self.into else {
            return;
        };
        *count += 1;
        self.count += 1;
        let path = dir.join(format!("{count:06}.jpg"));
        if let Some(send) = &self.send {
            let _ = send.send((px, w, h, path));
        }
    }
}

impl Drop for Recorder {
    fn drop(&mut self) {
        self.save_tape();
        self.send = None;
        for thread in self.threads.drain(..) {
            let _ = thread.join();
        }
        log::info!("record: {} frames in {}", self.count, self.dir.display());
    }
}

fn save(px: &[u8], w: u32, h: u32, path: &std::path::Path) -> Result<(), String> {
    use image::ImageEncoder;
    let rgb: Vec<u8> = px
        .as_chunks::<4>()
        .0
        .iter()
        .flat_map(|p| [p[0], p[1], p[2]])
        .collect();
    let file = std::fs::File::create(path).map_err(|e| e.to_string())?;
    // JPEG at 95: a tenth of a PNG's size, and no loss the film's own encoding keeps.
    let encoder =
        image::codecs::jpeg::JpegEncoder::new_with_quality(std::io::BufWriter::new(file), 95);
    encoder
        .write_image(&rgb, w, h, image::ExtendedColorType::Rgb8)
        .map_err(|e| e.to_string())
}
