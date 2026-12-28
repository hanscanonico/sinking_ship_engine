use shell::keys::Action;
use std::path::PathBuf;
use std::sync::Arc;

use drawing::dusk::TimeOfDay;
use shell::credits::Kind;
use shell::game_settings::GameSettings;
use shell::main_menu::{MainMenu, MenuAction, MenuInput};
use shell::pause_menu::{self, PauseAction, PauseChoice};
use shell::room_screen::RoomInput;
use shell::settings_menu::{self, Control, Setting, SettingsAction, SettingsInput, SettingsMenu};
use shell::{KeyWords, Language, Seats, Words};
use shoal_ui::{Input, Nav, Rect, UiContext, Vec2};
use sim::match_choices::MatchChoices;
use sim::match_rules::MatchRules;

use super::main_menu::MENU_W;
use super::parts::TILE_TEXT_MIN;
use super::parts::{fitted, BORDER, CHOICE, FIELD_W, MAIN_H, PAD_X, PAD_Y, QUIET_H};
use super::replays::replay_timeline;
use super::settings::{
    control_id, into_view, key_field_w, key_word_size, language_apart, list_field_w,
    row_name_style, setting_id, settings_room, KEY_ROOM, KEY_WORD, NAME_W, SETTINGS_EDGE,
};
use super::tiles::{tile_w, tile_words, FLEET_COLUMNS};
use super::*;
use crate::ui_look::UiLook;

const SIZE: [u32; 2] = [1920, 1080];

fn rules() -> Arc<MatchRules> {
    Arc::new(
        MatchRules::load(&bots::data_root(), MatchRules::DEFAULT_PATH).expect("the match rules"),
    )
}

fn main_menu() -> MainMenu {
    MainMenu::new(
        &PathBuf::from(bots::data_root()),
        &rules(),
        &MatchChoices::new(),
        TimeOfDay::Afternoon,
    )
}

fn enter() -> Input {
    Input {
        nav: Nav {
            activate: true,
            ..Nav::default()
        },
        ..Input::default()
    }
}

fn menu_frame(ctx: &mut UiContext, look: &UiLook, menu: &MainMenu, input: Input) -> Vec<MenuInput> {
    let lang = Language::english();
    let mut ui = ctx.begin(SIZE, 1.0, input);
    let inputs = draw_main_menu(&mut ui, look, &lang, menu, &MenuView::default());
    ui.finish();
    inputs
}

/// The inputs of the release's frame.
fn click(ctx: &mut UiContext, look: &UiLook, menu: &MainMenu, at: Vec2) -> Vec<MenuInput> {
    let over = |down| Input {
        mouse: Some(at),
        mouse_down: down,
        ..Input::default()
    };
    assert!(menu_frame(ctx, look, menu, over(false)).is_empty());
    assert!(menu_frame(ctx, look, menu, over(true)).is_empty());
    menu_frame(ctx, look, menu, over(false))
}

fn play_and_quit() -> (Vec2, Vec2) {
    let inner_x = 64.0 + BORDER + PAD_X;
    let inner_w = MENU_W - 2.0 * (PAD_X + BORDER);
    let bottom = SIZE[1] as f32 - 64.0 - BORDER - PAD_Y;
    let quiet_y = bottom - QUIET_H * 0.5;
    let play_y = bottom - QUIET_H - 16.0 - QUIET_H - 8.0 - MAIN_H * 0.5;
    let quiet_w = (inner_w - 3.0 * 6.0) / 4.0;
    (
        Vec2::new(inner_x + 20.0, play_y),
        Vec2::new(inner_x + 3.0 * (quiet_w + 6.0) + quiet_w * 0.5, quiet_y),
    )
}

#[test]
fn every_tiles_name_is_one_line() {
    let (mut ctx, look) = UiLook::context().expect("fonts");
    let menu = main_menu();
    let mut ui = ctx.begin(SIZE, 1.0, Input::default());
    let fleet_w = tile_w(MENU_W - 2.0 * (PAD_X + BORDER), FLEET_COLUMNS);
    for code in shell::language::codes() {
        let lang = Language::load(code, &PathBuf::from(bots::data_root()));
        let tiers = menu.tiers(&lang);
        let tier_w = tile_w(FIELD_W, tiers.shown.len());
        let ships = menu.ships(&lang);
        let names = ships.shown.iter().map(|n| (n, fleet_w));
        for (name, w) in names.chain(tiers.shown.iter().map(|n| (n, tier_w))) {
            let words = tile_words(&mut ui, &look, name, w);
            let lines = ui.layout(name, &words, Some(w)).lines.len();
            assert_eq!(lines, 1, "{code}: {name:?} on a tile {w} wide");
            assert!(words.size >= TILE_TEXT_MIN, "{code}: {name:?}");
        }
    }
    ui.finish();
}

