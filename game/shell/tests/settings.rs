use shell::game_settings::{GameSettings, Window};
use shell::keys::Action;
use shell::settings_menu::{self, Control, Setting, SettingsAction, SettingsInput, SettingsMenu};
use shell::Language;

fn shown(menu: &SettingsMenu, lang: &Language, settings: &GameSettings) -> Vec<Control> {
    menu.controls(
        lang,
        settings,
        &|action| format!("<{action}>"),
        &|action| action.name().to_uppercase(),
        &|action| format!("[{action}]"),
    )
}

#[test]
fn each_page_shows_its_settings_and_the_language_under_them() {
    let en = Language::english();
    let settings = GameSettings::default();
    let sound = shown(&SettingsMenu::open(0), &en, &settings);
    assert_eq!(
        sound.len(),
        8,
        "three volumes, how it is heard, its captions, the language"
    );
    assert!(matches!(
        &sound[3..6],
        [
            Control::Toggle {
                setting: Setting::NightSound,
                on: false,
                ..
            },
            Control::Toggle {
                setting: Setting::Mono,
                on: false,
                ..
            },
            Control::Toggle {
                setting: Setting::MuteInBackground,
                on: true,
                ..
            },
        ]
    ));
    assert!(
        matches!(&sound[0], Control::Slider { setting: Setting::Master, said, .. } if said == "80%")
    );
    assert!(matches!(
        sound.last(),
        Some(Control::List {
            setting: Setting::Language,
            index: 0,
            ..
        })
    ));
    let controls = shown(&SettingsMenu::open(1), &en, &settings);
    assert!(matches!(&controls[0], Control::Slider { said, .. } if said == "0.12°"));
    assert!(matches!(&controls[2], Control::Slider { said, .. } if said == "20%"));
    assert!(matches!(&controls[5], Control::Slider { said, .. } if said == "100°"));
    let keys = shown(&SettingsMenu::open(2), &en, &settings);
    assert_eq!(keys.len(), shell::keys::ACTIONS.len() + 1);
    assert!(
        matches!(&keys[0], Control::Key { said, title, .. } if said == "<move_up>" && title == "MOVE_UP")
    );
    let pad = shown(&SettingsMenu::open(3), &en, &settings);
    assert_eq!(pad.len(), shell::keys::PAD_ACTIONS.len() + 1);
    assert!(
        matches!(&pad[0], Control::Key { said, title, waiting: false, .. } if said == "[jump]" && title == "JUMP")
    );
    let graphics = shown(&SettingsMenu::open(9), &en, &settings);
    assert!(matches!(
        &graphics[0],
        Control::List {
            setting: Setting::Window,
            index: 1,
            ..
        }
    ));
    assert!(
        matches!(&graphics[2], Control::List { setting: Setting::MaxFps, shown, index: 0, .. } if shown[0] == "Unlimited")
    );
    assert!(
        matches!(&graphics[4], Control::List { setting: Setting::InterfaceSize, shown, index: 0, .. } if shown[3] == "150%")
    );
    assert!(
        matches!(&graphics[5], Control::List { setting: Setting::Quality, index: 2, hint, .. } if !hint.is_empty())
    );
}

