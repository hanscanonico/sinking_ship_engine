//! One point on a sinking's timeline. Signed, so no end or side is assumed (D7): positive trim
//! is bow down, positive heel is starboard down.
//!
//! Ported from the C# `SinkKeyframe.cs`, whole.

/// One point on a sinking's timeline. Signed, so no end or side is assumed (D7): positive trim is bow down, positive heel is starboard down.
#[derive(Clone, Debug)]
pub struct SinkKeyframe {
    /// Seconds after the scenario's start.
    pub at: f64,
    /// Metres the pivot has dropped below its level-and-unsunk height.
    pub sink: f64,
    pub trim_deg: f64,
    pub heel_deg: f64,
    /// The name of the phase that begins here, for the HUD's banner; empty carries the one before on.
    pub phase: String,
}

impl Default for SinkKeyframe {
    /// The C# field initializers; C#'s own default where there is none.
    fn default() -> Self {
        SinkKeyframe {
            at: 0.0,
            sink: 0.0,
            trim_deg: 0.0,
            heel_deg: 0.0,
            phase: String::new(),
        }
    }
}
