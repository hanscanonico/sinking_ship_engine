//! The photo mode's eye (ADR 0186): free while it frames, a lens the wheel zooms.

use std::path::PathBuf;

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
