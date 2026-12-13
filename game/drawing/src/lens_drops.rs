//! Only the same eye coming up wets the lens: a cut to another seat or camera finds it dry.

pub const DRY_SECONDS: f32 = 2.5;

#[derive(Clone, Copy, Debug)]
pub struct LensDrops {
    /// Seconds since the eye last surfaced; `DRY_SECONDS` or more, dry.
    since: f32,
    under: bool,
    /// A change of it is a cut.
    eye: i32,
    /// A capture holds the lens at a time after surfacing, never drying.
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

/// 1 to 0: all at once, eased away to none at `DRY_SECONDS`.
pub fn wetness(seconds_since_surfacing: f32) -> f32 {
    let t = (seconds_since_surfacing / DRY_SECONDS).clamp(0.0, 1.0);
    1.0 - t * t * (3.0 - 2.0 * t)
}

impl LensDrops {
    pub fn new() -> LensDrops {
        LensDrops::default()
    }

    pub fn wet(&self) -> bool {
        self.shown() > 0.0
    }

    pub fn shown(&self) -> f32 {
        if self.under {
            0.0
        } else {
            wetness(self.since)
        }
    }

    pub fn since(&self) -> f32 {
        self.since
    }

    /// Going under dries the lens at once; a cut to another eye finds it dry either side.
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

    /// For a capture: never dries until `release`.
    pub fn hold_wet(&mut self, seconds: f32) {
        self.held = true;
        self.since = seconds;
    }

    pub fn release(&mut self) {
        self.held = false;
        self.since = DRY_SECONDS;
    }

    pub fn dry(&mut self, seconds: f32) {
        if self.held || self.under || self.since >= DRY_SECONDS {
            return;
        }

        self.since += seconds;
    }
}
