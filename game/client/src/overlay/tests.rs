use super::heard::PadHeard;
use super::*;
use crate::bindings::KeyInput;
use crate::flow::{Effect, ReplayPress, Setup};
use crate::hears;
use crate::match_order::Control;
use shell::keys::Action;
use shell::main_menu::MenuInput;
use shell::pause_menu::PauseChoice;
use shoal_app::{KeyCode, PadButton};
use shoal_ui::Nav;
use std::path::PathBuf;

const SIZE: [u32; 2] = [1600, 900];

pub(super) fn flow(test: &str) -> (Flow, PathBuf) {
    flow_seeded(test, 3)
}

fn flow_seeded(test: &str, seed: u64) -> (Flow, PathBuf) {
    let folder = std::env::temp_dir().join(format!(
        "last_one_dry-overlay-{test}-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&folder);
    let flow = Flow::new(Setup {
        data_root: PathBuf::from(bots::data_root()),
        settings_folder: folder.clone(),
        photos: crate::flow::photos_folder(&folder),
        credits: crate::flow::credits_register(),
        seed,
        system_language: String::new(),
    })
    .expect("the flow");
    (flow, folder)
}

pub(super) fn build(overlay: &mut Overlay, flow: &Flow, heard: &Heard) -> (DrawList, Vec<Press>) {
    overlay.build(
        SIZE,
        &View {
            flow: Some(flow),
            shown: None,
            heard,
            fps: Some(60.0),
            finder: None,
            debug_view: DebugView::Off,
            captions: &[],
            report: None,
            film: None,
        },
    )
}

#[cfg(feature = "dev")]
#[test]
fn the_menus_ask_for_their_sounds() {
    let (mut flow, folder) = flow("sounds");
    let mut overlay = Overlay::new();
    let quiet = Heard::default();
    build(&mut overlay, &flow, &quiet);
    assert!(overlay.sounds.is_empty(), "opening on Play is no tick");
    let down = Heard {
        nav: Nav {
            down: true,
            ..Nav::default()
        },
        ..Heard::default()
    };
    build(&mut overlay, &flow, &down);
    assert_eq!(overlay.sounds, [UiEvent::Selected]);
    build(&mut overlay, &flow, &quiet);
    assert!(overlay.sounds.is_empty(), "once");
    let labels = overlay.labels();
    let (_, at, _) = labels
        .iter()
        .find(|(word, _, pressable)| word == "Settings" && *pressable)
        .expect("Settings on the menu");
    let over = Heard {
        mouse: Some((at.0 * SIZE[0] as f64, at.1 * SIZE[1] as f64)),
        ..Heard::default()
    };
    build(&mut overlay, &flow, &over);
    assert_eq!(overlay.sounds, [UiEvent::Selected], "pointed at");
    let up = Heard {
        mouse_down: true,
        ..over.clone()
    };
    build(&mut overlay, &flow, &up);
    let (_, presses) = build(&mut overlay, &flow, &over);
    assert_eq!(presses, [Press::Menu(MenuInput::Settings)]);
    assert_eq!(overlay.sounds, [UiEvent::Pressed]);
    for press in presses {
        flow.press(press);
    }
    let _ = std::fs::remove_dir_all(folder);
}

#[test]
fn a_touchpads_tap_presses_a_button_of_the_menus() {
    let (flow, folder) = flow("tap");
    let mut overlay = Overlay::new();
    build(&mut overlay, &flow, &Heard::default());
    build(&mut overlay, &flow, &Heard::default());
    let labels = overlay.ctx.labels();
    let settings = labels.iter().find(|label| label.text == "Settings");
    let at = settings.expect("Settings on the menu").rect.center();
    let scale = f64::from(ui_look::sized(SIZE, flow.settings().interface_size));
    let at = (f64::from(at.x) * scale, f64::from(at.y) * scale);
    let mut input = shoal_app::Input::default();
    input.inject_tap(at, shoal_app::MouseButton::Left);
    assert!(!input.mouse(shoal_app::MouseButton::Left), "let go already");
    let (_, down) = build(&mut overlay, &flow, &Heard::of(&input));
    let mut over = shoal_app::Input::default();
    over.inject_mouse(at, None);
    let (_, up) = build(&mut overlay, &flow, &Heard::of(&over));
    assert_eq!((down, up), (vec![], vec![Press::Menu(MenuInput::Settings)]));
    let _ = std::fs::remove_dir_all(folder);
}

#[test]
fn every_caption_is_translated_and_says_what_is_over_or_under() {
    let root = std::path::PathBuf::from(bots::data_root());
    let told: Vec<&str> = sound::CueKind::ALL
        .iter()
        .filter_map(|kind| sound::captions::words(*kind))
        .chain(["Sound captions", "%s · above", "%s · below"])
        .collect();
    for code in ["fr", "es", "de", "it"] {
        let lang = shell::Language::load(code, &root);
        for words in &told {
            assert_ne!(lang.t(words), *words, "{code}: {words}");
        }
    }
    let caption = |side| Caption {
        words: "Glass breaks",
        side,
        shows: 1.0,
    };
    let english = shell::Language::english();
    let said = captioned(
        &english,
        &[caption(Side::Above), caption(Side::Around(1.0))],
    );
    assert_eq!(said[0].0, "Glass breaks · above");
    assert_eq!(
        said[1],
        ("Glass breaks".to_string(), Side::Around(1.0), 1.0)
    );
}

#[test]
fn any_key_or_button_skips_the_intro_but_the_systems_and_the_f_keys() {
    let key = |code| Heard {
        pressed: vec![KeyInput::Key(code)],
        ..Heard::default()
    };
    assert!(!Heard::default().skips());
    for code in [KeyCode::F3, KeyCode::F8, KeyCode::SuperLeft] {
        assert!(!key(code).skips(), "{code:?}");
    }
    assert!(key(KeyCode::KeyA).skips());
    let mouse = Heard {
        pressed: vec![KeyInput::Mouse(shoal_app::MouseButton::Left)],
        ..Heard::default()
    };
    assert!(mouse.skips());
    let escape = Heard {
        escape: true,
        ..Heard::default()
    };
    assert!(escape.skips());
    let pad = Heard {
        pad: PadHeard {
            button: Some(PadButton::West),
            ..PadHeard::default()
        },
        ..Heard::default()
    };
    assert!(pad.skips());
}

#[test]
fn the_photo_modes_words_are_translated() {
    let root = std::path::PathBuf::from(bots::data_root());
    for code in ["fr", "es", "de", "it"] {
        let lang = shell::Language::load(code, &root);
        let lost = "The picture could not be saved: %s";
        for words in ["Photo mode", PHOTO_KEYS, "Saved to %s", lost] {
            assert_ne!(lang.t(words), words, "{code}: {words}");
        }
    }
}

#[test]
fn each_screen_is_drawn_and_heard_on_the_cpu() {
    let (mut flow, folder) = flow("screens");
    let mut overlay = Overlay::new();
    let quiet = Heard::default();
    let enter = Heard {
        nav: Nav {
            activate: true,
            ..Nav::default()
        },
        ..Heard::default()
    };
    let escape = Heard {
        nav: Nav {
            back: true,
            ..Nav::default()
        },
        escape: true,
        ..Heard::default()
    };

    // The menu opens with Play focused: Enter plays.
    let (list, presses) = build(&mut overlay, &flow, &quiet);
    assert!(!list.vertices.is_empty(), "the menu is drawn");
    assert!(presses.is_empty());
    let (_, presses) = build(&mut overlay, &flow, &enter);
    assert_eq!(presses, [Press::Menu(MenuInput::Play)]);
    for press in presses {
        flow.press(press);
    }
    assert_eq!(flow.state(), State::Making { rematch: false });
    let (list, _) = build(&mut overlay, &flow, &quiet);
    assert!(!list.vertices.is_empty(), "the menu baking");

    // Played: Esc is the pause key; on the pause it is Resume.
    flow.made(Ok(()));
    let (_, presses) = build(&mut overlay, &flow, &escape);
    assert_eq!(presses, [Press::PauseKey]);
    let effects = flow.press(Press::PauseKey);
    assert!(effects
        .iter()
        .any(|e| matches!(e, Effect::Control(Control::Pause(true)))));
    let (list, _) = build(&mut overlay, &flow, &quiet);
    assert!(!list.vertices.is_empty(), "the pause is drawn");
    let (_, presses) = build(&mut overlay, &flow, &escape);
    assert_eq!(presses, [Press::Pause(PauseChoice::Resume)]);

    // Menu and Quit are asked again: Stay has the focus, Esc stays, the other goes.
    let down = Heard {
        nav: Nav {
            down: true,
            ..Nav::default()
        },
        ..Heard::default()
    };
    for leaves in [PauseChoice::Menu, PauseChoice::Quit] {
        flow.press(Press::AskLeave(leaves));
        build(&mut overlay, &flow, &quiet);
        let (_, presses) = build(&mut overlay, &flow, &enter);
        assert_eq!(presses, [Press::Stay], "{leaves:?}: Enter on the first");
        let (_, presses) = build(&mut overlay, &flow, &escape);
        assert_eq!(presses, [Press::Stay], "{leaves:?}: Esc");
        build(&mut overlay, &flow, &down);
        let (_, presses) = build(&mut overlay, &flow, &enter);
        assert_eq!(presses, [Press::Pause(leaves)], "{leaves:?}: the second");
        flow.press(Press::Stay);
        build(&mut overlay, &flow, &quiet);
    }

    // The photo mode: one line drawn, Space the shutter, Esc back to the pause.
    flow.press(Press::Pause(PauseChoice::Photo));
    let space = Heard {
        space: true,
        ..Heard::default()
    };
    let (list, presses) = build(&mut overlay, &flow, &quiet);
    assert!(!list.vertices.is_empty(), "its keys are said");
    assert!(presses.is_empty());
    let (_, presses) = build(&mut overlay, &flow, &space);
    assert_eq!(presses, [Press::Shutter]);
    let (_, presses) = build(&mut overlay, &flow, &escape);
    assert_eq!(presses, [Press::PauseKey]);
    flow.press(Press::PauseKey);
    assert_eq!(flow.state(), State::Paused);

    flow.press(Press::Pause(PauseChoice::Settings));
    let (list, _) = build(&mut overlay, &flow, &quiet);
    assert!(!list.vertices.is_empty(), "the settings are drawn");
    let (_, presses) = build(&mut overlay, &flow, &escape);
    assert!(matches!(presses[..], [Press::Settings(_)]));
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn the_photo_mode_names_the_stick_that_flies() {
    use shell::settings_menu::{Setting, SettingsInput};
    let (mut flow, folder) = flow("photo_sticks");
    let mut overlay = Overlay::new();
    flow.in_hand(Some(shoal_app::PadFamily::Xbox));
    flow.press(Press::Menu(MenuInput::Play));
    flow.made(Ok(()));
    flow.press(Press::PauseKey);
    for (swapped, stick) in [(false, "Left stick"), (true, "Right stick")] {
        flow.press(Press::Pause(PauseChoice::Settings));
        flow.press(Press::Settings(SettingsInput::Toggle(
            Setting::SwapSticks,
            swapped,
        )));
        flow.press(Press::Settings(SettingsInput::Back));
        flow.press(Press::Pause(PauseChoice::Photo));
        build(&mut overlay, &flow, &Heard::default());
        build(&mut overlay, &flow, &Heard::default());
        let said: Vec<String> = overlay.ctx.labels().into_iter().map(|l| l.text).collect();
        let flies = format!("Photo mode · {stick}, ");
        assert!(said.iter().any(|line| line.starts_with(&flies)), "{said:?}");
        flow.press(Press::PauseKey);
    }
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn a_pad_alone_plays_pauses_sets_and_resumes() {
    use shell::settings_menu::SettingsInput;
    let (mut flow, folder) = flow("pad");
    let mut overlay = Overlay::new();
    let on_pad = |nav: Nav, start: bool| Heard {
        pad: PadHeard {
            nav,
            start,
            ..PadHeard::default()
        },
        ..Heard::default()
    };
    let south = on_pad(
        Nav {
            activate: true,
            ..Nav::default()
        },
        false,
    );
    let east = on_pad(
        Nav {
            back: true,
            ..Nav::default()
        },
        false,
    );
    let start = on_pad(Nav::default(), true);

    flow.in_hand(Some(shoal_app::PadFamily::Xbox));
    build(&mut overlay, &flow, &Heard::default());
    let (_, presses) = build(&mut overlay, &flow, &start);
    assert!(presses.is_empty(), "Start is no button of the menu's");
    let (_, presses) = build(&mut overlay, &flow, &south);
    assert_eq!(presses, [Press::Menu(MenuInput::Play)]);
    flow.press(Press::Menu(MenuInput::Play));
    flow.made(Ok(()));

    let (_, presses) = build(&mut overlay, &flow, &east);
    assert!(presses.is_empty(), "B pauses nothing");
    let (_, presses) = build(&mut overlay, &flow, &start);
    assert_eq!(presses, [Press::PauseKey]);
    flow.press(Press::PauseKey);
    assert!(flow.pause_model().controls.contains("RT / X shove"));
    for leaves in [&start, &east, &south] {
        let (_, presses) = build(&mut overlay, &flow, leaves);
        assert_eq!(presses, [Press::Pause(PauseChoice::Resume)]);
    }

    flow.press(Press::Pause(PauseChoice::Settings));
    flow.press(Press::Settings(SettingsInput::Page(2)));
    build(&mut overlay, &flow, &Heard::default());
    build(&mut overlay, &flow, &Heard::default());
    let said: Vec<String> = overlay.ctx.labels().into_iter().map(|l| l.text).collect();
    assert!(
        said.iter().any(|word| word == "Space"),
        "the keyboard's rows say its keys: {said:?}"
    );
    let (_, presses) = build(&mut overlay, &flow, &start);
    assert_eq!(presses, [Press::Settings(SettingsInput::Back)]);

    // The gamepad's page says its buttons; a row waiting takes B as a button, Start as Back.
    flow.press(Press::Settings(SettingsInput::Page(3)));
    build(&mut overlay, &flow, &Heard::default());
    build(&mut overlay, &flow, &Heard::default());
    let said: Vec<String> = overlay.ctx.labels().into_iter().map(|l| l.text).collect();
    for word in ["Gamepad", "RT / X", "d-pad left", "L3"] {
        assert!(said.iter().any(|said| said == word), "{word}: {said:?}");
    }
    assert!(!said.iter().any(|said| said == "Forward"), "the stick's");
    flow.press(Press::Settings(SettingsInput::Listen(Action::Grab)));
    build(&mut overlay, &flow, &Heard::default());
    build(&mut overlay, &flow, &Heard::default());
    let said: Vec<String> = overlay.ctx.labels().into_iter().map(|l| l.text).collect();
    assert!(
        said.iter().any(|said| said == "Press a button…"),
        "{said:?}"
    );
    let pressed = |button| Heard {
        pad: PadHeard {
            button: Some(button),
            ..east.pad
        },
        ..Heard::default()
    };
    let (_, presses) = build(&mut overlay, &flow, &pressed(PadButton::East));
    assert_eq!(presses, [Press::BindPad(PadButton::East)], "not Back");
    flow.press(Press::BindPad(PadButton::East));
    assert_eq!(
        flow.bindings().pad.shown(Action::Grab),
        Some(PadButton::East)
    );
    assert!(flow.pause_model().controls.contains("B grab"));
    flow.press(Press::Settings(SettingsInput::Listen(Action::Jump)));
    let (_, presses) = build(&mut overlay, &flow, &start);
    assert_eq!(presses, [Press::Settings(SettingsInput::Back)]);
    flow.press(Press::Settings(SettingsInput::Back));
    assert_eq!(flow.settings_menu().rebinding, None);
    flow.press(Press::Settings(SettingsInput::ResetKeys));

    flow.in_hand(None);
    flow.press(Press::Settings(SettingsInput::Back));
    assert!(flow.pause_model().controls.contains("Space jump"));
    let _ = std::fs::remove_dir_all(&folder);
}

/// ADR 0108.
#[cfg(feature = "dev")]
#[test]
fn the_out_plates_skip_is_clicked_through() {
    use crate::seen::Ending;
    use shell::match_results::{OutModel, ResultsPress, PRESS_GUARD};
    let (mut flow, folder) = flow("skip");
    let mut overlay = Overlay::new();
    flow.press(Press::Menu(MenuInput::Play));
    flow.made(Ok(()));
    let out = Ending {
        out_due: true,
        out: Some(std::sync::Arc::new(OutModel {
            title: "Overboard".into(),
            hint: String::new(),
        })),
        ..Ending::default()
    };
    flow.update(1.0, Some(&out));
    flow.update(1.0 + PRESS_GUARD + 0.01, Some(&out));
    let quiet = Heard::default();
    build(&mut overlay, &flow, &quiet);
    build(&mut overlay, &flow, &quiet);
    let labels = overlay.labels();
    let (_, at, _) = labels
        .iter()
        .find(|(word, _, pressable)| word == "Skip to result" && *pressable)
        .unwrap_or_else(|| panic!("Skip to result on the plate: {labels:?}"));
    let over = Heard {
        mouse: Some((at.0 * SIZE[0] as f64, at.1 * SIZE[1] as f64)),
        ..Heard::default()
    };
    build(&mut overlay, &flow, &over);
    let down = Heard {
        mouse_down: true,
        ..over.clone()
    };
    build(&mut overlay, &flow, &down);
    let (_, presses) = build(&mut overlay, &flow, &over);
    assert_eq!(presses, [Press::Results(ResultsPress::Skip)]);
    let effects = flow.press(presses[0].clone());
    assert!(effects
        .iter()
        .any(|e| matches!(e, Effect::Control(Control::Skip(true)))));
    assert!(flow.skipping());
    let _ = std::fs::remove_dir_all(folder);
}

/// Bonuses off the lower left, where the readouts' plate stands (ADR 0112).
#[cfg(feature = "dev")]
#[test]
fn the_finders_arrows_keep_clear_of_the_huds_boxes() {
    use crate::finder::FinderSeen;
    use crate::match_start;
    use drawing::finder_marks::Lying;
    let (mut flow, folder) = flow("finder");
    let order = crate::flow::asked(flow.press(Press::Menu(MenuInput::Play)));
    let local_seat = order.local_seat();
    let bonuses = order.config().bonus_rules.clone().expect("bonuses");
    let mut game = match_start::made_here(order).game;
    for _ in 0..3 {
        game.step();
    }
    let shown = game.shown();
    let model = shown.now.hud.clone().expect("a HUD");
    assert!(model.readouts.is_some(), "the readouts' plate stands");

    // The eye at the origin looking down -z; three bonuses off its lower left.
    let lying = [
        (-30.0, -20.0, -5.0),
        (-25.0, -30.0, 2.0),
        (-40.0, -12.0, -1.0),
    ]
    .map(|(x, y, z)| Lying {
        kind: 0,
        at: glam::Vec3::new(x, y, z),
    })
    .to_vec();
    let finder = FinderSeen {
        camera: shoal_render::Camera {
            position: glam::Vec3::ZERO,
            yaw: 0.0,
            pitch: 0.0,
            ..shoal_render::Camera::default()
        },
        eyes: local_seat,
        finds: 3,
        lying,
        carriers: Vec::new(),
        bonuses,
    };
    let mut overlay = Overlay::new();
    let heard = Heard::default();
    // Twice: what a frame said is read at the next.
    for _ in 0..2 {
        overlay.build(
            SIZE,
            &View {
                flow: None,
                shown: Some(&shown),
                heard: &heard,
                fps: None,
                finder: Some(&finder),
                debug_view: DebugView::Off,
                captions: &[],
                report: None,
                film: None,
            },
        );
    }
    let (w, h) = overlay.screen;
    let far: Vec<glam::Vec2> = overlay
        .labels()
        .into_iter()
        .filter(|(word, _, _)| {
            word.ends_with(" m") && word[..word.len() - 2].parse::<f32>().is_ok()
        })
        .map(|(_, (x, y), _)| glam::Vec2::new(x as f32 * w, y as f32 * h))
        .collect();
    assert_eq!(far.len(), 3, "an arrow each, with its distance");

    let (mut ctx, look) = UiLook::context().expect("the fonts");
    let mut ui = ctx.begin(SIZE, ui_look::ui_scale(SIZE), shoal_ui::Input::default());
    let mut boxes = hud::draw_hud(&mut ui, &look, &model, None);
    boxes.push(hud::feed_area(&mut ui, &look));
    for at in &far {
        assert!(
            !boxes.iter().any(|b| b.contains(*at)),
            "a distance at {at} inside a HUD box: {boxes:?}"
        );
    }
    let _ = std::fs::remove_dir_all(folder);
}

/// As the window has it, the match on its thread (ADR 0108), its frames on a clock of their own.
#[cfg(feature = "dev")]
#[test]
fn a_match_skipped_from_its_plate_reaches_its_results() {
    use crate::clock::Frames;
    use crate::match_start;
    use shell::match_results::PRESS_GUARD;
    // A seed whose bots put a seat standing still out on the tug.
    let (mut flow, folder) = flow_seeded("skipped", 8);
    let tug = flow
        .menu()
        .ships(flow.lang())
        .shown
        .iter()
        .position(|name| name.to_lowercase().contains("tug"))
        .expect("the tug");
    flow.press(Press::Menu(MenuInput::Ship(tug)));
    let order = crate::flow::asked(flow.press(Press::Menu(MenuInput::Play)));
    let mut made = match_start::made_here(order);
    flow.made(Ok(()));
    // The seat played stands still: stepped here until it is out.
    while !made.game.now.ending.out_due {
        assert!(!made.game.done(), "the seat goes out before the end");
        made.game.step();
    }
    let frames = Frames::new();
    let ticking = made.start(frames.clone());
    let mut overlay = Overlay::new();
    let mut drawn = 0;
    let mut frame = |flow: &mut Flow, heard: &Heard| {
        drawn += 1;
        let time = f64::from(drawn) / 30.0;
        frames.set(time);
        let shown = ticking.shown();
        flow.update(100.0 + time, Some(&shown.now.ending));
        let (_, presses) = overlay.build(
            SIZE,
            &View {
                flow: Some(flow),
                shown: Some(&shown),
                heard,
                fps: None,
                finder: None,
                debug_view: DebugView::Off,
                captions: &[],
                report: None,
                film: None,
            },
        );
        for press in presses {
            for effect in flow.press(press) {
                // As `Play::perform` hands them on; the rest are the window's.
                if let Effect::Control(control) = effect {
                    ticking.control(control);
                }
            }
        }
        (shown.now.tick, overlay.labels(), drawn)
    };
    let quiet = Heard::default();
    let mut at = None;
    while at.is_none() {
        let (_, labels, drawn) = frame(&mut flow, &quiet);
        assert!(drawn < 150, "Skip to result offered within five seconds");
        at = labels
            .iter()
            .find(|(word, _, pressable)| word == "Skip to result" && *pressable)
            .map(|(_, at, _)| *at);
    }
    let at = at.expect("Skip to result offered");
    // Its press guard out, on the window's clock.
    for _ in 0..((PRESS_GUARD + 0.1) * 30.0).ceil() as i32 {
        frame(&mut flow, &quiet);
    }
    let mouse = Some((at.0 * SIZE[0] as f64, at.1 * SIZE[1] as f64));
    let (from, ..) = frame(
        &mut flow,
        &Heard {
            mouse,
            mouse_down: true,
            click: true,
            ..Heard::default()
        },
    );
    frame(
        &mut flow,
        &Heard {
            mouse,
            ..Heard::default()
        },
    );
    assert!(flow.skipping(), "the click is Skip's");
    let (mut seen, mut drawn) = (from, 0);
    // The frames come as fast as they are drawn; the skip runs on whatever their clock says.
    while flow.state() != State::Results && drawn < 1_000_000 {
        (seen, _, drawn) = frame(&mut flow, &quiet);
    }
    assert_eq!(
        flow.state(),
        State::Results,
        "skipped from {from} to {seen}"
    );
    drop(ticking);
    crate::match_loop::finish_leaving();
    let _ = std::fs::remove_dir_all(folder);
}

#[test]
fn the_replays_list_and_a_replays_plate_are_drawn_and_heard() {
    use crate::match_order::{Order, Recording};
    use crate::match_start;
    use shell::replays::ReplaysChoice;
    use sim::match_choices::MatchChoices;

    let folder = std::env::temp_dir().join(format!(
        "last_one_dry-overlay-replays-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&folder);
    let mut flow = Flow::new(Setup {
        data_root: PathBuf::from(bots::data_root()),
        settings_folder: folder.clone(),
        photos: crate::flow::photos_folder(&folder),
        credits: crate::flow::credits_register(),
        seed: 3,
        system_language: String::new(),
    })
    .expect("the flow");
    let mut overlay = Overlay::new();
    let quiet = Heard::default();
    let enter = Heard {
        nav: Nav {
            activate: true,
            ..Nav::default()
        },
        ..Heard::default()
    };
    let escape = Heard {
        nav: Nav {
            back: true,
            ..Nav::default()
        },
        escape: true,
        ..Heard::default()
    };

    // None kept: the list says so, and opens on Back.
    flow.press(Press::Menu(MenuInput::Replays));
    assert_eq!(flow.state(), State::Replays);
    let (list, _) = build(&mut overlay, &flow, &quiet);
    assert!(!list.vertices.is_empty(), "the empty list is drawn");
    let (_, presses) = build(&mut overlay, &flow, &enter);
    assert_eq!(presses, [Press::Replays(ReplaysChoice::Back)]);
    flow.press(Press::Replays(ReplaysChoice::Back));
    build(&mut overlay, &flow, &quiet);

    // One kept: a watched tug match left after a second.
    let mut choices = MatchChoices::new().with_seed("5");
    choices.ship = "tug".into();
    choices.watch = true;
    let config = crate::flow::config_of(flow.rules(), &choices).expect("the tug");
    let recording = Recording {
        choices,
        rules: std::sync::Arc::clone(flow.rules()),
        store: flow.replay_store().clone(),
        keep_newest: 20,
    };
    let order = Order::Played {
        config,
        seat: -1,
        session: None,
        recording: Some(Box::new(recording)),
    };
    let mut game = match_start::made_here(order).game;
    for _ in 0..30 {
        game.step();
    }
    drop(game);

    flow.press(Press::Menu(MenuInput::Replays));
    assert_eq!(flow.replays().rows.len(), 1);
    build(&mut overlay, &flow, &quiet);
    let (_, presses) = build(&mut overlay, &flow, &enter);
    assert_eq!(presses, [Press::Replays(ReplaysChoice::Watch(0))]);
    let order = crate::flow::asked(flow.press(presses[0].clone()));
    let mut game = match_start::made_here(order).game;
    game.step();
    flow.made(Ok(()));
    assert_eq!(flow.state(), State::Replaying);
    let shown = game.shown();
    let mut frame = |heard: &Heard| {
        overlay.build(
            SIZE,
            &View {
                flow: Some(&flow),
                shown: Some(&shown),
                heard,
                fps: None,
                finder: None,
                debug_view: DebugView::Off,
                captions: &[],
                report: None,
                film: None,
            },
        )
    };
    let (list, presses) = frame(&quiet);
    assert!(!list.vertices.is_empty(), "its HUD and plate are drawn");
    assert!(presses.is_empty());
    let space = Heard {
        space: true,
        ..Heard::default()
    };
    assert_eq!(frame(&space).1, [Press::Replay(ReplayPress::Pause)]);
    assert_eq!(frame(&escape).1, [Press::Replay(ReplayPress::Leave)]);
    let on_pad = |nav: Nav| Heard {
        pad: PadHeard {
            nav,
            ..PadHeard::default()
        },
        ..Heard::default()
    };
    let south = on_pad(enter.nav);
    assert_eq!(
        frame(&south).1,
        [Press::Replay(ReplayPress::Pause)],
        "once: not its plate's button too"
    );
    let with = |button| Heard {
        pad: PadHeard {
            button: Some(button),
            ..PadHeard::default()
        },
        ..Heard::default()
    };
    assert_eq!(
        frame(&with(hears::PACE)).1,
        [Press::Replay(ReplayPress::Pace)]
    );
    let stick = on_pad(Nav {
        up: true,
        left: true,
        ..Nav::default()
    });
    assert_eq!(frame(&stick).1, [], "the left stick flies the eye");
    let east = on_pad(Nav {
        back: true,
        ..Nav::default()
    });
    assert_eq!(frame(&east).1, [Press::Replay(ReplayPress::Leave)]);
    // Left and Right: ten seconds back and on, within its match.
    let (tick, seat) = (shown.now.tick, shown.now.eyes);
    assert!(seat >= 0 && tick < menus::REPLAY_STEP);
    let right = Heard {
        nav: Nav {
            right: true,
            ..Nav::default()
        },
        ..Heard::default()
    };
    let log = flow.watching().and_then(|replay| replay.log.as_ref());
    let last = log.map_or(0, |log| log.last_tick() + 1);
    assert!(last > tick);
    let on = ReplayPress::Seek {
        tick: (tick + menus::REPLAY_STEP).min(last),
        seat,
    };
    assert_eq!(frame(&right).1, [Press::Replay(on)]);
    assert_eq!(frame(&with(hears::ON)).1, [Press::Replay(on)]);
    let back = ReplayPress::Seek { tick: 0, seat };
    assert_eq!(frame(&with(hears::BACK)).1, [Press::Replay(back)]);
    flow.press(Press::Replay(ReplayPress::Leave));
    assert_eq!(flow.state(), State::Replays);

    let (_, presses) = build(&mut overlay, &flow, &escape);
    assert_eq!(presses, [Press::Replays(ReplaysChoice::Back)]);
    let _ = std::fs::remove_dir_all(&folder);
}
