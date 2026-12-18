//! The photo mode's eye (ADR 0186): free while it frames, a lens the wheel zooms.

use std::path::{Path, PathBuf};
use std::thread::JoinHandle;

/// Radians, top to bottom: a long lens to a wide one.
const LENS: (f32, f32) = (0.14, 1.75);
/// Of the lens a line of the wheel takes off or adds.
const STEP: f32 = 0.08;

#[derive(Default)]
pub struct Photo {
    /// Where the next frame is saved, nothing drawn over it.
    pub asked: Option<PathBuf>,
    /// While framing: whether the eye flew free before, and the lens now.
    framing: Option<(bool, f32)>,
    /// Photos being packed and written off the frame: a large one takes it a second.
    writing: Vec<JoinHandle<()>>,
}

impl Drop for Photo {
    fn drop(&mut self) {
        for writing in self.writing.drain(..) {
            let _ = writing.join();
        }
    }
}

fn save(path: &Path, px: &[u8], w: u32, h: u32) {
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    match image::save_buffer(path, px, w, h, image::ExtendedColorType::Rgba8) {
        Ok(()) => log::info!("{}: a photo of {w} by {h}", path.display()),
        Err(e) => log::error!("{}: {e}", path.display()),
    }
}

impl Photo {
    /// As the framing starts or ends: whether the eye flies free from now.
    pub fn turned(&mut self, framing: bool, free: bool, fov_y: f32) -> Option<bool> {
        match (framing, self.framing) {
            (true, None) => {
                self.framing = Some((free, fov_y));
                Some(true)
            }
            (false, Some((was_free, _))) => {
                self.framing = None;
                Some(was_free)
            }
            _ => None,
        }
    }

    /// `lines` of the wheel, up positive: up closes in.
    pub fn zoom(&mut self, lines: f32) {
        if let Some((_, lens)) = &mut self.framing {
            *lens = (*lens * (1.0 - STEP * lines).max(0.2)).clamp(LENS.0, LENS.1);
        }
    }

    /// RGBA8 `px` of `w` by `h` saved at `path`, without holding the frame.
    pub fn write(&mut self, path: PathBuf, px: Vec<u8>, w: u32, h: u32) {
        self.writing.retain(|writing| !writing.is_finished());
        let writing = std::thread::spawn(move || save(&path, &px, w, h));
        self.writing.push(writing);
    }

    pub fn lens(&self) -> Option<f32> {
        self.framing.map(|(_, lens)| lens)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn framing_frees_the_eye_and_gives_it_back_as_it_was() {
        let mut photo = Photo::default();
        assert_eq!(photo.lens(), None);
        assert_eq!(photo.turned(true, false, 1.0), Some(true));
        assert_eq!(photo.turned(true, true, 1.0), None);
        assert_eq!(photo.lens(), Some(1.0));
        assert_eq!(photo.turned(false, true, 1.0), Some(false));
        assert_eq!(photo.lens(), None);
        assert_eq!(photo.turned(false, false, 1.0), None);
        // An eye already free (a seat out, a match watched) stays free after.
        assert_eq!(photo.turned(true, true, 1.0), Some(true));
        assert_eq!(photo.turned(false, true, 1.0), Some(true));
    }

    #[test]
    fn a_photo_is_whole_on_disk_once_the_game_lets_go_of_it() {
        let dir = std::env::temp_dir().join(format!("lod_photo_{}", std::process::id()));
        let path = dir.join("deep").join("a.png");
        let mut photo = Photo::default();
        let px: Vec<u8> = (0..64 * 48 * 4).map(|i| (i % 251) as u8).collect();
        photo.write(path.clone(), px.clone(), 64, 48);
        drop(photo);
        let read = image::open(&path).expect("the photo").into_rgba8();
        assert_eq!((read.width(), read.height()), (64, 48));
        assert_eq!(read.into_raw(), px);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn the_wheel_zooms_within_the_lens() {
        let mut photo = Photo::default();
        photo.zoom(3.0);
        assert_eq!(photo.lens(), None);
        photo.turned(true, false, 1.0);
        photo.zoom(1.0);
        assert!((photo.lens().unwrap() - 0.92).abs() < 1e-6);
        for _ in 0..40 {
            photo.zoom(1.0);
        }
        assert_eq!(photo.lens(), Some(LENS.0));
        for _ in 0..40 {
            photo.zoom(-1.0);
        }
        assert_eq!(photo.lens(), Some(LENS.1));
    }
}
