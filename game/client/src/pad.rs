//! What a pad's buttons do, the same for every player, and what the hints call them.

use shell::{KeyWords, Language};
use shoal_app::{PadButton, PadFamily};

use crate::bindings::Asked;

/// The first is the one the hints name.
pub fn buttons_of(action: &str) -> &'static [PadButton] {
    match action {
        "jump" => &[PadButton::South],
        // The triggers first: pressed with both thumbs on the sticks.
        "shove" => &[PadButton::RightTrigger, PadButton::West],
        "brace" => &[PadButton::LeftTrigger, PadButton::RightShoulder],
        "grab" => &[PadButton::LeftShoulder],
        "pause" | "restart" => &[PadButton::Start],
        "back" => &[PadButton::East],
        "replay_pause" => &[PadButton::South],
        "spectate_previous" => &[PadButton::DpadLeft],
        "spectate_next" => &[PadButton::DpadRight],
        "spectate_free" => &[PadButton::North],
        "spectate_follow" => &[PadButton::RightStick],
        "spectate_ghost" => &[PadButton::LeftStick],
        _ => &[],
    }
}

pub fn held(pad: &shoal_app::Pad, action: &str) -> bool {
    buttons_of(action).iter().any(|b| pad.held(*b))
}

pub fn pressed(pad: &shoal_app::Pad, action: &str) -> bool {
    buttons_of(action).iter().any(|b| pad.pressed(*b))
}

/// The pad's hands over the keys'; together they reach no farther than one.
pub fn join(asked: Asked, pad: &shoal_app::Pad) -> Asked {
    let (x, y) = pad.left();
    let (x, y) = (asked.stick.0 + x, asked.stick.1 + y);
    let long = x.hypot(y).max(1.0);
    let mut buttons = asked.buttons;
    for (action, bit) in crate::bindings::HANDS {
        if held(pad, action) {
            buttons |= bit;
        }
    }
    Asked {
        stick: (x / long, y / long),
        buttons,
    }
}

pub fn words(lang: &Language, family: PadFamily) -> KeyWords {
    let mut words = KeyWords::new(true);
    let stick = lang.t("Left stick");
    for way in ["move_up", "move_down", "move_left", "move_right"] {
        words.set(way, &stick, &stick);
    }
    for action in shell::keys::ACTIONS
        .into_iter()
        .chain(["restart", "back", "replay_pause"])
    {
        let named: Vec<String> = buttons_of(action)
            .iter()
            .map(|b| word_of(*b, lang, family))
            .collect();
        if let Some(first) = named.first() {
            words.set(action, first, &named.join(" / "));
        }
    }
    words
}

pub fn word_of(button: PadButton, lang: &Language, family: PadFamily) -> String {
    let sony = family == PadFamily::PlayStation;
    let named = |xbox: &'static str, shape: &'static str| if sony { shape } else { xbox };
    let word = match button {
        PadButton::South => named("A", "Cross"),
        PadButton::East => named("B", "Circle"),
        PadButton::West => named("X", "Square"),
        PadButton::North => named("Y", "Triangle"),
        PadButton::LeftShoulder => named("LB", "L1"),
        PadButton::RightShoulder => named("RB", "R1"),
        PadButton::LeftTrigger => named("LT", "L2"),
        PadButton::RightTrigger => named("RT", "R2"),
        PadButton::Select => named("Back", "Share"),
        PadButton::Start => named("Start", "Options"),
        PadButton::LeftStick => "L3",
        PadButton::RightStick => "R3",
        PadButton::DpadUp => "d-pad up",
        PadButton::DpadDown => "d-pad down",
        PadButton::DpadLeft => "d-pad left",
        PadButton::DpadRight => "d-pad right",
    };
    lang.t_in(word, "pad")
}

#[cfg(test)]
mod tests {
    use super::*;
    use shoal_app::Pad;
    use sim::input_frame::InputFrame;

    #[test]
    fn the_hints_name_the_pad_in_hand() {
        let lang = Language::english();
        let seats = shell::Seats::offline();
        let keys = words(&lang, PadFamily::Xbox);
        let said = shell::Words::new(&lang, &keys, &seats);
        assert_eq!(
            said.controls(),
            "Left stick move  ·  A jump  ·  RT / X shove  ·  LT / RB brace  ·  LB grab  ·  Start pause"
        );
        assert_eq!(said.results_hint(), "Start — play again");
        assert_eq!(
            words(&lang, PadFamily::PlayStation).both("shove"),
            "R2 / Square"
        );
    }

    #[test]
    fn every_action_has_a_button_and_no_two_of_the_hands_share_one() {
        for action in shell::keys::ACTIONS {
            assert!(
                action.starts_with("move_") || !buttons_of(action).is_empty(),
                "{action}"
            );
        }
        let mut seen = Vec::new();
        for (action, _) in crate::bindings::HANDS {
            for button in buttons_of(action) {
                assert!(!seen.contains(button), "{button:?} twice");
                seen.push(*button);
            }
        }
    }

    #[test]
    fn the_stick_walks_as_far_as_it_is_pushed_and_never_past_one() {
        let mut pad = Pad::default();
        pad.push((0.0, -0.6), (0.0, 0.0));
        let half = join(Asked::default(), &pad);
        assert!((half.stick.1 + 0.5).abs() < 1e-6, "{half:?}");
        let keys = Asked {
            stick: (1.0, -1.0),
            buttons: InputFrame::BRACE,
        };
        pad.hold(PadButton::RightTrigger, true);
        let both = join(keys, &pad);
        assert!(both.stick.0.hypot(both.stick.1) <= 1.0 + 1e-9);
        assert_eq!(both.buttons, InputFrame::BRACE | InputFrame::SHOVE);
    }
}
