//! A sound of the match, as the planners ask for it.

use glam::Vec3;

use crate::kit::{CueKind, Ground};

/// The Unity game's AudioCue.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cue {
    pub kind: CueKind,
    /// `None` for the ship and the match.
    pub seat: Option<usize>,
    pub at: Vec3,
    /// False for the listener's own body and the match's stings: those sound in the head.
    pub positional: bool,
    /// Linear, 0…1, on top of the kind's own level.
    pub gain: f32,
    pub on: Ground,
    /// A fully charged shove's whoosh and impact, and the like: lower and louder.
    pub heavy: bool,
    /// What its way to the ears left of its highs ([`crate::acoustics::arrive`]).
    pub hz: Option<f32>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Ears {
    /// Its own body sounds in the head; `None` for an observer.
    pub listener_seat: Option<usize>,
    /// The match won by it rings the bell, lost the knell.
    pub local_seat: Option<usize>,
}
