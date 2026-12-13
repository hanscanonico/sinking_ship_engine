//! One scheduled event of an authored sinking, a test fixture's.

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Default)]
pub enum EventKind {
    #[default]
    Lurch = 0,
    Collapse = 1,
    RailingFail = 2,
    /// Marks the keyframes only.
    Plunge = 3,
}

impl EventKind {
    pub const COUNT: i32 = 4;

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

#[derive(Clone, Debug)]
pub struct SinkEvent {
    pub kind: EventKind,
    /// Seconds after the scenario's start.
    pub at: f64,
    /// Lurch, Collapse: seconds telegraphed before it happens.
    pub warning: f64,
    /// Lurch: added at the height of the swing; positive puts starboard down.
    pub heel_deg: f64,
    /// Lurch: seconds out and back.
    pub duration: f64,
    /// Collapse: the name of the platforms that give way.
    pub platform: String,
    /// RailingFail: index in ShipLayout.railings.
    pub railing: i32,
}

impl Default for SinkEvent {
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
    pub const KIND_COUNT: i32 = 4;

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