#[test]
fn enter_on_play_starts_a_match_of_the_menus_choices() {
    let (mut ctx, look) = UiLook::context().expect("fonts");
    let mut menu = main_menu();
    ctx.set_focus(Some(first_focus(Screen::MainMenu)));
    assert!(menu_frame(&mut ctx, &look, &menu, Input::default()).is_empty());
    let inputs = menu_frame(&mut ctx, &look, &menu, enter());
    assert_eq!(inputs, [MenuInput::Play]);
    match menu.input(&rules(), MenuInput::Play) {
        Some(MenuAction::Play(choices)) => {
            assert_eq!(choices.ship, menu.picked_ship());
            assert!(!choices.watch);
        }
        other => panic!("Play gave {other:?}"),
    }
}

#[test]
fn a_click_on_play_or_quit_is_that_press() {
    let (mut ctx, look) = UiLook::context().expect("fonts");
    let mut menu = main_menu();
    let (play, quit) = play_and_quit();
    assert_eq!(click(&mut ctx, &look, &menu, play), [MenuInput::Play]);
    assert_eq!(click(&mut ctx, &look, &menu, quit), [MenuInput::Quit]);
    // The day's sinking, the whole row under Play.
    let daily = Vec2::new(play.x, play.y + MAIN_H * 0.5 + 8.0 + QUIET_H * 0.5);
    assert_eq!(click(&mut ctx, &look, &menu, daily), [MenuInput::Daily]);
    assert!(matches!(
        menu.input(&rules(), MenuInput::Daily),
        Some(MenuAction::PlayDaily)
    ));
    let online = Vec2::new(64.0 + MENU_W - BORDER - PAD_X - 20.0, play.y);
    assert_eq!(click(&mut ctx, &look, &menu, online), [MenuInput::Online]);
    assert!(matches!(
        menu.input(&rules(), MenuInput::Quit),
        Some(MenuAction::Quit)
    ));
}

#[test]
fn nothing_plays_while_her_sinking_is_worked_out() {
    let (mut ctx, look) = UiLook::context().expect("fonts");
    let mut menu = main_menu();
    menu.set_baking(&Language::english(), true);
    let (play, _) = play_and_quit();
    assert!(click(&mut ctx, &look, &menu, play).is_empty());
}

fn nav(left: bool, right: bool) -> Input {
    Input {
        nav: Nav {
            left,
            right,
            ..Nav::default()
        },
        ..Input::default()
    }
}

#[test]
fn a_selector_steps_its_list_with_left_and_right() {
    let (mut ctx, look) = UiLook::context().expect("fonts");
    let mut menu = main_menu();
    let counts = menu.seat_list().shown.len();
    assert!(counts > 1, "the ship takes more than one seat count");
    ctx.set_focus(Some(Id::new("menu.seats")));
    menu_frame(&mut ctx, &look, &menu, Input::default());
    let next = (menu.seats + 1) % counts;
    assert_eq!(
        menu_frame(&mut ctx, &look, &menu, nav(false, true)),
        [MenuInput::Seats(next)]
    );
    menu.input(&rules(), MenuInput::Seats(next));
    assert_eq!(menu.seats, next);
    let back = (next + counts - 1) % counts;
    assert_eq!(
        menu_frame(&mut ctx, &look, &menu, nav(true, false)),
        [MenuInput::Seats(back)]
    );
}

#[test]
fn the_whole_fleet_is_shown_and_a_click_picks_a_ship_outright() {
    let (mut ctx, look) = UiLook::context().expect("fonts");
    let mut menu = main_menu();
    let lang = Language::english();
    let ships = menu.ships(&lang).shown;
    assert!(ships.len() > 2, "the fleet has ships to pick");
    // The labels are the frame before last's.
    menu_frame(&mut ctx, &look, &menu, Input::default());
    menu_frame(&mut ctx, &look, &menu, Input::default());
    let labels = ctx.labels();
    let tile = |name: &str| {
        labels
            .iter()
            .find(|l| l.text == name)
            .unwrap_or_else(|| panic!("{name} shown"))
            .clone()
    };
    for name in &ships {
        assert!(tile(name).pressable, "{name} can be pressed");
    }
    // A ship two steps away, picked in one click.
    let far = (menu.ship + 2) % ships.len();
    let at = tile(&ships[far]).rect.center();
    assert_eq!(click(&mut ctx, &look, &menu, at), [MenuInput::Ship(far)]);
    menu.input(&rules(), MenuInput::Ship(far));
    assert_eq!(menu.ship, far);
    // The one picked, clicked again: nothing.
    assert!(click(&mut ctx, &look, &menu, at).is_empty());
}