#[test]
fn the_interface_size_is_one_of_its_choices_and_kept() {
    let mut settings = GameSettings::default();
    let mut menu = SettingsMenu::open(9);
    assert_eq!(
        menu.input(
            &mut settings,
            SettingsInput::List(Setting::InterfaceSize, 2)
        ),
        Some(SettingsAction::Apply { window: false })
    );
    assert_eq!(settings.interface_size, 130);
    let file = std::env::temp_dir().join(format!("last_one_dry-size-{}.json", std::process::id()));
    settings.save(&file).unwrap();
    assert_eq!(GameSettings::read(&file).interface_size, 130);
    std::fs::write(&file, r#"{"interfaceSize": 400}"#).unwrap();
    assert_eq!(GameSettings::read(&file).interface_size, 100, "not offered");
    let _ = std::fs::remove_file(&file);
}

#[test]
fn a_change_is_kept_to_its_range_and_asks_to_be_applied() {
    let mut settings = GameSettings::default();
    let mut menu = SettingsMenu::open(0);
    assert_eq!(
        menu.input(&mut settings, SettingsInput::Slider(Setting::Fov, 140.4)),
        Some(SettingsAction::Apply { window: false })
    );
    assert_eq!(settings.fov_deg, 110.0);
    menu.input(
        &mut settings,
        SettingsInput::Slider(Setting::RenderScale, 0.73),
    );
    assert_eq!(settings.render_scale, 0.75, "to the nearest 5 %");
    assert_eq!(
        menu.input(
            &mut settings,
            SettingsInput::Slider(Setting::Brightness, 0.34)
        ),
        Some(SettingsAction::Apply { window: false })
    );
    assert_eq!(settings.brightness, 0.3, "to the nearest tenth of a stop");
    assert_eq!(
        menu.input(
            &mut settings,
            SettingsInput::Toggle(Setting::PressToHold, true)
        ),
        Some(SettingsAction::Apply { window: false })
    );
    assert!(settings.press_to_hold);
    menu.input(
        &mut settings,
        SettingsInput::Slider(Setting::DeadZone, 0.337),
    );
    assert_eq!(settings.stick_dead_zone, 0.34, "to the nearest hundredth");
    menu.input(&mut settings, SettingsInput::Slider(Setting::DeadZone, 0.9));
    assert_eq!(settings.stick_dead_zone, 0.5);
    menu.input(
        &mut settings,
        SettingsInput::Toggle(Setting::SwapSticks, true),
    );
    assert!(settings.swap_sticks);
    menu.input(
        &mut settings,
        SettingsInput::Slider(Setting::Brightness, -4.0),
    );
    assert_eq!(settings.brightness, -1.0);
    assert_eq!(
        menu.input(&mut settings, SettingsInput::List(Setting::Window, 0)),
        Some(SettingsAction::Apply { window: true })
    );
    assert_eq!(settings.window, Window::Windowed);
    menu.input(&mut settings, SettingsInput::List(Setting::MaxFps, 3));
    assert_eq!(settings.max_fps, 144);
    menu.input(&mut settings, SettingsInput::List(Setting::TimeOfDay, 1));
    assert_eq!(settings.time_of_day, "dusk");
    menu.input(&mut settings, SettingsInput::List(Setting::TimeOfDay, 2));
    assert_eq!(settings.time_of_day, "night");
    assert_eq!(
        menu.input(&mut settings, SettingsInput::List(Setting::Language, 1)),
        Some(SettingsAction::UseLanguage("fr".into()))
    );
    assert_eq!(settings.language, "fr");
    settings.player_name = "Ada".into();
    settings.server_url = "ws://lan:8080".into();
    assert_eq!(
        menu.input(&mut settings, SettingsInput::Defaults),
        Some(SettingsAction::Apply { window: true })
    );
    assert_eq!(settings.fov_deg, 100.0);
    assert_eq!(
        settings.language, "fr",
        "a reset does not unsay the language"
    );
    let online = (settings.player_name.as_str(), settings.server_url.as_str());
    assert_eq!(online, ("Ada", "ws://lan:8080"), "nor what is not shown");
    assert_eq!(
        menu.input(&mut settings, SettingsInput::Back),
        Some(SettingsAction::Close)
    );
}

#[test]
fn a_gamepad_row_waits_for_a_button_and_only_where_one_can_be_given() {
    let en = Language::english();
    let mut settings = GameSettings::default();
    let mut menu = SettingsMenu::open(3);
    assert!(menu.hears_pad());
    for fixed in [Action::MoveUp, Action::Pause, Action::Restart] {
        let listen = SettingsInput::Listen(fixed);
        assert_eq!(menu.input(&mut settings, listen), None, "{fixed}");
    }
    assert_eq!(
        menu.input(&mut settings, SettingsInput::Listen(Action::Shove)),
        Some(SettingsAction::Listen(Action::Shove))
    );
    let rows = shown(&menu, &en, &settings);
    assert!(rows.iter().any(|row| matches!(row,
        Control::Key { action: Action::Shove, said, waiting: true, .. } if said == "Press a button…")));
    assert!(rows.iter().any(|row| matches!(row,
        Control::Key { action: Action::Jump, said, waiting: false, .. } if said == "[jump]")));
    // Another page: the wait is over, and the keys' page hears keys again.
    assert_eq!(
        menu.input(&mut settings, SettingsInput::Page(2)),
        Some(SettingsAction::StopListening)
    );
    assert!(!menu.hears_pad());
    assert_eq!(menu.rebinding, None);
}

#[test]
fn a_key_row_waits_for_a_key_and_says_so() {
    let en = Language::english();
    let mut settings = GameSettings::default();
    let mut menu = SettingsMenu::open(2);
    assert_eq!(
        menu.input(&mut settings, SettingsInput::Listen(Action::Restart)),
        None
    );
    assert_eq!(
        menu.input(&mut settings, SettingsInput::Listen(Action::Jump)),
        Some(SettingsAction::Listen(Action::Jump))
    );
    let said = |menu: &SettingsMenu, settings: &GameSettings| {
        shown(menu, &en, settings)
            .into_iter()
            .find_map(|control| match control {
                Control::Key {
                    action: Action::Jump,
                    said,
                    ..
                } => Some(said),
                _ => None,
            })
            .unwrap()
    };
    assert_eq!(said(&menu, &settings), "Press a key…");
    assert_eq!(
        menu.input(
            &mut settings,
            SettingsInput::Heard {
                bound: false,
                clashes: true
            }
        ),
        None
    );
    assert_eq!(said(&menu, &settings), "Replay's key");
    assert_eq!(
        menu.input(&mut settings, SettingsInput::Back),
        Some(SettingsAction::StopListening),
        "Back stops the wait first"
    );
    assert_eq!(said(&menu, &settings), "<jump>");
    menu.input(&mut settings, SettingsInput::Listen(Action::Jump));
    assert_eq!(
        menu.input(
            &mut settings,
            SettingsInput::Heard {
                bound: true,
                clashes: false
            }
        ),
        Some(SettingsAction::StopListening)
    );
    assert_eq!(
        menu.input(&mut settings, SettingsInput::ResetKeys),
        Some(SettingsAction::ResetKeys)
    );
    assert_eq!(settings_menu::PAGES.len(), 5);
}
