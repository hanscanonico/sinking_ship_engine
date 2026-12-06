//! The countdown held while a match's sinking is still being made (Unity's `BakeHold`; the
//! Godot game's BakeHold, R20): its first number where the match's countdown shows it, in the
//! HUD's style, with a bar under it filling as the bake goes on and a line saying why — over
//! the menu's backdrop, the ship at rest. It shows only once the bake has run past
//! `GRACE_SECONDS`, so a bake that finishes sooner never flickers it up, and the match's
//! countdown takes over in the same place.
//!
//! **Client glue.** Each frame a bake runs, call `show` with the countdown's seconds, how long
//! the bake has been under way (below zero once none runs) and its progress 0…1; while
//! `Frame::shown`, draw centred on the screen, white with a soft dark shadow (offset 0, 1,
//! blur 3, black at 0.85): `number` at 96 px bold, then 8 px under it a `BAR_WIDTH` ×
//! `BAR_HEIGHT` track in `TRACK` with `filled` pixels of it in `FILL`, then 12 px under that the
//! line at 22 px — the translation of `line`, or of the menu's "working out her sinking" text.

/// How long a bake runs before the hold shows.
pub const GRACE_SECONDS: f32 = 0.3;
/// The bar's size under the number, in pixels, and its colours (sRGB, alpha last).
pub const BAR_WIDTH: f32 = 240.0;
pub const BAR_HEIGHT: f32 = 6.0;
pub const TRACK: [f32; 4] = [0.06, 0.09, 0.13, 0.6];
pub const FILL: [f32; 4] = [0.72, 0.57, 0.23, 1.0];

/// A frame of the hold.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Frame {
    pub shown: bool,
    pub number: String,
    /// How many pixels of the bar are filled.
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

    /// A frame of the hold: the countdown's first number, held at so many seconds, the bake so
    /// long under way and so far on, 0…1 — the bar never going back; up only past the grace,
    /// and down once no bake runs.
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

/// Whether a bake so long under way shows the hold: past the grace, and none below zero.
pub fn due(waited: f32) -> bool {
    waited >= GRACE_SECONDS
}

/// The countdown's first number, as the HUD shows it at its start.
pub fn number(countdown_seconds: f64) -> String {
    (countdown_seconds.ceil() as i64).max(0).to_string()
}

/// The bar's fill for a bake so far on, in pixels.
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