#[test]
fn the_fleet_is_one_stop_for_the_keys_and_left_and_right_step_it() {
    let (mut ctx, look) = UiLook::context().expect("fonts");
    let mut menu = main_menu();
    let ships = menu.ships(&Language::english()).shown.len();
    ctx.set_focus(Some(Id::new("menu.ship")));
    menu_frame(&mut ctx, &look, &menu, Input::default());
    let next = (menu.ship + 1) % ships;
    assert_eq!(
        menu_frame(&mut ctx, &look, &menu, nav(false, true)),
        [MenuInput::Ship(next)]
    );
    menu.input(&rules(), MenuInput::Ship(next));
    // The focus follows the pick, so left steps back from where it went.
    menu_frame(&mut ctx, &look, &menu, Input::default());
    assert_eq!(ctx.focused(), Some(Id::new("menu.ship")));
    let back = (next + ships - 1) % ships;
    assert_eq!(
        menu_frame(&mut ctx, &look, &menu, nav(true, false)),
        [MenuInput::Ship(back)]
    );
    // Down from the fleet: the seats, past every other ship.
    let down = Input {
        nav: Nav {
            down: true,
            ..Nav::default()
        },
        ..Input::default()
    };
    menu_frame(&mut ctx, &look, &menu, down);
    assert_eq!(ctx.focused(), Some(Id::new("menu.seats")));
}

#[test]
fn a_click_picks_a_bot_tier() {
    let (mut ctx, look) = UiLook::context().expect("fonts");
    let menu = main_menu();
    let tiers = menu.tiers(&Language::english()).shown;
    let other = (menu.tier + 1) % tiers.len();
    menu_frame(&mut ctx, &look, &menu, Input::default());
    menu_frame(&mut ctx, &look, &menu, Input::default());
    let at = ctx
        .labels()
        .into_iter()
        .find(|l| l.text == tiers[other])
        .expect("the tier shown")
        .rect
        .center();
    assert_eq!(click(&mut ctx, &look, &menu, at), [MenuInput::Tier(other)]);
}

#[test]
fn the_rooms_match_is_the_hosts_to_change_and_the_guests_to_read() {
    use net::room_choices::RoomChoices;
    use net::room_roster::Player;
    use shell::room_screen::{RoomScreen, RoomShown};
    let (mut ctx, look) = UiLook::context().expect("fonts");
    let lang = Language::english();
    let menu = main_menu();
    let mut roster = net::RoomRoster {
        code: "KXRT".into(),
        players: vec![Player::new("Ada", true, false, false)],
        you: 0,
        choices: RoomChoices {
            ship: menu.picked_ship().to_string(),
            bot_tier: "normal".into(),
            seats: 4,
            ..RoomChoices::default()
        },
        ..net::RoomRoster::default()
    };
    let model = |roster: &net::RoomRoster| {
        let shown = RoomShown {
            roster,
            serial: 1,
            note: "",
            just_ended: false,
            beginning: false,
            heard_ms: 0,
            now_ms: 0,
        };
        RoomScreen::new().show(&shown, &lang).0
    };
    let host = model(&roster);
    let frame = |ctx: &mut UiContext, menu: Option<&MainMenu>, input: Input| {
        let mut ui = ctx.begin(SIZE, 1.0, input);
        let chosen = draw_room(&mut ui, &look, &lang, &host, menu);
        ui.finish();
        chosen
    };
    frame(&mut ctx, Some(&menu), Input::default());
    frame(&mut ctx, Some(&menu), Input::default());
    let screen = Rect::new(0.0, 0.0, SIZE[0] as f32, SIZE[1] as f32);
    for label in ctx.labels() {
        assert!(
            screen.contains(label.rect.center()),
            "{:?} off screen",
            label.text
        );
    }
    let tiers = menu.tiers(&lang).shown;
    let other = (menu.tier + 1) % tiers.len();
    let at = ctx
        .labels()
        .into_iter()
        .find(|l| l.text == tiers[other])
        .expect("the tier shown")
        .rect
        .center();
    let over = |down| Input {
        mouse: Some(at),
        mouse_down: down,
        ..Input::default()
    };
    assert!(frame(&mut ctx, Some(&menu), over(false)).is_none());
    assert!(frame(&mut ctx, Some(&menu), over(true)).is_none());
    assert_eq!(
        frame(&mut ctx, Some(&menu), over(false)),
        Some(RoomInput::Choose(MenuInput::Tier(other)))
    );

    roster.you = 1;
    roster.players.push(Player::new("Bea", false, false, false));
    let guest = model(&roster);
    assert!(!guest.choosing);
    for _ in 0..2 {
        let mut ui = ctx.begin(SIZE, 1.0, Input::default());
        draw_room(&mut ui, &look, &lang, &guest, None);
        ui.finish();
    }
    let labels: Vec<String> = ctx.labels().into_iter().map(|l| l.text).collect();
    for (name, value) in &guest.choices {
        assert!(
            labels.contains(name) && labels.contains(value),
            "{name}: {value}"
        );
    }
    assert!(!labels.contains(&tiers[other]), "no fields for a guest");
}

