//! `--record DIR` (ADR 0121): frames saved on the run's own clock (`clock::Frames`).

use std::sync::mpsc::{sync_channel, SyncSender};
use std::sync::{Arc, Mutex};

/// Frames waiting to be saved before the window waits for them.
const QUEUED: usize = 6;

type Frame = (Vec<u8>, u32, u32, std::path::PathBuf);

pub struct Recorder {
    dir: std::path::PathBuf,
    /// The folder of `rec NAME` and its frames so far; `None` off.
    into: Option<(std::path::PathBuf, u64)>,
    count: u64,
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
            send: Some(send),
            threads,
        }
    }

    /// The folder is emptied of the frames an earlier run left there; `None` stops.
    pub fn start(&mut self, name: Option<&str>) {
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
