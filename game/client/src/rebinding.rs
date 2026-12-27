//! What the keys and the pad share: what they ask, and giving an action another input.

use shell::keys::Action;
use sim::input_frame::InputFrame;
use std::collections::BTreeMap;

/// What a seat's hands do, and their `InputFrame` bits.
pub const HANDS: [(Action, i32); 4] = [
    (Action::Shove, InputFrame::SHOVE),
    (Action::Brace, InputFrame::BRACE),
    (Action::Jump, InputFrame::JUMP),
    (Action::Grab, InputFrame::GRAB),
];

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Asked {
    /// Screen-relative, x right, y down.
    pub stick: (f64, f64),
    /// `InputFrame` bits.
    pub buttons: i32,
}

/// The player's in place of the first `like` it, then the game's that no other action was given.
pub(crate) fn answering<T: Copy + PartialEq>(
    chosen: &BTreeMap<Action, T>,
    action: Action,
    mut others: Vec<T>,
    like: impl Fn(T, T) -> bool,
) -> Vec<T> {
    let mut all = Vec::new();
    if let Some(&mine) = chosen.get(&action) {
        all.push(mine);
        if !others.is_empty() {
            others.remove(others.iter().position(|&k| like(mine, k)).unwrap_or(0));
        }
    }
    for one in others {
        let elsewhere = chosen
            .iter()
            .any(|(other, given)| *other != action && *given == one);
        if !elsewhere && !all.contains(&one) {
            all.push(one);
        }
    }
    all
}

/// The action that was shown with `input` gets the `old` one of the action now given it.
pub(crate) fn exchange<T>(
    chosen: &mut BTreeMap<Action, T>,
    (action, input): (Action, T),
    other: Option<Action>,
    old: Option<T>,
) {
    if let Some(other) = other {
        match old {
            Some(old) => chosen.insert(other, old),
            None => chosen.remove(&other),
        };
    }
    chosen.insert(action, input);
}