#[test]
fn the_fold_is_an_input() {
    let (mut ctx, look) = UiLook::context().expect("fonts");
    let mut menu = main_menu();
    ctx.set_focus(Some(Id::new("menu.fold")));
    menu_frame(&mut ctx, &look, &menu, Input::default());
    assert_eq!(
        menu_frame(&mut ctx, &look, &menu, enter()),
        [MenuInput::Fold]
    );
    menu.input(&rules(), MenuInput::Fold);
    assert!(menu.custom_open);
}

#[test]
fn the_seed_takes_what_is_typed_while_it_has_the_focus() {
    let (mut ctx, look) = UiLook::context().expect("fonts");
    let mut menu = main_menu();
    menu.custom_open = true;
    menu.seed = "17".into();
    let lang = Language::english();
    let typed = |text: &str, backspace| MenuView {
        typed: Typed {
            text: text.into(),
            backspace,
        },
        ..MenuView::default()
    };
    let frame = |ctx: &mut UiContext, view: &MenuView| {
        let mut ui = ctx.begin(SIZE, 1.0, Input::default());
        let inputs = draw_main_menu(&mut ui, &look, &lang, &menu, view);
        ui.finish();
        inputs
    };
    assert!(
        frame(&mut ctx, &typed("0", false)).is_empty(),
        "nothing typed in without the focus"
    );
    ctx.set_focus(Some(Id::new("menu.seed")));
    assert_eq!(
        frame(&mut ctx, &typed("01", false)),
        [MenuInput::Seed("1701".into())]
    );
    assert_eq!(
        frame(&mut ctx, &typed("", true)),
        [MenuInput::Seed("1".into())]
    );
}

fn pause_frame(ctx: &mut UiContext, look: &UiLook, input: Input) -> Option<PauseChoice> {
    let lang = Language::english();
    let keys = KeyWords::keyboard(&lang);
    let seats = Seats::offline();
    let model = pause_menu::model(&Words::new(&lang, &keys, &seats), false);
    let mut ui = ctx.begin(SIZE, 1.0, input);
    let choice = draw_pause(&mut ui, look, &lang, &model);
    ui.finish();
    choice
}

#[test]
fn the_pause_resumes_on_enter_or_back_and_goes_down_its_buttons() {
    let (mut ctx, look) = UiLook::context().expect("fonts");
    ctx.set_focus(Some(first_focus(Screen::Pause)));
    assert_eq!(pause_frame(&mut ctx, &look, Input::default()), None);
    let choice = pause_frame(&mut ctx, &look, enter());
    assert_eq!(choice, Some(PauseChoice::Resume));
    assert_eq!(pause_menu::choose(PauseChoice::Resume), PauseAction::Resume);
    let back = Input {
        nav: Nav {
            back: true,
            ..Nav::default()
        },
        ..Input::default()
    };
    assert_eq!(
        pause_frame(&mut ctx, &look, back),
        Some(PauseChoice::Resume)
    );
    // Down to Settings, then Enter.
    let down = Input {
        nav: Nav {
            down: true,
            ..Nav::default()
        },
        ..Input::default()
    };
    assert_eq!(pause_frame(&mut ctx, &look, down), None);
    assert_eq!(
        pause_frame(&mut ctx, &look, enter()),
        Some(PauseChoice::Settings)
    );
    assert_eq!(
        pause_menu::choose(PauseChoice::Settings),
        PauseAction::OpenSettings
    );
}

fn settings_frame(
    ctx: &mut UiContext,
    look: &UiLook,
    menu: &SettingsMenu,
    settings: &GameSettings,
    input: Input,
) -> Option<SettingsInput> {
    let lang = Language::english();
    let controls = menu.controls(
        &lang,
        settings,
        &|a| a.name().to_uppercase(),
        &|a| key_title(a).to_string(),
        &|a| a.name().to_uppercase(),
    );
    let mut ui = ctx.begin(SIZE, 1.0, input);
    let scroll = (&mut PageScroll::default(), 0.0);
    let change = draw_settings(&mut ui, look, &lang, menu, &controls, scroll);
    ui.finish();
    change
}

