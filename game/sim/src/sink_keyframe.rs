/// Signed, so no end or side is assumed: positive trim is bow down, positive heel starboard down.
#[derive(Clone, Debug)]
pub struct SinkKeyframe {
    /// Seconds after the scenario's start.
    pub at: f64,
    /// Metres the pivot has dropped below its level-and-unsunk height.
    pub sink: f64,
    pub trim_deg: f64,
    pub heel_deg: f64,
    /// The phase beginning here, for the HUD's banner; empty carries the one before on.
    pub phase: String,
}

impl Default for SinkKeyframe {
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
