//! One point on a sinking's timeline. Signed, so no end or side is assumed (D7): positive trim
//! is bow down, positive heel is starboard down.
//!
//! Ported from the C# `SinkKeyframe.cs`; bodies are `todo!()` until its work package
//! (docs/port-plan.md) fills them.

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