#[test]
fn the_settings_answer_back_tabs_and_toggles() {
    let (mut ctx, look) = UiLook::context().expect("fonts");
    let mut settings = GameSettings::default();
    let mut menu = SettingsMenu::open(0);
    ctx.set_focus(Some(first_focus(Screen::Settings)));
    assert_eq!(
        settings_frame(&mut ctx, &look, &menu, &settings, Input::default()),
        None
    );
    let back = settings_frame(&mut ctx, &look, &menu, &settings, enter());
    assert_eq!(back, Some(SettingsInput::Back));
    assert_eq!(
        menu.input(&mut settings, SettingsInput::Back),
        Some(SettingsAction::Close)
    );

    ctx.set_focus(Some(Id::new("settings.tab").with(4)));
    settings_frame(&mut ctx, &look, &menu, &settings, Input::default());
    let page = settings_frame(&mut ctx, &look, &menu, &settings, enter());
    assert_eq!(page, Some(SettingsInput::Page(4)));
    menu.input(&mut settings, SettingsInput::Page(4));
    assert_eq!(menu.page, 4);

    ctx.set_focus(Some(setting_id(Setting::Vsync)));
    settings_frame(&mut ctx, &look, &menu, &settings, Input::default());
    let flip = settings_frame(&mut ctx, &look, &menu, &settings, enter());
    assert_eq!(
        flip,
        Some(SettingsInput::Toggle(Setting::Vsync, !settings.vsync))
    );
    let was = settings.vsync;
    menu.input(&mut settings, flip.unwrap());
    assert_eq!(settings.vsync, !was);

    ctx.set_focus(Some(setting_id(Setting::Window)));
    settings_frame(&mut ctx, &look, &menu, &settings, Input::default());
    let right = Input {
        nav: Nav {
            right: true,
            ..Nav::default()
        },
        ..Input::default()
    };
    let window = settings_frame(&mut ctx, &look, &menu, &settings, right);
    assert!(matches!(
        window,
        Some(SettingsInput::List(Setting::Window, _))
    ));
    assert_eq!(
        menu.input(&mut settings, window.unwrap()),
        Some(SettingsAction::Apply { window: true })
    );
}

#[test]
fn a_key_row_pressed_listens_for_its_key() {
    let (mut ctx, look) = UiLook::context().expect("fonts");
    let mut settings = GameSettings::default();
    let mut menu = SettingsMenu::open(2);
    ctx.set_focus(Some(Id::new("settings.key.jump")));
    settings_frame(&mut ctx, &look, &menu, &settings, Input::default());
    let listen = settings_frame(&mut ctx, &look, &menu, &settings, enter());
    assert_eq!(listen, Some(SettingsInput::Listen(Action::Jump)));
    assert_eq!(
        menu.input(&mut settings, listen.unwrap()),
        Some(SettingsAction::Listen(Action::Jump))
    );
    assert_eq!(menu.rebinding, Some(Action::Jump));
}

#[test]
fn every_key_and_button_is_said_whole_in_its_field_beside_its_name_in_every_language() {
    let (mut ctx, look) = UiLook::context().expect("fonts");
    let root = std::path::PathBuf::from(bots::data_root());
    let settings = GameSettings::default();
    let half = (700.0 - 2.0 * (PAD_X + BORDER) - 18.0) * 0.5;
    let mut ui = ctx.begin(SIZE, 1.0, Input::default());
    let mut rows = 0;
    for code in shell::language::codes() {
        let lang = Language::load(code, &root);
        let keys =
            crate::bindings::KeyBindings::new().words(&lang, &crate::bindings::Marks::default());
        for family in [
            shoal_app::PadFamily::Xbox,
            shoal_app::PadFamily::PlayStation,
        ] {
            let buttons = crate::pad::PadBindings::default().words(&lang, family);
            for page in [2, 3] {
                let mut menu = SettingsMenu::open(page);
                menu.rebinding = Some(Action::Jump);
                let controls = menu.controls(
                    &lang,
                    &settings,
                    &|a| keys.both(a).to_string(),
                    &|a| lang.t(key_title(a)),
                    &|a| buttons.both(a).to_string(),
                );
                let field = key_field_w(&mut ui, &look, &lang, &controls, half);
                for control in &controls {
                    let Control::Key {
                        title,
                        said,
                        waiting,
                        ..
                    } = control
                    else {
                        continue;
                    };
                    rows += 1;
                    let size = key_word_size(&mut ui, &look, said, field);
                    let wide = ui.measure(said, &look.button(size).text, None).x;
                    assert!(
                        wide <= field - KEY_ROOM + 0.5,
                        "{code}: {said:?} is {wide} in a field of {field}"
                    );
                    // Only a row's wait or its two ways in are ever said smaller, and never small.
                    let least = match (*waiting, said.contains(" / ")) {
                        (true, _) => 13.0,
                        (false, true) => 14.0,
                        (false, false) => KEY_WORD,
                    };
                    assert!(size >= least, "{code}: {said:?} at {size} in {field}");
                    let named = ui.measure(title, &look.choice_name(), None).x;
                    assert!(
                        named <= half - field - 8.0 + 0.5,
                        "{code}: {title:?} is {named} beside a field of {field}"
                    );
                }
            }
        }
    }
    assert!(rows > 150, "{rows} rows");
    ui.finish();
}

