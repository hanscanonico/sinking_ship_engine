//! One scheduled event of an authored sinking — a test fixture's (D7): when it happens, how
//! long it is telegraphed, and what it does. Which side a lurch puts down and which platform
//! gives way are its own numbers, never a rule.
//!
//! Ported from the C# `SinkEvent.cs`.

/// Lurch: the heel swings out by HeelDeg and back over Duration, so every body past the grip angle slides with the deck. Collapse: every platform called Platform stops being a surface. RailingFail: the layout's railing at Railing stops holding. Plunge: the plunge begins — it marks the keyframes, it moves nothing.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Default)]
pub enum EventKind {
    #[default]
    Lurch = 0,
    Collapse = 1,
    RailingFail = 2,
    Plunge = 3,
}

impl EventKind {
    /// How many values it has (C#'s `...Count` beside an enum).
    pub const COUNT: i32 = 4;

    /// The value of a number, as C#'s cast from `int` (a loader's `ReadEnum`, a snapshot's field).
    pub fn from_i32(value: i32) -> Option<EventKind> {
        match value {
            0 => Some(EventKind::Lurch),
            1 => Some(EventKind::Collapse),
            2 => Some(EventKind::RailingFail),
            3 => Some(EventKind::Plunge),
            _ => None,
        }
    }
}

/// One scheduled event of an authored sinking — a test fixture's (D7): when it happens, how long it is telegraphed, and what it does. Which side a lurch puts down and which platform gives way are its own numbers, never a rule.
#[derive(Clone, Debug)]
pub struct SinkEvent {
    pub kind: EventKind,
    /// Seconds after the scenario's start.
    pub at: f64,
    /// Lurch, Collapse: seconds it is telegraphed before it happens. Nothing else is.
    pub warning: f64,
    /// Lurch: the heel added at the height of the swing, signed — positive puts starboard down.
    pub heel_deg: f64,
    /// Lurch: seconds the swing takes, out and back.
    pub duration: f64,
    /// Collapse: the name of the platforms that give way.
    pub platform: String,
    /// RailingFail: the railing that fails, by its index in ShipLayout.railings.
    pub railing: i32,
}

impl Default for SinkEvent {
    /// The C# field initializers; C#'s own default where there is none.
    fn default() -> Self {
        SinkEvent {
            kind: Default::default(),
            at: 0.0,
            warning: 0.0,
            heel_deg: 0.0,
            duration: 0.0,
            platform: String::new(),
            railing: 0,
        }
    }
}

impl SinkEvent {
    /// How many kinds of event there are.
    pub const KIND_COUNT: i32 = 4;

    /// Every reason this event cannot run; empty when it can.
    pub fn problems(&self) -> Vec<String> {
        let mut found = Vec::new();
        if self.at < 0.0 || self.warning < 0.0 {
            found.push("sinking: an event's time and warning must not be negative".to_string());
        }

        if self.kind == EventKind::Lurch && self.duration <= 0.0 {
            found.push("sinking: a lurch must take some time".to_string());
        }

        if self.kind == EventKind::Collapse && self.platform.is_empty() {
            found.push("sinking: a collapse must name a platform".to_string());
        }

        if self.kind == EventKind::RailingFail && self.railing < 0 {
            found.push("sinking: a railing failure must name a railing".to_string());
        }

        found
    }
}
