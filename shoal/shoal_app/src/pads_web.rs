//! The pad a page tells of: how it stands at each frame, so what changed is found here.

use std::cell::RefCell;
use std::time::Duration;

use shoal_os::time::Instant;

use crate::pad::{Pad, PadButton, PadFamily};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct State {
    /// A bit a button, by the standard mapping's numbers.
    pub held: u32,
    /// x right, y down.
    pub left: (f32, f32),
    pub right: (f32, f32),
    pub sony: bool,
}

/// By the standard mapping's numbers.
const BUTTONS: [PadButton; 16] = [
    PadButton::South,
    PadButton::East,
    PadButton::West,
    PadButton::North,
    PadButton::LeftShoulder,
    PadButton::RightShoulder,
    PadButton::LeftTrigger,
    PadButton::RightTrigger,
    PadButton::Select,
    PadButton::Start,
    PadButton::LeftStick,
    PadButton::RightStick,
    PadButton::DpadUp,
    PadButton::DpadDown,
    PadButton::DpadLeft,
    PadButton::DpadRight,
];

thread_local! {
    static TOLD: RefCell<Vec<Option<State>>> = const { RefCell::new(Vec::new()) };
}

pub(crate) fn told(state: Option<State>) {
    TOLD.with_borrow_mut(|told| told.push(state));
}

#[derive(Debug, Default)]
pub(crate) struct Pads {
    was: Option<State>,
    asked: (f32, f32),
    told_at: Option<Instant>,
}

const AGAIN: Duration = Duration::from_millis(500);

impl Pads {
    pub(crate) fn none() -> Pads {
        Pads::default()
    }

    pub(crate) fn open() -> Pads {
        Pads::default()
    }

    pub(crate) fn rumble(&mut self, asked: (f32, f32)) {
        // The page's shake ends by itself after a second (`page.js`): one that goes on is asked again.
        let ending = self.told_at.is_none_or(|at| at.elapsed() >= AGAIN);
        let goes_on = asked != (0.0, 0.0) && ending;
        if self.was.is_some() && (asked != self.asked || goes_on) {
            self.asked = asked;
            self.told_at = Some(Instant::now());
            crate::page::rumble(asked.0.clamp(0.0, 1.0), asked.1.clamp(0.0, 1.0));
        }
    }

    /// What was done since the last call is dropped: pressed unseen, it presses nothing.
    pub(crate) fn skip(&mut self) {
        if let Some(last) = TOLD.take().last() {
            self.was = *last;
        }
    }

    /// Whether the pad it followed was pulled out.
    pub(crate) fn poll(&mut self, pad: &mut Pad, dt: f64) -> bool {
        let mut gone = false;
        for state in TOLD.take() {
            let Some(now) = state else {
                pad.let_go();
                gone |= self.was.take().is_some();
                continue;
            };
            let was = self.was.map_or(0, |was| was.held);
            pad.family = if now.sony {
                PadFamily::PlayStation
            } else {
                PadFamily::Xbox
            };
            for (n, button) in BUTTONS.into_iter().enumerate() {
                match (was >> n & 1, now.held >> n & 1) {
                    (0, 1) => pad.hold(button, true),
                    (1, 0) => pad.release(button),
                    _ => {}
                }
            }
            pad.push(now.left, now.right);
            self.was = Some(now);
        }
        pad.advance(dt);
        gone
    }
}