#[test]
fn every_settings_page_stands_inside_the_smallest_screen_in_every_language() {
    let (mut ctx, look) = UiLook::context().expect("fonts");
    let root = std::path::PathBuf::from(bots::data_root());
    let [wide, tall] = crate::ui_look::ROOM;
    let mut ui = ctx.begin([wide as u32, tall as u32], 1.0, Input::default());
    let mut pages = 0;
    for code in shell::language::codes() {
        let lang = Language::load(code, &root);
        // Each preset says itself in a hint of its own length under its row.
        for quality in 0..drawing::graphics_quality::ROWS.len() as i32 {
            let settings = GameSettings {
                quality,
                ..GameSettings::default()
            };
            for page in 0..settings_menu::PAGES.len() {
                let controls = SettingsMenu::open(page).controls(
                    &lang,
                    &settings,
                    &|_| String::new(),
                    &|_| String::new(),
                    &|_| String::new(),
                );
                let (rows, foot) = language_apart(&controls);
                let room = settings_room(&mut ui, &look, rows, foot.is_some());
                pages += 1;
                assert!(
                    room.outer.y <= tall - 2.0 * SETTINGS_EDGE && room.outer.x <= wide,
                    "{code}, preset {quality}, page {page}: {:?} in {wide} by {tall}",
                    room.outer
                );
                // The keys' two columns do not scroll: all of them are shown.
                assert!(
                    !room.keys || room.page_h == room.rows_h,
                    "{code}, page {page}"
                );
                assert!(
                    room.page_h >= room.rows_h.min(3.0 * CHOICE),
                    "{code}, page {page}"
                );
            }
        }
    }
    assert!(pages >= 75, "{pages} pages");
    ui.finish();
}

#[test]
fn the_online_menu_stands_inside_the_smallest_screen_whatever_it_says_in_every_language() {
    use shell::online_link::{refusal, AWAY, LOST, NO_CONNECTION, NO_DATA, REFUSALS};
    let (mut ctx, look) = UiLook::context().expect("fonts");
    let root = PathBuf::from(bots::data_root());
    let rules = net::ServerRules::load_default(&bots::data_root()).expect("the server's rules");
    let [wide, tall] = crate::ui_look::ROOM;
    let mut said = 0;
    for code in shell::language::codes() {
        let lang = Language::load(code, &root);
        let view = OnlineView {
            rule: shell::online_menu::OnlineMenu::rule(&rules, &lang),
            ..OnlineView::default()
        };
        let notes = (0..=REFUSALS.len() as i32).map(|reason| refusal(&lang, reason));
        let others = [NO_DATA, NO_CONNECTION, LOST, AWAY].map(|note| lang.t(note));
        for note in notes.chain(others) {
            let mut menu = shell::online_menu::OnlineMenu::new("", "Ada");
            menu.open(&note, "ABCDEF");
            // The labels are the frame before last's.
            for _ in 0..2 {
                let mut ui = ctx.begin([wide as u32, tall as u32], 1.0, Input::default());
                draw_online(&mut ui, &look, &lang, &menu, &view);
                ui.finish();
            }
            let labels = ctx.labels();
            assert!(
                labels.iter().any(|label| label.text == note),
                "{code}: {note}"
            );
            for label in labels {
                let r = label.rect;
                assert!(
                    r.x >= 0.0 && r.y >= 0.0 && r.right() <= wide && r.bottom() <= tall,
                    "{code}, {note:?}: {:?} at {r:?}",
                    label.text
                );
                let button = ctx.measure(&label.text, &look.button(21.0).text, None).x;
                assert!(
                    !label.pressable || button <= r.w,
                    "{code}: {:?} is {button} in {r:?}",
                    label.text
                );
            }
            said += 1;
        }
    }
    assert!(said >= 5 * 24, "{said} said");
}

