//! The player's files broken at random: every screen still opens on what is left of them.

use super::*;
use crate::bindings::KeyBindings;
use crate::flow::tests::{flow, keep_a_replay, temp_folder};
use crate::flow::{Effect, ReplayPress};
use crate::match_start::made_here;
use serde_json::{json, Value};
use shell::logbook::Logbook;
use shell::main_menu::MenuInput;
use shell::online_menu::OnlineInput;
use shell::replays::ReplaysChoice;
use shell::settings_menu::{SettingsInput, PAGE_TITLES};
use shell::GameSettings;
use sim::replay_file::ReplayFile;
use sim::sim_rng::SimRng;

fn roll(rng: &mut SimRng, count: usize) -> usize {
    rng.randi_range(0, count as i32 - 1) as usize
}

/// Up to three bits flipped, bytes lost, ends cut off or numbers written over.
fn broken(whole: &[u8], rng: &mut SimRng) -> Vec<u8> {
    let mut bytes = whole.to_vec();
    for _ in 0..=roll(rng, 3) {
        // Half of them in the head, where the counts and the lengths are.
        let reach = [bytes.len(), bytes.len().min(400)][roll(rng, 2)];
        let at = roll(rng, reach);
        match roll(rng, 5) {
            0 => bytes[at] ^= 1 << roll(rng, 8),
            1 => bytes.truncate(at.max(1)),
            2 if bytes.len() > 1 => {
                bytes.remove(at);
            }
            _ => {
                let odd = [0, 1, -1, 7, 1 << 30, i32::MAX, i32::MIN];
                let number = odd[roll(rng, odd.len())].to_le_bytes();
                for (byte, put) in bytes[at..].iter_mut().zip(number) {
                    *byte = put;
                }
            }
        }
    }
    bytes
}

fn odd_value(rng: &mut SimRng) -> Value {
    let values = [
        json!(null),
        json!(true),
        json!(-1),
        json!(0),
        json!(0.5),
        json!(1e300),
        json!(-1e300),
        json!(i32::MAX),
        json!(u32::MAX),
        json!(u64::MAX),
        json!(i64::MIN),
        json!(""),
        json!("no such thing \u{1f6a2}\n"),
        json!("a".repeat(3000)),
        json!([1, "two"]),
        json!({"matches": u32::MAX, "wins": u64::MAX}),
    ];
    values[roll(rng, values.len())].clone()
}

/// A quarter of its values, however deep, given others.
fn made_odd(value: &mut Value, rng: &mut SimRng) {
    let Value::Object(map) = value else {
        return;
    };
    for inner in map.values_mut() {
        if roll(rng, 4) == 0 {
            *inner = odd_value(rng);
        } else {
            made_odd(inner, rng);
        }
    }
}

fn draw(overlay: &mut Overlay, flow: &Flow) {
    let view = View {
        flow: Some(flow),
        shown: None,
        heard: &Heard::default(),
        fps: None,
        finder: None,
        debug_view: shoal_render::DebugView::Off,
        captions: &[],
        report: None,
        film: None,
    };
    overlay.build([1600, 900], &view);
}

#[test]
fn a_replay_broken_anywhere_is_listed_and_watched_or_refused() {
    let folder = temp_folder("replays-broken");
    let mut flow = flow(&folder);
    let whole = keep_a_replay(&flow, "7").to_bytes();
    let path = flow.replay_store().list().remove(0);
    let mut overlay = Overlay::new();
    let mut rng = SimRng::new(11);
    let (mut read, mut watched) = (0, 0);
    for _ in 0..2000 {
        let bytes = broken(&whole, &mut rng);
        if ReplayFile::from_bytes(&bytes, "").is_none() {
            continue;
        }
        read += 1;
        std::fs::write(&path, &bytes).expect("written");
        flow.press(Press::Menu(MenuInput::Replays));
        draw(&mut overlay, &flow);
        assert_eq!(flow.replays().rows.len(), 1);
        for effect in flow.press(Press::Replays(ReplaysChoice::Watch(0))) {
            let Effect::StartMatch(order) = effect else {
                continue;
            };
            watched += 1;
            let mut game = made_here(order).game;
            flow.made(Ok(()));
            assert_eq!(flow.state(), State::Replaying);
            for _ in 0..40 {
                game.step();
            }
            draw(&mut overlay, &flow);
            flow.press(Press::Replay(ReplayPress::Leave));
        }
        flow.press(Press::Replays(ReplaysChoice::Back));
        assert_eq!(flow.state(), State::Menu);
    }
    assert!(read > 50 && watched > 10, "read {read}, watched {watched}");
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn settings_keys_and_a_logbook_of_odd_values_open_every_page() {
    let folder = temp_folder("settings-broken");
    std::fs::create_dir_all(&folder).expect("a folder");
    let mut overlay = Overlay::new();
    let mut rng = SimRng::new(12);
    let whole = serde_json::from_str::<Value>(&GameSettings::default().to_json()).expect("json");
    let bound = json!({"jump": {"key": "KeyJ"}, "shove": {"mouse": "Right"},
        "pause": {"key": "KeyP"}, "pad": {"jump": "West", "brace": "East"}});
    let path = KeyBindings::path_in(&folder);
    std::fs::write(&path, bound.to_string()).expect("written");
    let read = KeyBindings::read(&path).to_json();
    assert_eq!(serde_json::from_str::<Value>(&read).expect("json"), bound);
    for _ in 0..150 {
        let mut settings = whole.clone();
        let mut keys = bound.clone();
        let mut logbook = json!({"matches": 12, "wins": 3, "podiums": 5, "run": 2, "bestRun": 2,
            "dryTicks": 9000, "longestDryTicks": 4000, "dailyDay": 20000, "dailyDays": 2,
            "dailyRun": 2, "dailyPlace": 1, "dailyDryTicks": 30, "honours": ["dry_feet"],
            "ships": {"tug": {"matches": 3, "wins": 1, "bestPlace": 1, "longestDryTicks": 90}}});
        for (path, value) in [
            (GameSettings::path_in(&folder), &mut settings),
            (KeyBindings::path_in(&folder), &mut keys),
            (Logbook::path_in(&folder), &mut logbook),
        ] {
            made_odd(value, &mut rng);
            std::fs::write(path, value.to_string()).expect("written");
        }
        // Shown by a failed test alone.
        println!("{settings}\n{keys}\n{logbook}\n");
        let mut flow = flow(&folder);
        draw(&mut overlay, &flow);
        flow.press(Press::Menu(MenuInput::Logbook));
        draw(&mut overlay, &flow);
        flow.press(Press::CreditsBack);
        flow.press(Press::Menu(MenuInput::Online));
        draw(&mut overlay, &flow);
        flow.press(Press::Online(OnlineInput::Back));
        flow.press(Press::Menu(MenuInput::Settings));
        for page in 0..PAGE_TITLES.len() {
            flow.press(Press::Settings(SettingsInput::Page(page)));
            draw(&mut overlay, &flow);
        }
        flow.press(Press::Settings(SettingsInput::Back));
        assert_eq!(flow.state(), State::Menu);
    }
    let _ = std::fs::remove_dir_all(&folder);
}
