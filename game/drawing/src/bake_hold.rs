//! The countdown held while a match's sinking bakes; past a grace, so a quick bake never shows it.

pub const GRACE_SECONDS: f32 = 0.3;
/// Pixels, and sRGB colours with alpha last.
pub const BAR_WIDTH: f32 = 240.0;
pub const BAR_HEIGHT: f32 = 6.0;
pub const TRACK: [f32; 4] = [0.06, 0.09, 0.13, 0.6];
pub const FILL: [f32; 4] = [0.72, 0.57, 0.23, 1.0];

#[derive(Clone, Debug, PartialEq, Default)]
pub struct Frame {
    pub shown: bool,
    pub number: String,
    /// Pixels.
    pub filled: f32,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct BakeHold {
    filled: f32,
}

impl BakeHold {
    pub fn new() -> BakeHold {
        BakeHold::default()
    }

    /// `progress` 0…1; the bar never goes back, and a negative `waited` means no bake runs.
    pub fn show(&mut self, countdown_seconds: f64, waited: f32, progress: f64) -> Frame {
        if !due(waited) {
            self.filled = 0.0;
            return Frame::default();
        }

        self.filled = self.filled.max(filled(progress));
        Frame {
            shown: true,
            number: number(countdown_seconds),
            filled: self.filled,
        }
    }
}

pub fn due(waited: f32) -> bool {
    waited >= GRACE_SECONDS
}

pub fn number(countdown_seconds: f64) -> String {
    (countdown_seconds.ceil() as i64).max(0).to_string()
}

pub fn filled(progress: f64) -> f32 {
    BAR_WIDTH * progress.clamp(0.0, 1.0) as f32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_shows_past_its_grace_and_its_bar_never_goes_back() {
        let mut hold = BakeHold::new();
        assert!(
            !hold.show(5.0, 0.1, 0.5).shown,
            "a quick bake never flickers it up"
        );
        let frame = hold.show(4.2, 0.5, 0.5);
        assert!(frame.shown);
        assert_eq!(frame.number, "5");
        assert_eq!(frame.filled, BAR_WIDTH * 0.5);
        assert_eq!(
            hold.show(4.2, 0.6, 0.25).filled,
            BAR_WIDTH * 0.5,
            "never going back"
        );
        assert!(!hold.show(4.2, -1.0, 1.0).shown, "down once no bake runs");
        assert_eq!(number(-3.0), "0");
    }
}