#[test]
fn a_settings_page_taller_than_the_screen_scrolls_by_the_wheel_and_after_the_focus() {
    let (mut ctx, look) = UiLook::context().expect("fonts");
    let lang = Language::english();
    let settings = GameSettings::default();
    let menu = SettingsMenu::open(1);
    let controls = menu.controls(
        &lang,
        &settings,
        &|_| String::new(),
        &|_| String::new(),
        &|_| String::new(),
    );
    let (rows, foot) = language_apart(&controls);
    // Lower than the smallest screen, as a page with rows to come would be on it.
    const LOW: [u32; 2] = [1280, 560];
    let mut scroll = PageScroll::default();
    let frame = |ctx: &mut UiContext, scroll: &mut PageScroll, wheel: f32| {
        let mut ui = ctx.begin(LOW, 1.0, Input::default());
        let room = settings_room(&mut ui, &look, rows, foot.is_some());
        draw_settings(&mut ui, &look, &lang, &menu, &controls, (scroll, wheel));
        ui.finish();
        room
    };
    let room = frame(&mut ctx, &mut scroll, 0.0);
    let most = room.rows_h - room.page_h;
    assert!(
        most > CHOICE,
        "the page is {} of {}",
        room.page_h,
        room.rows_h
    );
    assert!(
        room.outer.y <= LOW[1] as f32 - 2.0 * SETTINGS_EDGE,
        "{:?}",
        room.outer
    );
    assert_eq!(scroll.at, 0.0);

    frame(&mut ctx, &mut scroll, -1.0);
    assert_eq!(scroll.at, CHOICE, "a notch of the wheel is a row");
    frame(&mut ctx, &mut scroll, -100.0);
    assert_eq!(scroll.at, most, "and it stops at the last row");
    frame(&mut ctx, &mut scroll, 100.0);
    assert_eq!(scroll.at, 0.0);

    // The focus on the last row brings it into view, and the wheel is free again after.
    ctx.set_focus(control_id(rows.last().expect("rows")));
    frame(&mut ctx, &mut scroll, 0.0);
    assert_eq!(scroll.at, most);
    frame(&mut ctx, &mut scroll, 1.0);
    assert_eq!(
        scroll.at,
        most - CHOICE,
        "the focus does not hold the wheel"
    );
    ctx.set_focus(control_id(&rows[0]));
    frame(&mut ctx, &mut scroll, 0.0);
    assert_eq!(scroll.at, 0.0);

    // Another page starts from its top.
    scroll.at = 30.0;
    let other = SettingsMenu::open(4);
    let controls = other.controls(
        &lang,
        &settings,
        &|_| String::new(),
        &|_| String::new(),
        &|_| String::new(),
    );
    let mut ui = ctx.begin(LOW, 1.0, Input::default());
    draw_settings(&mut ui, &look, &lang, &other, &controls, (&mut scroll, 0.0));
    ui.finish();
    assert_eq!((scroll.at, scroll.page), (0.0, 4));
}

#[test]
fn a_scrolled_view_moves_the_least_that_shows_a_row() {
    assert_eq!(into_view(0.0, (0.0, 40.0), 200.0), 0.0);
    assert_eq!(into_view(0.0, (180.0, 220.0), 200.0), 20.0);
    assert_eq!(into_view(120.0, (80.0, 120.0), 200.0), 80.0);
    assert_eq!(into_view(120.0, (160.0, 200.0), 200.0), 120.0);
}

#[test]
fn every_settings_title_is_said_on_one_line_in_its_column_in_every_language() {
    let (mut ctx, look) = UiLook::context().expect("fonts");
    let root = std::path::PathBuf::from(bots::data_root());
    let settings = GameSettings::default();
    let mut ui = ctx.begin(SIZE, 1.0, Input::default());
    let (mut rows, mut smaller) = (0, 0);
    for code in shell::language::codes() {
        let lang = Language::load(code, &root);
        for page in [0, 1, 4] {
            let controls = SettingsMenu::open(page).controls(
                &lang,
                &settings,
                &|_| String::new(),
                &|_| String::new(),
                &|_| String::new(),
            );
            for control in &controls {
                let (Control::Slider { name, .. }
                | Control::Toggle { name, .. }
                | Control::List { name, .. }) = control
                else {
                    continue;
                };
                rows += 1;
                let style = row_name_style(&mut ui, &look, name);
                let wide = ui.measure(name, &style, None).x;
                assert!(wide <= NAME_W + 0.5, "{code}: {name:?} is {wide}");
                assert!(style.size >= 15.0, "{code}: {name:?} at {}", style.size);
                smaller += usize::from(style.size < look.choice_name().size);
            }
        }
    }
    assert!(rows > 100, "{rows} rows");
    assert!(smaller > 0, "none was too long: the test measures nothing");
    ui.finish();
}

