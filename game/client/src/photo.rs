//! The photo mode's eye (ADR 0186): free while it frames, a lens the wheel zooms.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};

use crate::written_off::WrittenOff;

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
    writing: WrittenOff,
    /// Why the last one that could not be saved was not.
    lost: Arc<Mutex<Option<String>>>,
}

fn save(path: &Path, px: &[u8], w: u32, h: u32) -> Result<(), String> {
    let folder = path.parent().map_or(Ok(()), shoal_os::fs::create_dir_all);
    folder.map_err(|why| why.to_string())?;
    image::save_buffer(path, px, w, h, image::ExtendedColorType::Rgba8)
        .map_err(|why| why.to_string())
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
        let lost = Arc::clone(&self.lost);
        self.writing.start(move || match save(&path, &px, w, h) {
            Ok(()) => log::info!("{}: a photo of {w} by {h}", path.display()),
            Err(why) => {
                log::error!("{}: {why}", path.display());
                *lost.lock().unwrap_or_else(PoisonError::into_inner) = Some(why);
            }
        });
    }

    /// Once for a photo that could not be saved: why.
    pub fn lost(&self) -> Option<String> {
        let mut lost = self.lost.lock().unwrap_or_else(PoisonError::into_inner);
        lost.take()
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
    fn a_photo_that_could_not_be_saved_says_why_once() {
        let dir = std::env::temp_dir().join(format!("lod_photo_lost_{}", std::process::id()));
        std::fs::write(&dir, b"a file where its folder is to be").expect("written");
        let mut photo = Photo::default();
        photo.write(dir.join("a.png"), vec![0; 4], 1, 1);
        photo.writing.join();
        assert!(photo.lost().is_some());
        assert_eq!(photo.lost(), None);
        let _ = std::fs::remove_file(dir);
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
