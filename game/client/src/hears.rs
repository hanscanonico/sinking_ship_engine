//! What the view hears of the keys, the mouse and the pad, by the screen over the match (ADR 0584).

use crate::flow::{Flow, State};
use shoal_app::{Input, KeyCode, MouseButton, PadButton};

const ARROWS: [KeyCode; 4] = [
    KeyCode::ArrowUp,
    KeyCode::ArrowDown,
    KeyCode::ArrowLeft,
    KeyCode::ArrowRight,
];

/// The timeline's ten seconds back and on, a pad's.
pub const BACK: PadButton = PadButton::LeftShoulder;
pub const ON: PadButton = PadButton::RightShoulder;
/// A replay's pace, a pad's.
pub const PACE: PadButton = PadButton::DpadUp;

/// Held over a replay, the mouse turns a ghost or a free eye.
pub const LOOKS: MouseButton = MouseButton::Right;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hears {
    All,
    /// A plate or the results stand over the match: their arrows are theirs.
    Plate,
    /// Its plate's keys are heard by the plate alone.
    Replay,
    /// The eye flies and nothing else, so the framing stays.
    Photo,
    /// A menu is up.
    Nothing,
}

impl Hears {
    pub fn of(flow: Option<&Flow>) -> Hears {
        let Some(flow) = flow else { return Hears::All };
        match flow.state() {
            State::Playing if flow.plate_up() => Hears::Plate,
            State::Playing => Hears::All,
            State::Results | State::Making { rematch: true } => Hears::Plate,
            State::Replaying => Hears::Replay,
            State::Photo => Hears::Photo,
            _ => Hears::Nothing,
        }
    }

    /// What the seat, the ghost and the switches of view are given.
    pub fn seat(self, input: &Input) -> Input {
        match self {
            Hears::All => input.clone(),
            Hears::Plate => input.without(&ARROWS, &[], &[]),
            Hears::Replay => {
                let keys = [&ARROWS[..], &[KeyCode::Space, KeyCode::Escape]].concat();
                let mice = [MouseButton::Left, LOOKS];
                let buttons = [
                    PadButton::South,
                    PadButton::East,
                    PadButton::Start,
                    PACE,
                    BACK,
                    ON,
                ];
                let mut heard = input.without(&keys, &mice, &buttons);
                // The pointer is free for the plate, which the rest was taken from.
                heard.grabbed = true;
                heard
            }
            Hears::Photo | Hears::Nothing => Input::default(),
        }
    }

    /// What the free eye is flown by.
    pub fn flight(self, input: &Input) -> Input {
        match self {
            Hears::Photo => input.clone(),
            _ => self.seat(input),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn all_held() -> Input {
        let mut input = Input::default();
        for key in [KeyCode::KeyW, KeyCode::Space, KeyCode::ArrowUp] {
            input.inject_key(key, true);
        }
        input.inject_pad(PadButton::South, true);
        input.inject_pad(PadButton::North, true);
        input.inject_pad(BACK, true);
        input
    }

    #[test]
    fn a_replays_own_keys_move_no_ghost_and_the_pads_others_are_heard() {
        let heard = Hears::Replay.seat(&all_held());
        assert!(heard.key(KeyCode::KeyW));
        assert!(!heard.key(KeyCode::Space) && !heard.key(KeyCode::ArrowUp));
        assert!(heard.grabbed && heard.pad.pressed(PadButton::North));
        assert!(!heard.pad.pressed(PadButton::South) && !heard.pad.held(BACK));
    }

    #[test]
    fn a_menu_holds_the_view_and_the_photo_mode_only_flies() {
        let input = all_held();
        for hears in [Hears::Nothing, Hears::Photo] {
            assert!(!hears.seat(&input).key(KeyCode::KeyW), "{hears:?}");
        }
        assert!(!Hears::Nothing.flight(&input).key(KeyCode::KeyW));
        assert!(Hears::Photo.flight(&input).key(KeyCode::KeyW));
        assert!(!Hears::Plate.seat(&input).key(KeyCode::ArrowUp));
        assert!(Hears::Plate.seat(&input).key(KeyCode::KeyW));
    }
}
