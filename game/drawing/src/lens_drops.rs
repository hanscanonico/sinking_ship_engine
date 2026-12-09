//! Drops running down the lens for a moment after the eye surfaces, drying over `DRY_SECONDS`.
//! Only the same eye coming up wets it: a cut to another seat or camera finds it dry. The
//! client runs its full-screen pass while `wet()`, with `shown()` and `since()`.

/// How many seconds after surfacing the last of the water is gone off the lens.
pub const DRY_SECONDS: f32 = 2.5;

#[derive(Clone, Copy, Debug)]
pub struct LensDrops {
    /// Seconds since the eye last came up out of the water; `DRY_SECONDS` or more, dry.
    since: f32,
    under: bool,
    /// Which eye the lens is on: a change of it is a cut.
    eye: i32,
    /// Whether a capture holds the lens at a time after surfacing, never drying.
    held: bool,
}

impl Default for LensDrops {
    fn default() -> Self {
        LensDrops {
            since: DRY_SECONDS,
            under: false,
            eye: i32::MIN,
            held: false,
        }
    }
}

/// How wet the lens is, 1 to 0, so many seconds after the eye came up: all of it at once, eased
/// away to none at `DRY_SECONDS`.
pub fn wetness(seconds_since_surfacing: f32) -> f32 {
    let t = (seconds_since_surfacing / DRY_SECONDS).clamp(0.0, 1.0);
    1.0 - t * t * (3.0 - 2.0 * t)
}

impl LensDrops {
    pub fn new() -> LensDrops {
        LensDrops::default()
    }

    /// Whether any water is drawn on the lens.
    pub fn wet(&self) -> bool {
        self.shown() > 0.0
    }

    /// How wet the lens is now, 1 to 0.
    pub fn shown(&self) -> f32 {
        if self.under {
            0.0
        } else {
            wetness(self.since)
        }
    }

    /// Seconds since the eye came up, as the pass is told.
    pub fn since(&self) -> f32 {
        self.since
    }

    /// The view from an eye, under the water or not, this frame: that eye coming up out of it
    /// wets the lens afresh; going under dries it at once; a cut to another eye finds the lens
    /// dry, whichever side it is.
    pub fn show_eye(&mut self, eye: i32, under: bool) {
        if eye != self.eye {
            self.eye = eye;
            self.under = under;
            if !self.held {
                self.since = DRY_SECONDS;
            }

            return;
        }

        if under == self.under {
            return;
        }

        self.under = under;
        if !under && !self.held {
            self.since = 0.0;
        }
    }

    /// Holds the lens as it is so many seconds after surfacing, never drying: a capture's.
    pub fn hold_wet(&mut self, seconds: f32) {
        self.held = true;
        self.since = seconds;
    }

    /// Lets the lens dry again: a capture's next shot.
    pub fn release(&mut self) {
        self.held = false;
        self.since = DRY_SECONDS;
    }

    /// Dries the lens on so many seconds.
    pub fn dry(&mut self, seconds: f32) {
        if self.held || self.under || self.since >= DRY_SECONDS {
            return;
        }

        self.since += seconds;
    }
}