#[test]
fn every_settings_list_holds_its_longest_word_on_one_line_in_every_language() {
    let (mut ctx, look) = UiLook::context().expect("fonts");
    let root = std::path::PathBuf::from(bots::data_root());
    let settings = GameSettings::default();
    let room = 700.0 - 2.0 * (PAD_X + BORDER) - 240.0 - 12.0;
    let mut ui = ctx.begin(SIZE, 1.0, Input::default());
    let mut lists = 0;
    for code in shell::language::codes() {
        let lang = Language::load(code, &root);
        for page in 0..shell::settings_menu::PAGES.len() {
            let menu = SettingsMenu::open(page);
            let said = |a: Action| a.to_string();
            let controls = menu.controls(&lang, &settings, &said, &said, &said);
            for control in &controls {
                let Control::List { name, shown, .. } = control else {
                    continue;
                };
                lists += 1;
                let field = list_field_w(&mut ui, &look, shown, room);
                for word in shown {
                    let wide = ui.measure(word, &look.menu(18.0), None).x;
                    assert!(
                        wide <= field - 70.0,
                        "{code}: {name}: {word:?} is {wide} in a field of {field}"
                    );
                }
            }
        }
    }
    ui.finish();
    assert!(lists >= 5 * 6, "{lists} lists");
}

#[test]
fn a_click_on_the_replays_timeline_asks_for_its_moment() {
    let (mut ctx, look) = UiLook::context().expect("fonts");
    let lang = Language::english();
    let plate = ReplayPlate {
        clock: "00:10.0 / 01:40.0".into(),
        seat: "Through your own eyes".into(),
        result: String::new(),
        hints: String::new(),
        play: "Pause".into(),
        pace: "1×".into(),
        ticks: (300, 3000),
        eyes: 3,
    };
    let (w, h) = (SIZE[0] as f32, SIZE[1] as f32);
    let outer = Rect::new(
        (w - 660.0) * 0.5,
        h - 20.0 - REPLAY_PLATE_H,
        660.0,
        REPLAY_PLATE_H,
    );
    let line = replay_timeline(outer.inset_xy(28.0, 16.0));
    let mut click = |x: f32| {
        let at = Vec2::new(x, line.y + 2.0);
        let mut pressed = None;
        for down in [false, true, false] {
            let input = Input {
                mouse: Some(at),
                mouse_down: down,
                ..Input::default()
            };
            let mut ui = ctx.begin(SIZE, 1.0, input);
            pressed = pressed.or(draw_replay_plate(&mut ui, &look, &lang, &plate));
            ui.finish();
        }
        pressed
    };
    let wanted = |tick| Some(ReplayPress::Seek { tick, seat: 3 });
    assert_eq!(click(line.x + line.w * 0.75), wanted(2250));
    assert_eq!(click(line.x - 3.0), wanted(0));
    assert_eq!(click(line.right() + 3.0), wanted(3000));
}

#[test]
fn the_menus_quiet_buttons_hold_their_words_in_every_language() {
    let (mut ctx, look) = UiLook::context().expect("fonts");
    let root = std::path::PathBuf::from(bots::data_root());
    let row = Rect::new(80.0, 800.0, 414.0, 34.0);
    for code in ["en", "fr", "es", "de", "it"] {
        let lang = Language::load(code, &root);
        let said = ["Replays", "Logbook", "Settings", "Credits", "Quit"].map(|w| lang.t(w));
        let mut ui = ctx.begin(SIZE, 1.0, Input::default());
        let (style, cells) = fitted(&mut ui, &look, row, &said);
        for (cell, word) in cells.iter().zip(&said) {
            let wide = ui.measure(word, &style.text, None).x;
            assert!(
                cell.w >= wide + 12.0,
                "{code}: {word} in {} of {wide}",
                cell.w
            );
        }
        ui.finish();
        let last = cells.last().unwrap();
        assert!(
            (last.right() - row.right()).abs() < 0.01,
            "{code}: the row is filled"
        );
        assert!(cells.windows(2).all(|pair| pair[1].x > pair[0].right()));
    }
}

#[test]
fn the_credits_scroll_and_go_back() {
    let (mut ctx, look) = UiLook::context().expect("fonts");
    let lang = Language::english();
    let lines: Vec<(Kind, String)> = (0..80)
        .map(|i| (Kind::Paragraph, format!("Line {i} of the register")))
        .collect();
    let mut scroll = 0.0;
    let down = Input {
        nav: Nav {
            down: true,
            ..Nav::default()
        },
        ..Input::default()
    };
    let mut ui = ctx.begin(SIZE, 1.0, down);
    assert!(!draw_credits(
        &mut ui,
        &look,
        &lang,
        ("Credits", &lines),
        &mut scroll
    ));
    ui.finish();
    assert!(scroll > 0.0);
    let back = Input {
        nav: Nav {
            back: true,
            ..Nav::default()
        },
        ..Input::default()
    };
    let mut ui = ctx.begin(SIZE, 1.0, back);
    assert!(draw_credits(
        &mut ui,
        &look,
        &lang,
        ("Credits", &lines),
        &mut scroll
    ));
    ui.finish();
}

#[test]
fn every_key_has_a_title() {
    for action in shell::keys::ACTIONS {
        assert!(!key_title(action).is_empty(), "{action}");
    }
}
