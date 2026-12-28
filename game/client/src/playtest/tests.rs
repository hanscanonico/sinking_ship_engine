use super::hands::monkey_may_press;
use super::labels::find_label;
use super::places::{facing_most, wrap, FACE_CONE};
use super::script::{kind_named, parse, Command};
use super::told::json;
use super::*;
use sim::input_frame::InputFrame;

#[test]
fn the_monkey_never_quits_nor_changes_the_window_in_any_language() {
    let root = std::path::PathBuf::from(bots::data_root());
    for (code, _) in shell::language::NAMES {
        let lang = shell::Language::load(code, &root);
        for words in ["Quit", "Windowed", "Borderless fullscreen"] {
            let said = lang.t(words);
            assert!(!monkey_may_press(&said), "{code}: {said}");
        }
        assert!(monkey_may_press(&lang.t("Settings")), "{code}");
    }
}

#[test]
fn a_script_waits_for_its_words_and_presses_them_for_one_frame() {
    let log = std::env::temp_dir().join(format!("lod-playtest-words-{}", std::process::id()));
    let clock = crate::clock::Frames::new();
    let script = "until Play; press Play; wait 1; quit";
    let path = log.to_str().unwrap();
    let mut playtest =
        Playtest::new(Some(script), false, true, path, None, clock.clone()).expect("a script");
    let mut frame = |at: f64, words: &[&str]| {
        clock.set(at);
        let labels = words.iter().map(|w| (w.to_string(), (0.25, 0.5), true));
        let note = FrameNote {
            fps: 60.0,
            frame_ms: 16.0,
            eye: [0.0; 3],
            exposure: &|| 0.0,
            labels: labels.collect(),
        };
        let quit = playtest.frame(None, 1.0 / 60.0, note).quit;
        let real = shoal_app::Input::default();
        let input = playtest.input(&real, (1600, 900), false);
        let pressed = input.is_some_and(|i| i.mouse_pressed(shoal_app::MouseButton::Left));
        (pressed, quit)
    };
    assert_eq!(frame(0.0, &["Loading"]), (false, false));
    assert_eq!(frame(5.0, &["Loading"]), (false, false));
    assert_eq!(frame(6.0, &["Play"]), (true, false), "seen, so pressed");
    assert_eq!(frame(6.5, &["Play"]), (false, false), "let go");
    // Its second is counted from when the words came, six late.
    assert_eq!(frame(6.9, &["Play"]), (false, false));
    assert_eq!(frame(7.1, &["Play"]), (false, true));
    drop(playtest);
    let _ = std::fs::remove_file(&log);
}

#[test]
fn a_script_that_plays_the_seat_by_its_keys_is_not_turned_by_the_real_mouse() {
    let log = std::env::temp_dir().join(format!("lod-playtest-mouse-{}", std::process::id()));
    let clock = crate::clock::Frames::new();
    let mut real = shoal_app::Input::default();
    real.mouse_delta = (30.0, -4.0);
    let frame = |playtest: &mut Playtest| {
        let note = FrameNote {
            fps: 60.0,
            frame_ms: 16.0,
            eye: [0.0; 3],
            exposure: &|| 0.0,
            labels: Vec::new(),
        };
        playtest.frame(None, 1.0 / 60.0, note);
    };
    let script = |text: &str| {
        Playtest::new(
            Some(text),
            false,
            true,
            log.to_str().unwrap(),
            None,
            clock.clone(),
        )
        .expect("a script")
    };

    // A script that holds nothing leaves the window's input as it is, mouse and all.
    let mut watching = script("wait 1");
    frame(&mut watching);
    assert!(watching.input(&real, (1600, 900), true).is_none());

    let mut playing = script("hold_key w; wait 0.5; release_key w");
    frame(&mut playing);
    let input = playing.input(&real, (1600, 900), true).expect("a key held");
    assert!(input.key(shoal_app::KeyCode::KeyW));
    assert_eq!(
        input.mouse_delta,
        (0.0, 0.0),
        "the real mouse is not the script's"
    );
    // The key let go, the seat is still the script's.
    clock.set(1.0);
    frame(&mut playing);
    let input = playing
        .input(&real, (1600, 900), true)
        .expect("still keyed");
    assert!(!input.key(shoal_app::KeyCode::KeyW));
    assert_eq!(input.mouse_delta, (0.0, 0.0));
    let _ = std::fs::remove_file(&log);
}

