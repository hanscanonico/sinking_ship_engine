//! The settings changed at random: each read back as it was left, no key or button for two actions.

use super::tests::{flow, temp_folder};
use super::*;
use crate::pad;
use shell::keys::{Action, ACTIONS, PAD_ACTIONS};
use shell::settings_menu::{Control, Setting};
use shoal_app::{KeyCode, MouseButton};
use sim::sim_rng::SimRng;
use std::collections::BTreeSet;

fn roll(rng: &mut SimRng, count: usize) -> usize {
    rng.randi_range(0, count as i32 - 1) as usize
}

/// One the page offers, past its ends as well.
fn any_change(flow: &Flow, rng: &mut SimRng) -> SettingsInput {
    let said = |action: Action| format!("{action}");
    let controls = flow
        .settings_menu
        .controls(&flow.lang, &flow.settings, &said, &said, &said);
    match controls[roll(rng, controls.len())].clone() {
        Control::Slider {
            setting, low, high, ..
        } => {
            let share = rng.randi_range(-10, 110) as f32 / 100.0;
            SettingsInput::Slider(setting, low + (high - low) * share)
        }
        Control::Toggle { setting, on, .. } => SettingsInput::Toggle(setting, !on),
        Control::List { setting, shown, .. } => {
            SettingsInput::List(setting, roll(rng, shown.len() + 1))
        }
        Control::Key { action, .. } => SettingsInput::Listen(action),
    }
}

fn any_key(rng: &mut SimRng) -> KeyInput {
    use KeyCode as K;
    let keys = [
        K::KeyW,
        K::KeyA,
        K::KeyS,
        K::KeyD,
        K::KeyF,
        K::KeyG,
        K::KeyQ,
        K::KeyE,
        K::KeyC,
        K::KeyV,
        K::KeyB,
        K::KeyX,
        K::KeyR,
        K::Space,
        K::ShiftLeft,
        K::ArrowUp,
        K::ArrowDown,
        K::ArrowLeft,
        K::ArrowRight,
        K::Numpad5,
        K::F5,
        K::Tab,
        K::Escape,
    ];
    let mice = [MouseButton::Left, MouseButton::Right, MouseButton::Middle];
    match roll(rng, keys.len() + mice.len()) {
        at if at < keys.len() => KeyInput::Key(keys[at]),
        at => KeyInput::Mouse(mice[at - keys.len()]),
    }
}

#[test]
fn settings_changed_at_random_read_back_and_no_key_does_two_things() {
    let folder = temp_folder("settings-walked");
    let mut rng = SimRng::new(1701);
    let mut flow = flow(&folder);
    let mut changed: BTreeSet<String> = BTreeSet::new();
    for round in 0..400 {
        flow.press(Press::Menu(MenuInput::Settings));
        for _ in 0..12 {
            let press = match roll(&mut rng, 12) {
                0 | 1 => Press::Settings(SettingsInput::Page(roll(&mut rng, 6))),
                2 if round % 9 == 0 => Press::Settings(SettingsInput::Defaults),
                3 if round % 9 == 0 => Press::Settings(SettingsInput::ResetKeys),
                4 | 5 => Press::Bind(any_key(&mut rng)),
                6 | 7 => Press::BindPad(pad::BUTTONS[roll(&mut rng, pad::BUTTONS.len())]),
                _ => Press::Settings(any_change(&flow, &mut rng)),
            };
            let told = format!("{press:?}");
            if let Press::Settings(SettingsInput::Slider(setting, _)) = &press {
                changed.insert(format!("{setting:?}"));
            }
            flow.press(press);

            let mut again = flow.settings.clone();
            again.clamp();
            assert_eq!(again, flow.settings, "kept to its ranges twice: {told}");
            let mut held: Vec<(Action, KeyInput)> = Vec::new();
            for action in ACTIONS {
                let keys = flow.bindings.keys_of(action);
                assert!(!keys.is_empty(), "{action} has no key: {told}");
                for key in keys {
                    let twice = held.iter().any(|(other, taken)| {
                        *taken == key && !crate::bindings::share_a_key(action, *other)
                    });
                    assert!(!twice, "{key:?} twice: {told}");
                    held.push((action, key));
                }
            }
            let mut held = BTreeSet::new();
            for action in PAD_ACTIONS {
                let button = flow.bindings.pad.shown(action);
                let button = button.unwrap_or_else(|| panic!("{action} has no button: {told}"));
                assert!(
                    held.insert(format!("{button:?}")),
                    "{button:?} twice: {told}"
                );
            }
        }
        while matches!(flow.state(), State::Settings { .. }) {
            flow.press(Press::Settings(SettingsInput::Back));
        }
        assert_eq!(flow.state(), State::Menu);
        let read = GameSettings::read(&flow.settings_path);
        assert_eq!(read, flow.settings, "round {round}");
        let read = KeyBindings::read(&flow.bindings_path);
        assert_eq!(read, flow.bindings, "round {round}");
    }
    assert!(
        changed.contains(&format!("{:?}", Setting::Brightness)),
        "{changed:?}"
    );
    let _ = std::fs::remove_dir_all(&folder);
}