#[test]
fn a_shot_never_saved_is_named_as_the_run_ends() {
    let log = std::env::temp_dir().join(format!("lod-playtest-shots-{}", std::process::id()));
    let clock = crate::clock::Frames::new();
    let mut playtest = Playtest::new(
        Some("shot a.png; wait 1; shot b.png"),
        false,
        true,
        log.to_str().unwrap(),
        None,
        clock.clone(),
    )
    .expect("a script");
    let frame = |playtest: &mut Playtest| {
        let note = FrameNote {
            fps: 60.0,
            frame_ms: 16.0,
            eye: [0.0; 3],
            exposure: &|| 0.0,
            labels: Vec::new(),
        };
        playtest.frame(None, 1.0 / 60.0, note).shots
    };
    assert_eq!(frame(&mut playtest), vec!["a.png".to_string()]);
    playtest.shot_saved("a.png", None);
    clock.set(1.0);
    assert_eq!(frame(&mut playtest), vec!["b.png".to_string()]);
    drop(playtest);
    let text = std::fs::read_to_string(&log).expect("the log");
    let _ = std::fs::remove_file(&log);
    assert!(text.contains(r#""event":"shot","what":"a.png""#), "{text}");
    assert!(
        text.contains(r#""event":"shot failed","what":"b.png: no frame drawn after it""#),
        "{text}"
    );
    assert!(text.contains(r#""what":"1 of 2 written""#), "{text}");
}

#[test]
fn a_script_runs_by_the_matchs_clock() {
    let steps = parse("move 0 -1\nwait 2; tap jump 0.5 # a jump\nturn 90\nat 1; shot a.png")
        .expect("a script");
    let at: Vec<(f64, &Command)> = steps.iter().map(|s| (s.at, &s.command)).collect();
    assert_eq!(
        at,
        vec![
            (0.0, &Command::Move(0.0, -1.0)),
            (1.0, &Command::Shot("a.png".into())),
            (2.0, &Command::Hold(InputFrame::JUMP)),
            (2.0, &Command::Turn(90.0)),
            (2.5, &Command::Release(InputFrame::JUMP)),
        ]
    );
}

#[test]
fn a_film_is_shot_by_the_script() {
    let script = "rec s01; glide 4 1 2 3 0 0 0; track 2; track 1 5 3; track off\n\
                  pace 3; hud off; hud on; fov 50; view grid; view off; rec off; rec; put 3 30 -5.9 1";
    let steps = parse(script).expect("a script");
    let commands: Vec<&Command> = steps.iter().map(|s| &s.command).collect();
    assert_eq!(
        commands,
        vec![
            &Command::Rec(Some("s01".into())),
            &Command::Glide(4.0, [1.0, 2.0, 3.0], [0.0, 0.0, 0.0]),
            &Command::Track(Some((2, 4.0, 2.0))),
            &Command::Track(Some((1, 5.0, 3.0))),
            &Command::Track(None),
            &Command::Pace(3.0),
            &Command::Hud(false),
            &Command::Hud(true),
            &Command::Fov(50.0),
            &Command::View(shoal_render::DebugView::Grid),
            &Command::View(shoal_render::DebugView::Off),
            &Command::Rec(None),
            &Command::Rec(Some(String::new())),
            &Command::Put(3, [30.0, -5.9, 1.0]),
        ]
    );
    assert!(parse("glide 4 1 2").is_err());
    assert!(parse("pace fast").is_err());
    assert!(parse("view sideways")
        .unwrap_err()
        .contains("one of off, scene"));
}

#[test]
fn near_and_face_name_their_seat() {
    let steps = parse("near 2 1.5; near 1\nface 3; face").expect("a script");
    let commands: Vec<&Command> = steps.iter().map(|s| &s.command).collect();
    assert_eq!(
        commands,
        [
            &Command::Near(2, 1.5),
            &Command::Near(1, 2.0),
            &Command::Face(Some(3)),
            &Command::Face(None),
        ]
    );
    assert!(parse("near").is_err(), "which seat?");
}

#[test]
fn face_turns_to_where_most_others_near_stand() {
    let v = sim::Vec3::new;
    // Two a little apart ahead (+x), one alone behind, one out of range to the side.
    let others = [
        v(8.0, 0.0, 1.0),
        v(10.0, 0.5, -1.5),
        v(-5.0, 0.0, 0.0),
        v(0.0, 0.0, 50.0),
    ];
    let yaw = facing_most(&others, 30.0).expect("some near");
    for held in &others[..2] {
        assert!(wrap(held.z.atan2(held.x) - yaw).abs() <= FACE_CONE, "{yaw}");
    }
    let alone = facing_most(&others[2..], 30.0).expect("one near");
    assert!(wrap(alone - std::f64::consts::PI).abs() <= FACE_CONE);
    assert_eq!(facing_most(&others[3..], 30.0), None, "none in range");
}

#[test]
fn a_gift_names_its_kind_its_count_and_its_seat() {
    let steps = parse("give finder 3; give heavy_hands 1 4\ngive 2").expect("a script");
    let commands: Vec<&Command> = steps.iter().map(|s| &s.command).collect();
    assert_eq!(
        commands,
        [
            &Command::Give("finder".into(), 3, None),
            &Command::Give("heavy_hands".into(), 1, Some(4)),
            &Command::Give("2".into(), 1, None),
        ]
    );
    assert!(parse("give").is_err(), "which kind?");

    let titled = |title: &str| {
        std::sync::Arc::new(sim::bonus_kind::BonusKind {
            title: title.into(),
            ..Default::default()
        })
    };
    let kinds = [
        titled("Double life"),
        titled("Heavy hands"),
        titled("Finder"),
    ];
    assert_eq!(kind_named(&kinds, "finder"), Some(2));
    assert_eq!(kind_named(&kinds, "heavy_hands"), Some(1));
    assert_eq!(kind_named(&kinds, "Double-life"), Some(0));
    assert_eq!(kind_named(&kinds, "0"), Some(0));
    assert_eq!(kind_named(&kinds, "3"), None);
    assert_eq!(kind_named(&kinds, "sprint"), None);
}

#[test]
fn every_script_kept_reads() {
    let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scripts/playtests");
    let mut read = 0;
    for entry in std::fs::read_dir(&folder).expect("the scripts") {
        let path = entry.expect("a script").path();
        let text = std::fs::read_to_string(&path).expect("its text");
        parse(&text).unwrap_or_else(|why| panic!("{}: {why}", path.display()));
        read += 1;
    }
    assert!(read >= 15, "{read} scripts");
}

#[test]
fn words_are_pressed_where_a_button_holds_them() {
    let labels = vec![
        ("Settings".to_string(), (0.1, 0.1), false),
        ("Back".to_string(), (0.5, 0.9), true),
        ("Settings".to_string(), (0.2, 0.8), true),
        ("Reset to defaults".to_string(), (0.3, 0.7), true),
    ];
    assert_eq!(find_label(&labels, "settings"), Some((0.2, 0.8)));
    assert_eq!(find_label(&labels, "reset"), Some((0.3, 0.7)));
    assert_eq!(find_label(&labels, "Quit"), None);
    // From a word's start only: "play" is not pressed on "Replays".
    let replays = vec![("Replays".to_string(), (0.1, 0.9), true)];
    assert_eq!(find_label(&replays, "Play"), None);
}

#[test]
fn a_bad_line_is_named() {
    let why = parse("move 0 -1\nhold kick").unwrap_err();
    assert!(why.starts_with("line 2"), "{why}");
    assert!(parse("fly").is_err());
    assert!(parse("move 1").is_err());
}

#[test]
fn strings_are_written_as_json() {
    assert_eq!(json("a \"b\"\n"), "\"a \\\"b\\\"\\n\"");
    assert!((wrap(3.0 * std::f64::consts::PI).abs() - std::f64::consts::PI).abs() < 1e-9);
    assert!((wrap(-0.5) + 0.5).abs() < 1e-12);
}
