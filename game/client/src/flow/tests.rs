use super::system::PHOTOS_FOLDER;
use super::*;
use crate::match_order::{At, Kind, Recording};
use crate::online::{Phase, SessionShown};
use drawing::dusk::TimeOfDay;
use net::room_choices::RoomChoices;
use shell::keys::Action;
use shell::lessons::Lesson;
use shell::logbook::{Entry, Played};
use shell::match_results::{OutModel, ResultsModel, WinModel, PRESS_GUARD};
use shell::online_link::{self, Ask};
use shell::settings_menu::Setting;

pub(crate) fn temp_folder(name: &str) -> PathBuf {
    let folder =
        std::env::temp_dir().join(format!("last_one_dry-flow-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    folder
}

pub(crate) fn flow(folder: &Path) -> Flow {
    Flow::new(Setup {
        data_root: PathBuf::from(bots::data_root()),
        settings_folder: folder.to_path_buf(),
        photos: photos_folder(folder),
        credits: credits_register(),
        seed: 1701,
        system_language: String::new(),
    })
    .expect("the flow")
}

fn has(effects: &[Effect], wanted: fn(&Effect) -> bool) -> bool {
    effects.iter().any(wanted)
}

fn asks(effects: &[Effect], wanted: Control) -> bool {
    effects
        .iter()
        .any(|e| matches!(e, Effect::Control(control) if *control == wanted))
}

fn started(effects: &[Effect]) -> (Arc<MatchConfig>, i32) {
    effects
        .iter()
        .find_map(|effect| match effect {
            Effect::StartMatch(order) => Some((Arc::clone(order.config()), order.local_seat())),
            _ => None,
        })
        .expect("a match started")
}

pub(crate) fn over() -> Ending {
    Ending {
        over: true,
        out_due: false,
        out: None,
        results: Some(Arc::new(ResultsModel {
            title: "You were the last one dry".into(),
            headings: vec!["Place".into()],
            rows: Vec::new(),
            fate: String::new(),
            session: None,
            hint: String::new(),
        })),
        ..Ending::default()
    }
}

#[test]
fn the_intro_gives_way_to_the_menu_once() {
    let folder = temp_folder("intro");
    let mut flow = flow(&folder);
    let film = Film::load(|c, at| flow.struck_config(c, at)).expect("the intro");
    let effects = flow.play_intro(film);
    assert_eq!(flow.state(), State::Intro);
    let shown = effects.iter().find_map(Effect::shown).expect("her ship");
    assert_eq!(shown.ship.resource_name, "titanic");
    assert!(!flow.in_match(), "no HUD over it");
    assert!(flow.press(Press::PauseKey).is_empty(), "nothing to pause");
    assert!(
        ahead(&flow.update(5.0, None)).is_none(),
        "the menu's bake waits"
    );

    let effects = flow.press(Press::SkipIntro);
    assert_eq!(flow.state(), State::Menu);
    assert!(has(&effects, |e| matches!(e, Effect::StopMatch)));
    assert!(has(&effects, |e| matches!(e, Effect::GrabCursor(false))));
    assert!(has(&effects, |e| matches!(e, Effect::ShowShip(_))));
    assert!(flow.press(Press::SkipIntro).is_empty(), "over already");
    assert!(
        ahead(&flow.update(10.0, None)).is_some(),
        "Play's bake begun"
    );
    let _ = std::fs::remove_dir_all(&folder);
}

fn ahead(effects: &[Effect]) -> Option<Arc<MatchConfig>> {
    effects.iter().find_map(|effect| match effect {
        Effect::BakeAhead(config) => Some(Arc::clone(config)),
        _ => None,
    })
}

/// ADR 0090.
#[test]
fn a_ship_the_menu_listed_is_the_one_her_matches_are_made_of() {
    let folder = temp_folder("fleet");
    let mut flow = flow(&folder);
    let count = flow.menu().ships(flow.lang()).shown.len();
    assert!(count > 1, "a fleet of several");
    let mut now = 1.0;
    for ship in 0..count {
        flow.update(now, None);
        flow.press(Press::Menu(MenuInput::Ship(ship)));
        let listed = Arc::clone(flow.menu().picked_layout().expect("she reads"));
        let shown = flow.menu_ship().first().and_then(Effect::shown).cloned();
        let shown = shown.expect("the menu's ship");
        assert!(
            Arc::ptr_eq(&shown.ship, &listed),
            "{}: the menu's ship read again",
            listed.resource_name
        );
        let mut argued = MatchChoices::new();
        argued.ship = listed.resource_name.clone();
        argued.seed_text = "7".into();
        let argued = flow.config_over(&argued).expect("a match of her");
        assert!(Arc::ptr_eq(&argued.ship, &listed), "the match argued");
        now += 1.0;
    }
    flow.update(now, None);
    let listed = Arc::clone(flow.menu().picked_layout().expect("she reads"));
    let (played, _) = started(&flow.press(Press::Menu(MenuInput::Play)));
    assert!(Arc::ptr_eq(&played.ship, &listed), "the match Play makes");
    let _ = std::fs::remove_dir_all(folder);
}

/// ADR 0088: what never touches her sinking bakes nothing anew.
#[test]
fn the_sinking_of_the_match_play_makes_is_baked_ahead() {
    let folder = temp_folder("ahead");
    let mut flow = flow(&folder);
    assert!(ahead(&flow.update(AHEAD_SETTLES * 0.5, None)).is_none());
    let first = ahead(&flow.update(AHEAD_SETTLES, None)).expect("the menu's own match");
    assert!(first.choosing().is_some(), "its rule begun");
    assert!(ahead(&flow.update(1.0, None)).is_none(), "once");

    // Another ship picked: hers once she has stood picked, on the seed still to be drawn.
    let tug = flow
        .menu()
        .ships(flow.lang())
        .shown
        .iter()
        .position(|name| name.to_lowercase().contains("tug"))
        .expect("the tug in the fleet");
    let mut now = 2.0;
    flow.update(now, None);
    flow.press(Press::Menu(MenuInput::Ship(tug)));
    assert!(ahead(&flow.update(now + AHEAD_SETTLES * 0.5, None)).is_none());
    now += AHEAD_SETTLES;
    let hers = ahead(&flow.update(now, None)).expect("the tug's");
    assert_eq!(
        hers.ship.resource_name,
        flow.menu().picked_layout().unwrap().resource_name
    );
    assert_eq!(hers.match_seed, first.match_seed, "no seed drawn yet");
    flow.press(Press::Menu(MenuInput::Bonuses(false)));
    now += AHEAD_SETTLES;
    assert!(
        ahead(&flow.update(now, None)).is_none(),
        "bonuses never touch her sinking"
    );

    // A seed typed is baked for as typed; blank again, the next to be drawn.
    flow.press(Press::Menu(MenuInput::Seed("77".into())));
    now += AHEAD_SETTLES;
    let typed = ahead(&flow.update(now, None)).expect("the seed typed");
    assert_eq!(typed.match_seed, 77);
    flow.press(Press::Menu(MenuInput::Seed(String::new())));
    now += AHEAD_SETTLES;
    let hers = ahead(&flow.update(now, None)).expect("the seed blank again");
    assert_eq!(hers.match_seed, first.match_seed);

    // Play: the match made shares the rule baked ahead.
    let (config, _) = started(&flow.press(Press::Menu(MenuInput::Play)));
    assert_eq!(config.match_seed, hers.match_seed, "the seed baked for");
    assert!(config.same_sinking(Some(&hers)), "one rule, baked once");
    assert!(!config.same_sinking(Some(&typed)));

    // Behind the results, Play again's: the next seed's.
    flow.made(Ok(()));
    now += 60.0;
    assert!(ahead(&flow.update(now, Some(&over()))).is_none());
    now += AHEAD_SETTLES.max(PRESS_GUARD);
    let next = ahead(&flow.update(now, Some(&over()))).expect("Play again's");
    assert_ne!(next.match_seed, config.match_seed);
    let (again, _) = started(&flow.press(Press::Results(ResultsPress::Again)));
    assert!(again.same_sinking(Some(&next)));
}

#[test]
fn the_pauses_menu_and_quit_are_asked_again_before_they_go() {
    let folder = temp_folder("leave_asked");
    let mut flow = flow(&folder);
    flow.update(0.0, None);
    flow.press(Press::Menu(MenuInput::Play));
    flow.made(Ok(()));
    assert!(flow.press(Press::AskLeave(PauseChoice::Menu)).is_empty());
    assert_eq!(flow.asking(), None, "nothing to leave while playing");
    flow.press(Press::PauseKey);

    assert!(flow.press(Press::AskLeave(PauseChoice::Resume)).is_empty());
    assert_eq!(flow.asking(), None, "only what leaves is asked");
    assert!(flow.press(Press::AskLeave(PauseChoice::Menu)).is_empty());
    assert_eq!(flow.asking(), Some(PauseChoice::Menu));
    assert_eq!(flow.state(), State::Paused, "still paused, the match kept");
    assert!(flow.press(Press::Stay).is_empty());
    assert_eq!((flow.asking(), flow.state()), (None, State::Paused));

    flow.press(Press::AskLeave(PauseChoice::Quit));
    assert_eq!(flow.asking(), Some(PauseChoice::Quit));
    let effects = flow.press(Press::Pause(PauseChoice::Quit));
    assert!(has(&effects, |e| matches!(e, Effect::Quit)));
    assert_eq!(flow.asking(), None);

    flow.press(Press::AskLeave(PauseChoice::Menu));
    flow.press(Press::Pause(PauseChoice::Menu));
    assert_eq!((flow.asking(), flow.state()), (None, State::Menu));
}

#[test]
fn the_hints_name_the_stick_that_walks_once_the_sticks_are_swapped() {
    let folder = temp_folder("sticks");
    let mut flow = flow(&folder);
    flow.in_hand(Some(shoal_app::PadFamily::Xbox));
    assert_eq!(flow.keys().word(Action::MoveUp), "Left stick");
    flow.press(Press::Menu(MenuInput::Settings));
    flow.press(Press::Settings(SettingsInput::Toggle(
        Setting::SwapSticks,
        true,
    )));
    assert_eq!(flow.keys().word(Action::MoveUp), "Right stick", "at once");
    let seats = shell::Seats::offline();
    let tip = shell::Words::new(flow.lang(), flow.keys(), &seats).lesson(Lesson::Walk);
    assert_eq!(tip, "Right stick to walk, left stick to look around");
    flow.in_hand(None);
    assert_eq!(
        flow.keys().word(Action::MoveUp),
        "W",
        "the keys are not the sticks"
    );
    flow.press(Press::Settings(SettingsInput::Back));
    assert!(GameSettings::read(&folder.join("settings.json")).swap_sticks);
}

#[test]
fn the_tip_to_swim_goes_once_the_seat_is_out_and_other_eyes_are_looked_through() {
    use sim::player_state::PlayerBody;
    use sim::snapshot_field::{field, SnapValue};

    let folder = temp_folder("tip_out");
    let mut flow = flow(&folder);
    flow.update(0.0, None);
    flow.press(Press::Menu(MenuInput::Play));
    flow.made(Ok(()));
    let config = bots::config("tug", 1701, 4);
    let runner = sim::match_args::RunMatch::bots_only(&config);
    let game = crate::match_loop::MatchLoop::of(runner, 0, Arc::default(), None);
    let mut shown = game.shown();
    let mut see = |tick: i32, out: bool, eyes: i32| {
        let snapshot = Arc::make_mut(&mut shown.now.snapshot);
        let mut seats = field(snapshot, "seats").as_records().to_vec();
        let me = Arc::make_mut(&mut seats[0]);
        me.insert("out".into(), SnapValue::Bool(out));
        me.insert("state".into(), SnapValue::Int(PlayerBody::Swimming as i32));
        snapshot.insert("seats".into(), SnapValue::Records(Arc::new(seats)));
        snapshot.insert("tick".into(), SnapValue::Int(tick));
        shown.now.eyes = eyes;
        flow.teach(&shown);
        flow.lesson().map(|(words, _)| words)
    };
    let start = config.countdown_ticks + 1;
    let tip = see(start, false, 0).expect("the tip");
    assert!(tip.starts_with("The cold is killing you"), "{tip}");
    assert_eq!(see(start + 1, true, 2), None, "through another's eyes");
    assert_eq!(see(start + 2, true, -1), None, "in the free camera");
}

#[test]
fn a_pad_pulled_out_pauses_a_match_being_played_and_says_why() {
    let folder = temp_folder("pad_lost");
    let mut flow = flow(&folder);
    flow.update(0.0, None);
    assert!(flow.pad_lost().is_empty(), "the menu has nothing to pause");
    assert_eq!(flow.state(), State::Menu);
    flow.press(Press::Menu(MenuInput::Play));
    flow.made(Ok(()));

    let effects = flow.pad_lost();
    assert_eq!(flow.state(), State::Paused);
    assert!(asks(&effects, Control::Pause(true)));
    assert!(has(&effects, |e| matches!(e, Effect::GrabCursor(false))));
    assert_eq!(flow.pause_model().title, "Gamepad disconnected");
    assert!(flow.pad_lost().is_empty(), "paused already");
    assert_eq!(flow.pause_model().title, "Gamepad disconnected");

    // Resumed and paused by its key, the pause is the plain one again.
    flow.press(Press::Pause(PauseChoice::Resume));
    assert_eq!(flow.state(), State::Playing);
    flow.press(Press::PauseKey);
    assert_eq!(flow.pause_model().title, "Paused");
}

#[test]
fn the_photo_mode_opens_from_the_pause_takes_pictures_and_goes_back() {
    let folder = temp_folder("photo");
    let mut flow = flow(&folder);
    flow.update(0.0, None);
    flow.press(Press::Menu(MenuInput::Play));
    flow.made(Ok(()));
    assert!(flow.press(Press::Shutter).is_empty(), "no shutter in play");
    flow.press(Press::PauseKey);
    assert!(flow.pause_model().photo);

    let effects = flow.press(Press::Pause(PauseChoice::Photo));
    assert_eq!(flow.state(), State::Photo);
    assert!(flow.in_match());
    assert!(has(&effects, |e| matches!(e, Effect::GrabCursor(true))));
    assert!(
        !has(&effects, |e| matches!(e, Effect::Control(_))),
        "the match stays held as the pause held it"
    );
    assert_eq!(flow.photo_told(), None);

    let effects = flow.press(Press::Shutter);
    let [Effect::Photo(path)] = effects.as_slice() else {
        panic!("one picture");
    };
    assert_eq!(path.parent(), Some(folder.join(PHOTOS_FOLDER).as_path()));
    assert_eq!(path.extension().and_then(|e| e.to_str()), Some("png"));
    assert_eq!(flow.photo_told(), Some(Ok(path.as_path())));
    flow.photo_lost("no room".into());
    assert_eq!(flow.photo_told(), Some(Err("no room")));
    flow.update(PHOTO_SAID + 1.0, Some(&Ending::default()));
    assert_eq!(flow.photo_told(), None, "its line goes after a while");

    let effects = flow.press(Press::PauseKey);
    assert_eq!(flow.state(), State::Paused);
    assert!(has(&effects, |e| matches!(e, Effect::GrabCursor(false))));
}

#[test]
fn the_days_sinking_is_played_on_its_ship_and_seed_and_entered_as_the_days() {
    let folder = temp_folder("daily");
    let mut flow = flow(&folder);
    flow.update(0.0, None);
    let today = flow.today();
    let ship = flow.menu().ship_names()[today.ship].clone();
    assert!(flow.daily_words().starts_with("Today's sinking · "));
    assert!(!flow.daily_words().contains("best"));

    let effects = flow.press(Press::Menu(MenuInput::Daily));
    let (config, seat) = started(&effects);
    assert_eq!(seat, 0);
    assert_eq!(config.ship.resource_name, ship);
    assert_eq!(config.match_seed, i64::from(today.seed));
    assert!(
        flow.press(Press::Menu(MenuInput::Daily)).is_empty(),
        "held while it bakes"
    );
    flow.made(Ok(()));
    let entry = Entry {
        ship,
        seats: config.seats,
        place: 3,
        dry_ticks: 900,
        shoves: 2,
        knockouts: 0,
    };
    let ended = Ending {
        over: true,
        entry: Some(Arc::new(entry)),
        results: Some(Arc::new(ResultsModel {
            title: String::new(),
            headings: Vec::new(),
            rows: Vec::new(),
            fate: "Her fate".to_string(),
            session: None,
            hint: String::new(),
        })),
        ..Ending::default()
    };
    flow.update(1.0, Some(&ended));
    let fate = &flow.results().expect("its results").fate;
    let standing = "Today's sinking · best 3rd · 1st day running";
    assert!(fate.lines().any(|line| line == standing), "{fate}");
    let kept = Logbook::read(&Logbook::path_in(&folder));
    assert_eq!(kept.daily_best(today.day), Some((3, 900)));
    assert_eq!((kept.daily_days, kept.daily_run), (1, 1));
    assert!(
        flow.daily_words().ends_with("best 3rd"),
        "{}",
        flow.daily_words()
    );

    // A room's match after it is not the day's.
    flow.update(1.0 + PRESS_GUARD + 0.1, Some(&ended));
    flow.press(Press::Results(ResultsPress::Menu));
    flow.set_name("Ada");
    flow.go_online(Ask::Quick);
    flow.session(&in_room(Phase::Room));
    flow.session(&in_room(Phase::Begun(0)));
    flow.made(Ok(()));
    assert!(flow.is_online());
    flow.update(3.0, Some(&ended));
    let fate = &flow.results().expect("the room's results").fate;
    assert!(!fate.contains("Today's sinking"), "{fate}");
}

#[test]
fn pictures_are_named_by_when_in_the_order_taken() {
    let noon = photo_name(1_765_022_400_000, 0);
    assert_eq!(noon, "last-one-dry_2025-12-06_12-00-00-000.png");
    assert!(photo_name(1_765_022_400_007, 0) > noon);
    assert!(photo_name(1_765_022_401_000, 3600) > photo_name(1_765_022_400_999, 3600));
}

#[test]
fn menu_play_pause_resume_results_again_and_back_to_the_menu() {
    let folder = temp_folder("round");
    let mut flow = flow(&folder);
    assert_eq!(flow.state(), State::Menu);
    let mut now = 0.0;
    assert!(flow.update(now, None).is_empty());

    // Play the tug: the menu bakes, a match of her is asked for, seat 0 played.
    let tug = flow
        .menu()
        .ships(flow.lang())
        .shown
        .iter()
        .position(|name| name.to_lowercase().contains("tug"))
        .expect("the tug in the fleet");
    let picked = flow.press(Press::Menu(MenuInput::Ship(tug)));
    assert!(
        picked.iter().all(|e| matches!(e, Effect::ShowShip(_))),
        "a ship picked is only shown"
    );
    let effects = flow.press(Press::Menu(MenuInput::Play));
    let (config, seat) = started(&effects);
    assert_eq!(seat, 0);
    assert_eq!(
        config.ship.resource_name,
        flow.menu().picked_layout().unwrap().resource_name
    );
    assert!(config.match_seed > 0, "a blank seed is drawn");
    assert_eq!(flow.state(), State::Making { rematch: false });
    assert!(flow.menu().baking, "the menu holds Play while it bakes");
    assert!(
        flow.press(Press::Menu(MenuInput::Play)).is_empty(),
        "Play is held while baking"
    );

    // Made: played, the pointer taken, the seat given back.
    let effects = flow.made(Ok(()));
    assert_eq!(flow.state(), State::Playing);
    assert!(flow.goes_on());
    assert!(!flow.menu().baking);
    assert!(has(&effects, |e| matches!(e, Effect::GrabCursor(true))));
    assert!(asks(&effects, Control::Hold(false)));
    let going = Ending::default();
    now += 1.0;
    assert!(flow.update(now, Some(&going)).is_empty());

    // Esc pauses: the match stands still, the seat held, the pointer free.
    let effects = flow.press(Press::PauseKey);
    assert_eq!(flow.state(), State::Paused);
    assert!(flow.paused() && !flow.goes_on());
    assert!(asks(&effects, Control::Pause(true)));
    assert!(asks(&effects, Control::Hold(true)));
    assert!(has(&effects, |e| matches!(e, Effect::GrabCursor(false))));
    assert!(
        flow.press(Press::PauseKey).is_empty(),
        "Esc on the pause is its own Back (Resume), not the key again"
    );
    let effects = flow.press(Press::Pause(PauseChoice::Resume));
    assert_eq!(flow.state(), State::Playing);
    assert!(asks(&effects, Control::Pause(false)));
    assert!(has(&effects, |e| matches!(e, Effect::GrabCursor(true))));

    // The match over: the results, the pointer free, the seat held.
    now += 60.0;
    let effects = flow.update(now, Some(&over()));
    assert_eq!(flow.state(), State::Results);
    assert!(flow.results_screen().shown());
    assert!(flow.results().is_some());
    assert!(has(&effects, |e| matches!(e, Effect::GrabCursor(false))));
    assert!(asks(&effects, Control::Hold(true)));
    assert!(
        flow.press(Press::Results(ResultsPress::Again)).is_empty(),
        "the press guard holds a press mashed as the results come up"
    );

    // Again: the same choices on a fresh seed, the results up while it bakes.
    now += PRESS_GUARD;
    flow.update(now, Some(&over()));
    let effects = flow.press(Press::Results(ResultsPress::Again));
    let (again, seat) = started(&effects);
    assert_eq!(seat, 0);
    assert_eq!(again.ship.resource_name, config.ship.resource_name);
    assert_ne!(again.match_seed, config.match_seed, "a fresh seed");
    assert_eq!(flow.state(), State::Making { rematch: true });
    assert!(flow.in_match() && flow.results_screen().shown());
    assert!(
        flow.press(Press::Results(ResultsPress::Again)).is_empty(),
        "no second Again while baking"
    );
    flow.made(Ok(()));
    assert_eq!(flow.state(), State::Playing);
    assert!(
        !flow.results_screen().shown(),
        "a new match, its results down"
    );
    assert!(flow.results().is_none());

    // Over again, then back to the menu: the match stopped.
    now += 60.0;
    flow.update(now, Some(&over()));
    now += PRESS_GUARD;
    flow.update(now, Some(&over()));
    let effects = flow.press(Press::Results(ResultsPress::Menu));
    assert_eq!(flow.state(), State::Menu);
    assert!(has(&effects, |e| matches!(e, Effect::StopMatch)));

    // From the pause too.
    let effects = flow.press(Press::Menu(MenuInput::Watch));
    assert_eq!(started(&effects).1, -1, "watched: nobody's seat");
    flow.made(Ok(()));
    flow.press(Press::PauseKey);
    let effects = flow.press(Press::Pause(PauseChoice::Menu));
    assert_eq!(flow.state(), State::Menu);
    assert!(has(&effects, |e| matches!(e, Effect::StopMatch)));
    assert!(has(
        &flow.press(Press::Menu(MenuInput::Quit)),
        |e| matches!(e, Effect::Quit)
    ));
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn the_out_plate_takes_the_pointer_and_esc_watches_on() {
    let folder = temp_folder("out");
    let mut flow = flow(&folder);
    flow.press(Press::Menu(MenuInput::Play));
    flow.made(Ok(()));
    let out = Ending {
        over: false,
        out_due: true,
        out: Some(Arc::new(OutModel {
            title: "Overboard".into(),
            hint: String::new(),
        })),
        ..Ending::default()
    };
    let effects = flow.update(1.0, Some(&out));
    assert!(flow.results_screen().out_up());
    assert!(flow.out().is_some());
    assert!(has(&effects, |e| matches!(e, Effect::GrabCursor(false))));
    assert!(
        flow.press(Press::Click).is_empty(),
        "the plate has the pointer"
    );
    flow.update(1.0 + PRESS_GUARD, Some(&out));
    let effects = flow.press(Press::PauseKey);
    assert_eq!(flow.state(), State::Playing, "Esc on the plate watches on");
    assert!(!flow.results_screen().out_up());
    assert!(has(&effects, |e| matches!(e, Effect::GrabCursor(true))));
    let _ = std::fs::remove_dir_all(&folder);
}

/// ADR 0108.
#[test]
fn the_out_plate_skips_to_the_result() {
    let folder = temp_folder("skip");
    let mut flow = flow(&folder);
    flow.press(Press::Menu(MenuInput::Play));
    flow.made(Ok(()));
    let out = Ending {
        out_due: true,
        out: Some(Arc::new(OutModel {
            title: "Overboard".into(),
            hint: String::new(),
        })),
        ..Ending::default()
    };
    flow.update(1.0, Some(&out));
    assert!(
        flow.press(Press::Results(ResultsPress::Skip)).is_empty(),
        "the press guard holds"
    );
    flow.update(1.0 + PRESS_GUARD, Some(&out));
    let effects = flow.press(Press::Results(ResultsPress::Skip));
    assert!(asks(&effects, Control::Skip(true)));
    assert!(
        flow.skipping() && flow.results_screen().out_up(),
        "up as it skips"
    );
    let effects = flow.press(Press::Results(ResultsPress::Pause));
    assert!(asks(&effects, Control::Skip(false)));
    assert!(!flow.skipping() && !flow.results_screen().out_up());

    // A fresh match's plate, skipped to its results.
    flow.press(Press::PauseKey);
    flow.press(Press::Pause(PauseChoice::Menu));
    flow.press(Press::Menu(MenuInput::Play));
    flow.made(Ok(()));
    flow.update(10.0, Some(&out));
    flow.update(10.0 + PRESS_GUARD + 0.01, Some(&out));
    flow.press(Press::Results(ResultsPress::Skip));
    assert!(flow.skipping());
    flow.update(12.0, Some(&over()));
    assert_eq!(flow.state(), State::Results, "the result, skipped to");
    assert!(!flow.skipping());
    let _ = std::fs::remove_dir_all(&folder);
}

/// ADR 0585.
#[test]
fn a_match_watched_on_is_skipped_from_the_pause() {
    let folder = temp_folder("skip-later");
    let mut flow = flow(&folder);
    flow.press(Press::Menu(MenuInput::Play));
    flow.made(Ok(()));
    flow.press(Press::PauseKey);
    assert!(!flow.pause_model().skip, "still in it");
    assert!(flow.press(Press::Pause(PauseChoice::Skip)).is_empty());
    flow.press(Press::Pause(PauseChoice::Resume));
    let out = Ending {
        out_due: true,
        out: Some(Arc::new(OutModel {
            title: "Overboard".into(),
            hint: String::new(),
        })),
        ..Ending::default()
    };
    flow.update(1.0, Some(&out));
    flow.update(1.0 + PRESS_GUARD, Some(&out));
    flow.press(Press::Results(ResultsPress::Pause));
    assert!(!flow.results_screen().out_up(), "watched on");

    flow.press(Press::PauseKey);
    assert!(flow.pause_model().skip);
    let effects = flow.press(Press::Pause(PauseChoice::Skip));
    assert!(asks(&effects, Control::Pause(false)));
    assert!(asks(&effects, Control::Skip(true)));
    assert!(matches!(effects.last(), Some(Effect::GrabCursor(false))));
    assert_eq!(flow.state(), State::Playing);
    flow.update(5.0, Some(&out));
    assert!(flow.skipping() && flow.results_screen().out_up());

    // The plate stops it, as when the skip was asked there.
    flow.update(5.0 + PRESS_GUARD, Some(&out));
    let effects = flow.press(Press::Results(ResultsPress::Pause));
    assert!(asks(&effects, Control::Skip(false)));
    assert!(!flow.skipping() && !flow.results_screen().out_up());
    let _ = std::fs::remove_dir_all(&folder);
}

/// ADR 0107.
#[test]
fn the_win_plate_offers_continue_and_results() {
    let folder = temp_folder("won");
    let mut flow = flow(&folder);
    flow.press(Press::Menu(MenuInput::Play));
    flow.made(Ok(()));
    let won = Ending {
        decided: true,
        won: true,
        win: Some(Arc::new(WinModel {
            title: "You won".into(),
            line: String::new(),
            hint: String::new(),
        })),
        results: over().results,
        ..Ending::default()
    };
    let effects = flow.update(1.0, Some(&won));
    assert!(flow.results_screen().won_up() && flow.win().is_some());
    assert!(asks(&effects, Control::Hold(true)));
    assert!(has(&effects, |e| matches!(e, Effect::GrabCursor(false))));
    assert!(
        flow.press(Press::Click).is_empty(),
        "the plate has the pointer"
    );
    assert!(
        flow.press(Press::PauseKey).is_empty(),
        "the press guard holds"
    );
    let mut now = 1.0 + PRESS_GUARD;
    flow.update(now, Some(&won));
    let effects = flow.press(Press::Results(ResultsPress::Continue));
    assert!(asks(&effects, Control::Hold(false)));
    assert!(has(&effects, |e| matches!(e, Effect::GrabCursor(true))));
    assert!(!flow.results_screen().won_up() && flow.results_screen().won());
    now += 5.0;
    flow.update(now, Some(&won));
    assert!(!flow.results_screen().won_up(), "offered once a match");
    assert_eq!(flow.state(), State::Playing, "played on");

    // Esc brings it back, not the pause; R is its Results.
    let effects = flow.press(Press::PauseKey);
    assert!(flow.results_screen().won_up() && flow.state() == State::Playing);
    assert!(asks(&effects, Control::Hold(true)));
    now += PRESS_GUARD;
    flow.update(now, Some(&won));
    let effects = flow.press(Press::Results(ResultsPress::Again));
    assert!(asks(&effects, Control::Finish));
    assert_eq!(flow.state(), State::Playing, "until the match has stopped");
    let stopped = Ending {
        over: true,
        ..won.clone()
    };
    flow.update(now + 0.05, Some(&stopped));
    assert_eq!(flow.state(), State::Results);
    assert!(flow.results().is_some(), "the results made at the win");
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn settings_changed_are_saved_and_read_back() {
    let folder = temp_folder("settings");
    let mut flow = flow(&folder);
    assert_eq!(*flow.settings(), GameSettings::default(), "none saved yet");
    assert!(flow.press(Press::Menu(MenuInput::Settings)).is_empty());
    assert_eq!(flow.state(), State::Settings { under: Under::Menu });
    let effects = flow.press(Press::Settings(SettingsInput::Slider(Setting::Fov, 101.4)));
    assert!(has(&effects, |e| matches!(
        e,
        Effect::ApplySettings { window: false }
    )));
    flow.press(Press::Settings(SettingsInput::Toggle(
        Setting::InvertY,
        true,
    )));
    let effects = flow.press(Press::Settings(SettingsInput::List(Setting::Window, 0)));
    assert!(has(&effects, |e| matches!(
        e,
        Effect::ApplySettings { window: true }
    )));
    assert!(
        !GameSettings::path_in(&folder).exists(),
        "kept as they change, saved as the screen closes"
    );
    flow.press(Press::Settings(SettingsInput::Back));
    assert_eq!(flow.state(), State::Menu);
    let read = GameSettings::read(&GameSettings::path_in(&folder));
    assert_eq!(read.fov_deg, 101.0);
    assert!(read.invert_y);
    assert_eq!(read.window, shell::game_settings::Window::Windowed);
    assert_eq!(read, *flow.settings());

    // The time of day picked on the menu is saved at once; a new flow reads it all back.
    flow.press(Press::Menu(MenuInput::Time(1)));
    let again = self::flow(&folder);
    assert_eq!(again.settings().time_of_day, "dusk");
    assert_eq!(again.settings().fov_deg, 101.0);
    assert_eq!(again.menu().time, drawing::dusk::TimeOfDay::Dusk);

    // From the pause, Back goes back to the pause.
    let mut flow = again;
    flow.press(Press::Menu(MenuInput::Play));
    flow.made(Ok(()));
    flow.press(Press::PauseKey);
    flow.press(Press::Pause(PauseChoice::Settings));
    assert_eq!(
        flow.state(),
        State::Settings {
            under: Under::Pause
        }
    );
    flow.press(Press::Settings(SettingsInput::Back));
    assert_eq!(flow.state(), State::Paused);
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn a_time_of_day_set_or_reset_in_the_settings_is_the_menus_too() {
    let folder = temp_folder("time-set");
    let mut flow = flow(&folder);
    flow.press(Press::Menu(MenuInput::Settings));
    let night = SettingsInput::List(Setting::TimeOfDay, 2);
    flow.press(Press::Settings(night));
    assert_eq!(flow.menu().time, TimeOfDay::Night);
    flow.press(Press::Settings(SettingsInput::Defaults));
    assert_eq!(flow.menu().time, TimeOfDay::Afternoon);
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn settings_still_open_as_the_game_closes_are_saved() {
    use crate::bindings::KeyInput;

    let folder = temp_folder("settings-closed");
    let mut flow = flow(&folder);
    flow.closing();
    assert!(!folder.exists(), "nothing changed, nothing written");
    flow.press(Press::Menu(MenuInput::Settings));
    flow.press(Press::Settings(SettingsInput::Slider(Setting::Fov, 90.0)));
    flow.press(Press::Settings(SettingsInput::Page(2)));
    flow.press(Press::Settings(SettingsInput::Listen(Action::Jump)));
    let key = KeyInput::Key(shoal_app::KeyCode::KeyJ);
    flow.press(Press::Bind(key));
    flow.closing();
    let again = self::flow(&folder);
    assert_eq!(again.settings().fov_deg, 90.0);
    assert_eq!(again.keys().word(Action::Jump), "J");
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn a_match_thread_that_died_returns_to_the_menu_saying_so() {
    let folder = temp_folder("failed");
    let mut flow = flow(&folder);
    let caught = crate::crash::Caught {
        text: "the sea came in".into(),
        report: Some(PathBuf::from("crash-2026-12-09_14-05-03.txt")),
    };
    assert!(flow.failed(&caught).is_empty(), "nothing out of a match");
    flow.press(Press::Menu(MenuInput::Seed("7".into())));
    flow.press(Press::Menu(MenuInput::Play));
    flow.made(Ok(()));
    assert_eq!(flow.state(), State::Playing);
    let effects = flow.failed(&caught);
    assert_eq!(flow.state(), State::Menu);
    assert!(has(&effects, |e| matches!(e, Effect::StopMatch)));
    assert!(has(&effects, |e| matches!(e, Effect::GrabCursor(false))));
    assert!(flow
        .menu()
        .problem
        .contains("crash-2026-12-09_14-05-03.txt"));
    let _ = std::fs::remove_dir_all(&folder);
}

/// `main`'s match of `--ship --seed --seats`.
#[test]
fn the_command_lines_match_is_the_one_bots_config_made() {
    let folder = temp_folder("argued");
    let flow = flow(&folder);
    for (ship, seed, seats) in [("tug", 7, 6), ("steamer", 1701, 8)] {
        let mut choices = MatchChoices::new();
        choices.ship = ship.into();
        choices.seed_text = seed.to_string();
        choices.seats = seats as i32;
        let ours = config_of(flow.rules(), &choices).expect("a match");
        let theirs = bots::config(ship, seed, seats);
        assert_eq!(ours.data_hash(), theirs.data_hash(), "{ship}");
        assert_eq!(
            (ours.match_seed, ours.seats, ours.humans, &ours.bot_tier),
            (
                theirs.match_seed,
                theirs.seats,
                theirs.humans,
                &theirs.bot_tier
            ),
            "{ship}"
        );
        assert_eq!(ours.bonus_rules.is_some(), theirs.bonus_rules.is_some());
    }
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn credits_open_and_close() {
    let folder = temp_folder("credits");
    let mut flow = flow(&folder);
    flow.press(Press::Menu(MenuInput::Credits));
    assert_eq!(flow.state(), State::Credits);
    assert!(flow.page().1.len() > 2, "the register read");
    flow.press(Press::CreditsBack);
    assert_eq!(flow.state(), State::Menu);
    let _ = std::fs::remove_dir_all(&folder);
}

/// Stepped as the match thread steps it: its results made there, in `Seen`.
#[test]
fn a_played_match_ends_in_its_results_through_the_match_thread() {
    let folder = temp_folder("played");
    let mut flow = flow(&folder);
    let tug = flow
        .menu()
        .ships(flow.lang())
        .shown
        .iter()
        .position(|name| name.to_lowercase().contains("tug"))
        .expect("the tug");
    flow.press(Press::Menu(MenuInput::Ship(tug)));
    flow.press(Press::Menu(MenuInput::Fast(true)));
    // A seed whose seat, standing still, goes out: some leave it the last one dry.
    flow.press(Press::Menu(MenuInput::Seed("1702".into())));
    let order = asked(flow.press(Press::Menu(MenuInput::Play)));
    let Order::Played {
        config, session, ..
    } = &order
    else {
        panic!("a match played");
    };
    let (config, session) = (Arc::clone(config), session.clone());
    assert_eq!(config.match_seed, 1702, "the seed typed");
    let mut game = match_start::made_here(order).game;
    flow.made(Ok(()));
    // The seat played stands still (no wish): it goes out, and the out plate is offered.
    let mut out_offered = false;
    let max_ticks = 30 * 60 * 20;
    let mut now = 0.0;
    while !game.done() && game.now.tick < max_ticks {
        game.step();
        now += sim::ticks::Ticks::SECONDS_PER_TICK;
        flow.update(now, Some(&game.now.ending));
        if flow.results_screen().out_up() && !out_offered {
            // The plate up follows the language and the device, and the feed keeps its lines.
            let said = flow.out().expect("the plate").hint.clone();
            let lines = game.now.feed.len();
            assert!(lines > 0, "the seat's own out is told");
            let french = Language::load("fr", Path::new(&bots::data_root()));
            game.speak(french.clone(), KeyWords::keyboard(&french));
            flow.update(now, Some(&game.now.ending));
            assert_ne!(flow.out().expect("the plate").hint, said);
            game.speak(
                Language::english(),
                KeyWords::keyboard(&Language::english()),
            );
            flow.update(now, Some(&game.now.ending));
            assert_eq!(flow.out().expect("the plate").hint, said);
            game.step();
            assert!(game.now.feed.len() >= lines, "none wiped by a change");
        }
        out_offered |= flow.results_screen().out_up();
    }
    assert!(game.done(), "the match ends within {max_ticks} ticks");
    assert!(
        game.runner().is_decided(),
        "at its result: the seat played out, nobody plays on (ADR 0107)"
    );
    let ending = &game.now.ending;
    assert!(ending.over && !ending.out_due);
    let results = ending
        .results
        .as_ref()
        .expect("the results made at its end");
    assert_eq!(results.rows.len(), config.seats as usize);
    assert_eq!(results.rows.iter().filter(|row| row.local).count(), 1);
    assert!(!results.title.is_empty());
    assert!(results.fate.contains("Tug · "), "{}", results.fate);
    assert_eq!(flow.state(), State::Results);
    // An honour earned at its end adds its line under her fate; the rest is as made.
    let shown = flow.results().unwrap();
    assert!(shown.fate.starts_with(&results.fate), "{}", shown.fate);
    assert_eq!(
        ResultsModel {
            fate: results.fate.clone(),
            ..ResultsModel::clone(shown)
        },
        **results
    );
    if ending.out.is_some() {
        assert!(out_offered, "the out plate was up while the match went on");
    }
    let tally = session.expect("the data has session points");
    assert_eq!(tally.lock().unwrap().matches(), 1, "counted once");
    let kept = Logbook::read(&Logbook::path_in(&folder));
    assert_eq!(
        (kept.matches, kept.wins),
        (1, 0),
        "entered once, the seat out"
    );
    assert_eq!(kept.ships["tug"].matches, 1);
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn the_logbook_opens_from_the_menu_on_what_is_entered() {
    let folder = temp_folder("logbook");
    let mut flow = flow(&folder);
    flow.press(Press::Menu(MenuInput::Logbook));
    assert_eq!(flow.state(), State::Credits);
    let (title, lines) = flow.page();
    assert_eq!((title, lines.len()), ("Logbook", 1), "nothing entered yet");
    flow.press(Press::CreditsBack);
    assert_eq!(flow.state(), State::Menu);
    let entry = Entry {
        ship: "tug".into(),
        seats: 4,
        place: 1,
        ..Entry::default()
    };
    flow.logbook.enter(&entry, Played::default(), &[]);
    flow.press(Press::Menu(MenuInput::Logbook));
    let (_, lines) = flow.page();
    let said = |words: &str| lines.iter().any(|(_, line)| line.contains(words));
    assert!(said("Matches played · 1") && said("Won · 1 (100%)"));
    assert!(said("Tug · played 1 · won 1 · best 1st"), "{lines:?}");
    assert!(said("Last one dry — Win a match."));
    flow.press(Press::Menu(MenuInput::Credits));
    assert_eq!(
        flow.page().0,
        "Logbook",
        "a menu press is not heard under it"
    );
    let _ = std::fs::remove_dir_all(&folder);
}

fn shown(effects: &[Effect]) -> Option<Arc<MatchConfig>> {
    effects.iter().find_map(|effect| match effect {
        Effect::ShowShip(config) => Some(Arc::clone(config)),
        _ => None,
    })
}

fn ship_named(flow: &Flow, like: &str) -> usize {
    flow.menu()
        .ships(flow.lang())
        .shown
        .iter()
        .position(|name| name.to_lowercase().contains(like))
        .unwrap_or_else(|| panic!("{like} in the fleet"))
}

#[test]
fn a_ship_played_before_she_settles_is_never_shown_behind_the_match() {
    let folder = temp_folder("settle");
    let mut flow = flow(&folder);
    let tug = ship_named(&flow, "tug");
    let trawler = ship_named(&flow, "trawler");
    let picked = if flow.menu().ship == tug {
        trawler
    } else {
        tug
    };
    flow.press(Press::Menu(MenuInput::Ship(picked)));
    let (config, _) = started(&flow.press(Press::Menu(MenuInput::Play)));
    assert_eq!(
        config.ship.resource_name,
        flow.menu().picked_layout().unwrap().resource_name
    );
    assert!(shown(&flow.update(SHIP_SETTLES * 2.0, None)).is_none());
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn the_menu_shows_the_ship_it_offers() {
    let folder = temp_folder("show");
    let mut flow = flow(&folder);
    let start = shown(&flow.menu_ship()).expect("the menu's ship at the start");
    let offered = |flow: &Flow| flow.menu().picked_layout().unwrap().resource_name.clone();
    assert_eq!(start.ship.resource_name, offered(&flow));

    // Another ship picked: hers shown, as the menu's choices make her.
    let other = if offered(&flow).to_lowercase().contains("tug") {
        ship_named(&flow, "trawler")
    } else {
        ship_named(&flow, "tug")
    };
    // Stepped over before she settles: never shown; the one stopped on, after SHIP_SETTLES.
    let passed = ship_named(&flow, "barque");
    assert!(shown(&flow.press(Press::Menu(MenuInput::Ship(passed)))).is_none());
    assert!(shown(&flow.update(0.1, None)).is_none());
    let effects = flow.press(Press::Menu(MenuInput::Ship(other)));
    assert!(
        shown(&effects).is_none(),
        "not yet: she may be stepped over"
    );
    assert!(shown(&flow.update(0.1 + SHIP_SETTLES * 0.5, None)).is_none());
    let picked = shown(&flow.update(0.1 + SHIP_SETTLES, None)).expect("she settled");
    assert_eq!(picked.ship.resource_name, offered(&flow));
    assert_ne!(picked.ship.resource_name, start.ship.resource_name);
    assert_eq!(picked.seats, flow.menu().picked(false).seats);
    assert!(shown(&flow.update(1.0, None)).is_none(), "shown once");

    // The same ship again, or her seats, or the menu's other fields: nothing to redraw.
    assert!(shown(&flow.press(Press::Menu(MenuInput::Ship(other)))).is_none());
    assert!(shown(&flow.update(2.0, None)).is_none());
    assert!(shown(&flow.press(Press::Menu(MenuInput::Seats(0)))).is_none());
    assert!(shown(&flow.press(Press::Menu(MenuInput::Fast(true)))).is_none());

    // Played and left: her ship is the menu's, still drawn.
    flow.press(Press::Menu(MenuInput::Play));
    flow.made(Ok(()));
    flow.press(Press::PauseKey);
    let effects = flow.press(Press::Pause(PauseChoice::Menu));
    assert!(has(&effects, |e| matches!(e, Effect::StopMatch)));
    assert!(shown(&effects).is_none(), "her ship is the menu's");

    // A match of another ship (--play) left for the menu: the menu's ship drawn again.
    let mut titanic = MatchChoices::new().with_seed("7");
    titanic.ship = "titanic".into();
    titanic.seats = 8;
    let config = config_of(flow.rules(), &titanic).expect("the titanic");
    flow.play_config(config);
    flow.made(Ok(()));
    flow.press(Press::PauseKey);
    let effects = flow.press(Press::Pause(PauseChoice::Menu));
    let back = shown(&effects).expect("the menu's ship again");
    assert_eq!(back.ship.resource_name, offered(&flow));
    let stop = effects
        .iter()
        .position(|e| matches!(e, Effect::StopMatch))
        .unwrap();
    let show = effects
        .iter()
        .position(|e| matches!(e, Effect::ShowShip(_)))
        .unwrap();
    assert!(stop < show, "the match dropped before she is redrawn");
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn a_key_row_binds_the_next_key_heard_and_the_keys_are_kept() {
    use crate::bindings::KeyInput;
    use shoal_app::KeyCode;

    let folder = temp_folder("keys");
    let mut flow = flow(&folder);
    assert!(flow.bindings().is_default());
    flow.press(Press::Menu(MenuInput::Settings));
    let j = KeyInput::Key(KeyCode::KeyJ);
    assert!(flow.press(Press::Bind(j)).is_empty(), "no row waits");
    assert!(flow.bindings().is_default());

    flow.press(Press::Settings(SettingsInput::Listen(Action::Jump)));
    assert_eq!(flow.settings_menu().rebinding, Some(Action::Jump));
    flow.press(Press::Bind(j));
    assert_eq!(
        flow.settings_menu().rebinding,
        None,
        "bound: it stops waiting"
    );
    assert_eq!(flow.bindings().shown(Action::Jump), Some(j));
    assert_eq!(flow.keys().word(Action::Jump), "J", "the hints say it");

    // Escape cannot be bound: the row waits on, and Back stops it.
    flow.press(Press::Settings(SettingsInput::Listen(Action::Grab)));
    flow.press(Press::Bind(KeyInput::Key(KeyCode::Escape)));
    assert_eq!(flow.settings_menu().rebinding, Some(Action::Grab));
    flow.press(Press::Settings(SettingsInput::Back));
    assert_eq!(flow.settings_menu().rebinding, None);
    assert!(
        matches!(flow.state(), State::Settings { .. }),
        "Back stopped the wait"
    );

    // Closed: saved, and read back by the next run.
    flow.press(Press::Settings(SettingsInput::Back));
    assert_eq!(flow.state(), State::Menu);
    let again = self::flow(&folder);
    assert_eq!(again.bindings().shown(Action::Jump), Some(j));
    assert_eq!(again.keys().word(Action::Jump), "J");

    // The gamepad's page: a row there takes the next button, never a key, and is kept.
    let mut flow = again;
    flow.press(Press::Menu(MenuInput::Settings));
    flow.press(Press::Settings(SettingsInput::Page(3)));
    assert!(flow.settings_menu().hears_pad());
    let east = shoal_app::PadButton::East;
    assert!(flow.press(Press::BindPad(east)).is_empty(), "no row waits");
    flow.press(Press::Settings(SettingsInput::Listen(Action::MoveUp)));
    assert_eq!(flow.settings_menu().rebinding, None, "the stick's");
    flow.press(Press::Settings(SettingsInput::Listen(Action::Jump)));
    flow.press(Press::Bind(KeyInput::Key(KeyCode::KeyK)));
    assert_eq!(flow.settings_menu().rebinding, Some(Action::Jump));
    assert_eq!(
        flow.bindings().shown(Action::Jump),
        Some(j),
        "a key is not heard"
    );
    flow.press(Press::BindPad(shoal_app::PadButton::Start));
    assert_eq!(flow.settings_menu().rebinding, Some(Action::Jump));
    flow.press(Press::BindPad(east));
    assert_eq!(flow.settings_menu().rebinding, None);
    assert_eq!(flow.bindings().pad.shown(Action::Jump), Some(east));
    assert_eq!(flow.keys().word(Action::Jump), "J", "the keys in hand");
    flow.in_hand(Some(shoal_app::PadFamily::Xbox));
    assert_eq!(flow.keys().word(Action::Jump), "B", "the pad in hand");
    flow.in_hand(None);
    flow.press(Press::Settings(SettingsInput::Page(2)));
    flow.press(Press::Settings(SettingsInput::Listen(Action::Grab)));
    flow.press(Press::BindPad(shoal_app::PadButton::North));
    assert_eq!(flow.settings_menu().rebinding, Some(Action::Grab));
    assert_eq!(
        flow.bindings().pad.shown(Action::Grab),
        Some(shoal_app::PadButton::LeftShoulder),
        "a button is not heard"
    );
    flow.press(Press::Settings(SettingsInput::Back));
    flow.press(Press::Settings(SettingsInput::Back));
    let again = self::flow(&folder);
    assert_eq!(again.bindings().pad.shown(Action::Jump), Some(east));

    // Reset on its page: the game's buttons, the keys left; on the keys' page, the game's keys.
    let mut flow = again;
    flow.press(Press::Menu(MenuInput::Settings));
    flow.press(Press::Settings(SettingsInput::Page(3)));
    flow.press(Press::Settings(SettingsInput::ResetKeys));
    assert!(flow.bindings().pad.is_default());
    assert_eq!(flow.bindings().shown(Action::Jump), Some(j));
    flow.press(Press::Settings(SettingsInput::Page(2)));
    flow.press(Press::Settings(SettingsInput::ResetKeys));
    assert!(flow.bindings().is_default());
    assert_eq!(
        flow.keys().word(Action::Jump),
        KeyWords::keyboard(flow.lang()).word(Action::Jump)
    );
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn a_crowd_is_made_past_her_own_seats() {
    let folder = temp_folder("crowd");
    let flow = flow(&folder);
    let mut choices = MatchChoices::new().with_seed("7");
    choices.ship = "titanic".into();
    choices.seats = 64;
    let config = config_of(flow.rules(), &choices).expect("a crowd");
    assert_eq!(config.seats, 64);
    assert!(config.ship.max_seats >= 64);
    let _ = std::fs::remove_dir_all(&folder);
}

fn watched(effects: &[Effect]) -> (Arc<MatchConfig>, Arc<ReplayFile>) {
    effects
        .iter()
        .find_map(|effect| match effect {
            Effect::StartMatch(Order::Replay { replay, .. }) => {
                Some((Arc::clone(replay.config()), Arc::clone(replay.file())))
            }
            _ => None,
        })
        .expect("a replay asked for")
}

/// Stepped on this thread as the match thread steps it.
fn replayed(effects: Vec<Effect>) -> MatchLoop {
    let mut game = match_start::made_here(asked(effects)).game;
    while !game.done() {
        game.step();
    }
    game
}

use crate::match_loop::MatchLoop;
use crate::match_start;

/// Watched again from its log to the same end, tick for tick.
#[test]
fn a_match_played_is_kept_and_its_replay_plays_it_again() {
    let folder = temp_folder("replayed");
    let mut flow = flow(&folder);
    let tug = ship_named(&flow, "tug");
    flow.press(Press::Menu(MenuInput::Ship(tug)));
    flow.press(Press::Menu(MenuInput::Fast(true)));
    flow.press(Press::Menu(MenuInput::Seed("1701".into())));
    let order = asked(flow.press(Press::Menu(MenuInput::Play)));
    let Order::Played {
        config, recording, ..
    } = &order
    else {
        panic!("a match played");
    };
    let recording = recording.as_ref().expect("a match played is recorded");
    assert_eq!(recording.store.folder, folder.join(REPLAYS_FOLDER));
    assert_eq!(recording.keep_newest, 20, "the replay data's newest kept");
    let config = Arc::clone(config);
    let mut game = match_start::made_here(order).game;
    assert_eq!(game.kind(), Kind::Played);
    flow.made(Ok(()));
    let mut now = 0.0;
    while !game.done() && game.now.tick < 30 * 60 * 20 {
        game.step();
        now += sim::ticks::Ticks::SECONDS_PER_TICK;
        flow.update(now, Some(&game.now.ending));
    }
    assert!(game.done() && game.runner().is_decided(), "the match ends");
    assert_eq!(flow.state(), State::Results);
    let kept = game
        .now
        .ending
        .replay
        .clone()
        .expect("recorded as it ended");
    assert!(kept.ended);
    assert_eq!(kept.winner, game.runner().sim.state.winner());
    assert!(flow.replay_playable(), "the results offer it");
    assert_eq!(
        flow.replay_store().list().len(),
        1,
        "saved beside the settings"
    );
    let (end_tick, digest) = (game.runner().tick(), game.runner().digest.hex().to_string());
    drop(game);
    assert_eq!(flow.replay_store().list().len(), 1, "recorded once");

    // Watch replay, from the results: the match the replay's choices make, its log.
    now += PRESS_GUARD + 0.1;
    flow.update(now, None);
    let effects = flow.press(Press::Results(ResultsPress::WatchReplay));
    let (replay_config, replay) = watched(&effects);
    assert!(Arc::ptr_eq(
        replay.log.as_ref().unwrap(),
        kept.log.as_ref().unwrap()
    ));
    assert_eq!(replay_config.match_seed, 1701);
    assert!(
        replay_config.same_sinking(Some(&config)),
        "the sinking of the match just played, not baked again"
    );
    assert_eq!(flow.state(), State::Making { rematch: true });
    assert!(
        flow.press(Press::Results(ResultsPress::WatchReplay))
            .is_empty(),
        "not twice while it is made"
    );

    // Its eyes start in seat 0's, and step round every seat, out or not.
    let mut again = match_start::made_here(asked(effects)).game;
    assert!(again.kind() == Kind::Replay && again.local_seat < 0);
    assert_eq!(again.now.eyes, 0);
    let seats = replay_config.seats;
    again.wish.lock().unwrap().cycle = -1;
    again.step();
    assert_eq!(again.now.eyes, seats - 1, "back from seat 0 to the last");
    again.wish.lock().unwrap().cycle = 1;
    again.step();
    assert_eq!(again.now.eyes, 0);
    assert!(again.now.hud.is_some(), "its HUD up");
    while !again.done() {
        again.step();
    }
    assert!(again.done(), "the replay ends as the match did");
    assert!(again.runner().is_decided(), "at its result");
    assert_eq!(again.runner().tick(), end_tick);
    assert_eq!(
        again.runner().digest.hex(),
        digest,
        "the same match, tick for tick"
    );
    assert!(
        again.now.hud.as_ref().is_some_and(|hud| hud.over_replay),
        "a replay keeps its HUD up to its last tick"
    );
    // Standing at its end, Q / E still move the eyes.
    again.wish.lock().unwrap().cycle = 1;
    assert!(again.look_again());
    assert_eq!(again.now.eyes, 1);
    assert!(!again.look_again(), "nothing more asked");
    drop(again);
    assert_eq!(
        flow.replay_store().list().len(),
        1,
        "a replay is not recorded"
    );

    // Made: watched, nobody playing; the match's end brings no results.
    let effects = flow.made(Ok(()));
    assert_eq!(flow.state(), State::Replaying);
    assert!(flow.in_match());
    assert!(has(&effects, |e| matches!(e, Effect::GrabCursor(false))));
    let ended = Ending {
        over: true,
        ..Ending::default()
    };
    assert!(flow.update(now, Some(&ended)).is_empty());
    assert_eq!(flow.state(), State::Replaying);
    assert!(flow.goes_on());
    let effects = flow.press(Press::Replay(ReplayPress::Pause));
    assert!(asks(&effects, Control::Pause(true)));
    assert!(flow.replay_paused() && !flow.goes_on());
    // A picture of it, paused or not: the next frame, kept beside the settings.
    let effects = flow.press(Press::Replay(ReplayPress::Photo));
    let [Effect::Photo(path)] = effects.as_slice() else {
        panic!("one picture");
    };
    assert!(path.starts_with(folder.join(PHOTOS_FOLDER)));
    assert_eq!(flow.photo_told(), Some(Ok(path.as_path())));
    assert_eq!(flow.state(), State::Replaying);
    let effects = flow.press(Press::Replay(ReplayPress::Pause));
    assert!(asks(&effects, Control::Pause(false)));

    // Its pace: twice, four times, and its own again.
    assert_eq!(flow.replay_pace(), 1.0);
    for pace in [2.0, 4.0, 1.0, 2.0] {
        let effects = flow.press(Press::Replay(ReplayPress::Pace));
        let asked = effects.iter().find_map(|e| match e {
            Effect::Control(Control::Pace(asked)) => Some(*asked),
            _ => None,
        });
        assert_eq!(asked, Some(pace));
        assert_eq!(flow.replay_pace(), pace);
    }

    // Left: from the results, back to the menu.
    let effects = flow.press(Press::Replay(ReplayPress::Leave));
    assert_eq!(flow.state(), State::Menu);
    assert!(has(&effects, |e| matches!(e, Effect::StopMatch)));
    assert_eq!(flow.replay_pace(), 1.0, "the next replay at its own pace");

    // The menu's Replays: the list, newest first, in the reference's words.
    assert!(flow.press(Press::Menu(MenuInput::Replays)).is_empty());
    assert_eq!(flow.state(), State::Replays);
    let rows = &flow.replays().rows;
    assert_eq!(rows.len(), 1);
    assert!(rows[0].watchable);
    assert!(rows[0].head.starts_with("Tug"), "{}", rows[0].head);
    assert!(
        rows[0].head.ends_with(" won") || rows[0].head.ends_with("The sea won"),
        "{}",
        rows[0].head
    );
    assert!(rows[0].sub.contains("Seed 1701"), "{}", rows[0].sub);

    // Watch: the menu bakes it; Esc goes back to the list.
    let effects = flow.press(Press::Replays(ReplaysChoice::Watch(0)));
    let (_, listed) = watched(&effects);
    assert_eq!(listed.match_seed, 1701);
    assert_eq!(flow.state(), State::Making { rematch: false });
    assert!(flow.menu().baking);
    let game = replayed(effects);
    assert_eq!(
        game.runner().digest.hex(),
        digest,
        "read back, the same match"
    );
    flow.made(Ok(()));
    assert_eq!(flow.state(), State::Replaying);
    assert_eq!(flow.watched_from(), Some(WatchedFrom::List));

    // Sought: made again at the moment asked, its plate still up, its pace and pause kept.
    flow.press(Press::Replay(ReplayPress::Pace));
    flow.press(Press::Replay(ReplayPress::Pause));
    let seek = Press::Replay(ReplayPress::Seek { tick: 450, seat: 2 });
    let effects = flow.press(seek.clone());
    let [Effect::StartMatch(Order::Replay { at, .. })] = effects.as_slice() else {
        panic!("the replay made again, nothing else");
    };
    let wanted = At {
        tick: 450,
        seat: 2,
        paused: true,
    };
    assert_eq!(*at, Some(wanted));
    assert_eq!(flow.state(), State::Replaying);
    assert!(flow.seeking() && flow.baking());
    assert!(!flow.menu().baking, "the menu is not up");
    assert!(flow.press(seek).is_empty(), "one at a time");
    let effects = flow.made(Ok(()));
    assert_eq!(flow.state(), State::Replaying);
    assert!(!flow.seeking());
    assert!(asks(&effects, Control::Pause(true)));
    assert!(asks(&effects, Control::Pace(2.0)));
    assert_eq!(flow.watched_from(), Some(WatchedFrom::List));

    // Played again from its end: from the first tick, and not standing still there.
    let effects = flow.press(Press::Replay(ReplayPress::Again { seat: 2 }));
    let [Effect::StartMatch(Order::Replay { at, .. })] = effects.as_slice() else {
        panic!("the replay made again, nothing else");
    };
    let first = At {
        tick: 0,
        seat: 2,
        paused: false,
    };
    assert_eq!(*at, Some(first));
    assert!(asks(&flow.made(Ok(())), Control::Pause(false)));

    let effects = flow.press(Press::Replay(ReplayPress::Leave));
    assert_eq!(flow.state(), State::Replays, "back to the list");
    assert!(has(&effects, |e| matches!(e, Effect::StopMatch)));

    // Delete, then Back.
    flow.press(Press::Replays(ReplaysChoice::Delete(0)));
    assert!(flow.replays().rows.is_empty());
    assert!(flow.replay_store().list().is_empty());
    assert!(!flow.replays().empty.is_empty(), "the line for none");
    flow.press(Press::Replays(ReplaysChoice::Back));
    assert_eq!(flow.state(), State::Menu);
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn a_match_left_early_is_kept_and_replays_to_where_it_stood() {
    let folder = temp_folder("left");
    let mut flow = flow(&folder);
    let steamer = ship_named(&flow, "steamer");
    flow.press(Press::Menu(MenuInput::Ship(steamer)));
    flow.press(Press::Menu(MenuInput::Seed("42".into())));
    let order = asked(flow.press(Press::Menu(MenuInput::Watch)));
    assert_eq!(order.local_seat(), -1, "watched");
    let mut game = match_start::made_here(order).game;
    assert_eq!(game.kind(), Kind::Watched);
    flow.made(Ok(()));
    for _ in 0..300 {
        game.step();
    }
    let (left_at, digest) = (game.runner().tick(), game.runner().digest.hex().to_string());
    assert!(!game.runner().is_over());
    flow.press(Press::PauseKey);
    let effects = flow.press(Press::Pause(PauseChoice::Menu));
    assert!(has(&effects, |e| matches!(e, Effect::StopMatch)));
    drop(game); // What StopMatch does to the match thread.

    flow.press(Press::Menu(MenuInput::Replays));
    let rows = &flow.replays().rows;
    assert_eq!(rows.len(), 1);
    assert!(
        rows[0].head.ends_with("Left unfinished"),
        "{}",
        rows[0].head
    );
    let effects = flow.press(Press::Replays(ReplaysChoice::Watch(0)));
    let (_, replay) = watched(&effects);
    assert!(replay.choices.as_ref().unwrap().watch);
    let game = replayed(effects);
    assert!(game.done() && !game.runner().is_over(), "to its log's end");
    assert_eq!(game.runner().tick(), left_at);
    assert_eq!(
        game.runner().digest.hex(),
        digest,
        "the same match, tick for tick"
    );
    let _ = std::fs::remove_dir_all(&folder);
}

/// A second of the tug watched, saved with the replays.
pub(crate) fn keep_a_replay(flow: &Flow, seed: &str) -> Arc<ReplayFile> {
    let mut choices = MatchChoices::new().with_seed(seed);
    choices.ship = "tug".into();
    choices.watch = true;
    let config = config_of(flow.rules(), &choices).expect("the tug");
    let recording = Recording {
        choices,
        rules: Arc::clone(flow.rules()),
        store: flow.replay_store().clone(),
        keep_newest: 2,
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
    game.record().expect("kept")
}

#[test]
fn the_replays_kept_are_the_newest_so_many() {
    let folder = temp_folder("kept");
    let flow = flow(&folder);
    let mut saved = Vec::new();
    for seed in ["1", "2", "3"] {
        assert_eq!(keep_a_replay(&flow, seed).ticks, 30);
        saved.push(flow.replay_store().list()[0].clone());
    }
    let kept = flow.replay_store().list();
    assert_eq!(kept.len(), 2, "the newest two");
    assert_eq!(kept[0], saved[2], "the last saved, first");
    assert!(!kept.contains(&saved[0]), "the oldest gone");
    let _ = std::fs::remove_dir_all(&folder);
}

/// In a room this player hosts.
pub(crate) fn in_room(phase: Phase) -> SessionShown {
    use net::room_roster::Player;
    SessionShown {
        phase,
        roster: Some(net::RoomRoster {
            code: "KXRT".into(),
            players: vec![Player::new("Ada", true, false, false)],
            you: 0,
            choices: RoomChoices {
                seats: 4,
                ..RoomChoices::default()
            },
            ..net::RoomRoster::default()
        }),
        serial: 1,
        note: None,
        heard_ms: 0,
        now_ms: 0,
        just_ended: false,
    }
}

#[test]
fn play_online_connects_only_under_a_name_the_server_takes() {
    let folder = temp_folder("online-name");
    let mut flow = flow(&folder);
    flow.press(Press::Menu(MenuInput::Online));
    assert_eq!(flow.state(), State::Online);
    assert!(flow.press(Press::Online(OnlineInput::Quick)).is_empty());
    assert!(flow.online_menu().problem, "no name yet");
    flow.press(Press::Online(OnlineInput::Name("Ada".into())));
    let effects = flow.press(Press::Online(OnlineInput::Quick));
    let [Effect::Connect(link)] = effects.as_slice() else {
        panic!("connects");
    };
    assert_eq!(link.ask, Ask::Quick);
    assert_eq!(
        link.server_url,
        online_link::first_server(flow.server_rules())
    );
    assert!(flow.online_menu().busy);
    assert_eq!(flow.settings().player_name, "Ada", "kept for the next run");
    let effects = flow.press(Press::Online(OnlineInput::Back));
    assert!(
        has(&effects, |e| matches!(e, Effect::HangUp)),
        "Back gives up"
    );
    flow.press(Press::Online(OnlineInput::Back));
    assert_eq!(flow.state(), State::Menu);
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn the_server_typed_is_kept_and_online_needs_its_data() {
    let folder = temp_folder("online-server");
    let lan = "ws://192.168.1.20:47923";
    let mut first = flow(&folder);
    first.press(Press::Menu(MenuInput::Online));
    first.press(Press::Online(OnlineInput::Name("Ada".into())));
    first.press(Press::Online(OnlineInput::Server(lan.into())));
    let effects = first.press(Press::Online(OnlineInput::Quick));
    let [Effect::Connect(link)] = effects.as_slice() else {
        panic!("connects");
    };
    assert_eq!(link.server_url, lan);
    assert_eq!(first.settings().server_url, lan);
    assert_eq!(flow(&folder).online_menu().server, lan, "kept");

    let mut bare = flow(&folder);
    bare.online.net_rules = None;
    bare.press(Press::Menu(MenuInput::Online));
    let said = "This game's online data does not read: reinstall it.";
    assert_eq!(bare.online_menu().status, said);
    bare.press(Press::Online(OnlineInput::Name("Ada".into())));
    let effects = bare.press(Press::Online(OnlineInput::Quick));
    assert!(!has(&effects, |e| matches!(e, Effect::Connect(_))));
    assert_eq!(bare.online_menu().status, said);
    bare.press(Press::Online(OnlineInput::Back));
    assert_eq!(bare.state(), State::Menu, "the offline game as before");
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn an_online_match_goes_from_the_room_and_back_to_it() {
    let folder = temp_folder("online-room");
    let mut flow = flow(&folder);
    flow.set_server("ws://127.0.0.1:47923/ws");
    flow.set_name("Ada");
    let effects = flow.go_online(Ask::Create);
    assert!(has(&effects, |e| matches!(e, Effect::Connect(_))));
    flow.session(&in_room(Phase::Connecting));
    assert_eq!(flow.state(), State::Online, "still connecting");
    flow.session(&in_room(Phase::Room));
    assert_eq!(flow.state(), State::Room);
    let model = flow.room_model().expect("the room shown");
    assert_eq!(model.code, "KXRT");
    assert!(model.start_enabled);
    let start = flow.press(Press::Room(RoomInput::Start));
    assert!(has(&start, |e| matches!(
        e,
        Effect::Session(SessionAsk::Start)
    )));
    assert!(flow.press(Press::Room(RoomInput::Start)).is_empty(), "once");

    flow.session(&in_room(Phase::Baking));
    assert_eq!(flow.state(), State::Room, "baked here first");
    let begun = flow.session(&in_room(Phase::Begun(0)));
    assert!(has(&begun, |e| matches!(e, Effect::PlayOnline)));
    assert_eq!(flow.state(), State::Joining);
    let made = flow.made(Ok(()));
    assert_eq!(flow.state(), State::Playing);
    assert!(flow.is_online());
    assert!(!asks(&made, Control::Pause(true)));

    // Esc: the overlay, the match going on under it.
    let paused = flow.press(Press::PauseKey);
    assert_eq!(flow.state(), State::Paused);
    let pauses = |e: &Effect| matches!(e, Effect::Control(Control::Pause(_)));
    assert!(!has(&paused, pauses));
    assert_eq!(flow.pause_model().title, "Still playing");
    assert_eq!(flow.pause_model().leave, "Leave match");
    assert!(
        flow.pause_model().controls.contains("Esc menu"),
        "nothing pauses"
    );
    let resumed = flow.press(Press::Pause(PauseChoice::Resume));
    assert_eq!(flow.state(), State::Playing);
    assert!(!has(&resumed, pauses));

    let over = Ending {
        over: true,
        decided: true,
        ..Ending::default()
    };
    flow.update(10.0, Some(&over));
    assert_eq!(flow.state(), State::Results);
    assert!(!flow.replay_playable(), "nothing recorded");
    flow.update(10.0 + PRESS_GUARD + 0.1, Some(&over));
    assert!(flow.press(Press::Results(ResultsPress::Skip)).is_empty());
    let back = flow.press(Press::Results(ResultsPress::Again));
    assert!(has(&back, |e| matches!(
        e,
        Effect::Session(SessionAsk::BackToRoom)
    )));
    assert!(has(&back, |e| matches!(e, Effect::StopMatch)));
    assert_eq!(flow.state(), State::Room);
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn the_out_plate_of_an_online_match_keeps_the_pointer_and_stays_up() {
    let folder = temp_folder("online-out");
    let mut flow = flow(&folder);
    flow.set_name("Ada");
    flow.go_online(Ask::Quick);
    flow.session(&in_room(Phase::Room));
    flow.session(&in_room(Phase::Begun(0)));
    flow.made(Ok(()));
    let out = Ending {
        out_due: true,
        ..Ending::default()
    };

    flow.press(Press::PauseKey);
    flow.update(1.0, Some(&out));
    let resumed = flow.press(Press::Pause(PauseChoice::Resume));
    assert_eq!(flow.state(), State::Playing);
    assert!(flow.results_screen().out_up(), "out under the pause");
    assert!(!has(&resumed, |e| matches!(e, Effect::GrabCursor(true))));

    flow.update(1.0 + PRESS_GUARD + 0.1, Some(&out));
    for unoffered in [ResultsPress::Again, ResultsPress::Skip] {
        assert!(flow.press(Press::Results(unoffered)).is_empty());
        assert!(flow.results_screen().out_up(), "{unoffered:?} closes it");
    }
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn the_win_plate_of_an_online_match_holds_the_seat_and_gives_the_results() {
    let folder = temp_folder("online-won");
    let mut flow = flow(&folder);
    flow.set_name("Ada");
    flow.go_online(Ask::Quick);
    flow.session(&in_room(Phase::Room));
    flow.session(&in_room(Phase::Begun(0)));
    flow.made(Ok(()));
    let won = Ending {
        won: true,
        ..Ending::default()
    };

    flow.press(Press::PauseKey);
    flow.update(1.0, Some(&won));
    let resumed = flow.press(Press::Pause(PauseChoice::Resume));
    assert!(flow.results_screen().won_up(), "won under the pause");
    assert!(asks(&resumed, Control::Hold(true)));
    assert!(!has(&resumed, |e| matches!(e, Effect::GrabCursor(true))));

    flow.update(1.0 + PRESS_GUARD + 0.1, Some(&won));
    let results = flow.press(Press::Results(ResultsPress::Again));
    assert!(asks(&results, Control::Finish));
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn a_hosts_choices_are_asked_of_the_room_and_a_guest_only_reads_them() {
    let folder = temp_folder("online-choices");
    let mut flow = flow(&folder);
    flow.set_name("Ada");
    flow.go_online(Ask::Create);
    flow.session(&in_room(Phase::Room));
    assert!(flow.room_model().is_some_and(|m| m.choosing));
    let asked = |effects: Vec<Effect>| {
        effects.into_iter().find_map(|e| match e {
            Effect::Session(SessionAsk::Choose(asked)) => Some(asked),
            _ => None,
        })
    };
    let fast =
        asked(flow.press(Press::Room(RoomInput::Choose(MenuInput::Fast(true))))).expect("asked");
    assert!(fast.fast);
    assert_eq!(fast.seats, 4, "the room's seats, as its roster has them");
    assert_eq!(fast.time, "afternoon");
    let saved = flow.settings().time_of_day.clone();
    let night =
        asked(flow.press(Press::Room(RoomInput::Choose(MenuInput::Time(2))))).expect("asked");
    assert_eq!(night.time, "night");
    assert!(night.fast, "the fields kept");
    assert_eq!(flow.settings().time_of_day, saved, "the room's, not saved");
    assert!(
        asked(flow.press(Press::Room(RoomInput::Choose(MenuInput::Time(2))))).is_none(),
        "nothing changed, nothing asked"
    );
    assert!(asked(flow.press(Press::Room(RoomInput::Choose(MenuInput::Play)))).is_none());

    // Refused: the fields are the room's again.
    let refused = SessionShown {
        note: Some(crate::online::Note::Refused(net::Refusal::Choices as i32)),
        ..in_room(Phase::Room)
    };
    flow.session(&refused);
    let menu = flow.room_menu().expect("the host's fields");
    assert!(!menu.fast);
    assert_eq!(menu.time, TimeOfDay::Afternoon);
    assert!(flow
        .room_model()
        .is_some_and(|m| m.note == "The server does not take these choices: choose others."));

    // A guest reads them only.
    let mut guest = in_room(Phase::Room);
    if let Some(roster) = &mut guest.roster {
        roster
            .players
            .push(net::room_roster::Player::new("Bea", false, false, false));
        roster.you = 1;
    }
    guest.serial = 2;
    flow.session(&guest);
    let model = flow.room_model().expect("the room shown");
    assert!(!model.choosing);
    assert_eq!(model.choices[0].0, "Ship");
    assert!(flow.room_menu().is_none());
    assert!(asked(flow.press(Press::Room(RoomInput::Choose(MenuInput::Fast(true))))).is_none());
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn the_rooms_next_match_is_gone_on_to_from_the_last_ones_results() {
    let folder = temp_folder("online-next");
    let mut flow = flow(&folder);
    flow.set_name("Ada");
    flow.go_online(Ask::Quick);
    flow.session(&in_room(Phase::Room));
    flow.session(&in_room(Phase::Begun(0)));
    flow.made(Ok(()));
    assert!(
        flow.session(&in_room(Phase::Begun(0))).is_empty(),
        "not while one is played"
    );
    flow.update(1.0, Some(&over()));
    assert_eq!(flow.state(), State::Results);
    let next = flow.session(&in_room(Phase::Begun(0)));
    assert!(has(&next, |e| matches!(e, Effect::StopMatch)));
    assert!(has(&next, |e| matches!(e, Effect::PlayOnline)));
    assert_eq!(flow.state(), State::Joining);
    flow.made(Ok(()));
    assert_eq!(flow.state(), State::Playing);
    assert!(flow.is_online());
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn leaving_a_match_or_losing_the_server_ends_on_the_online_screen() {
    let folder = temp_folder("online-end");
    let mut flow = flow(&folder);
    flow.set_name("Ada");
    flow.go_online(Ask::Quick);
    flow.session(&in_room(Phase::Room));
    flow.session(&in_room(Phase::Begun(0)));
    flow.made(Ok(()));
    flow.press(Press::PauseKey);
    let left = flow.press(Press::Pause(PauseChoice::Menu));
    assert!(has(&left, |e| matches!(
        e,
        Effect::Session(SessionAsk::Leave)
    )));
    assert!(has(&left, |e| matches!(e, Effect::StopMatch)));
    assert_eq!(flow.state(), State::Online);
    assert!(!flow.is_online());

    // Back in a match, the connection drops: said once, its room offered back.
    flow.set_name("Ada");
    flow.go_online(Ask::Quick);
    flow.session(&in_room(Phase::Room));
    flow.session(&in_room(Phase::Begun(1)));
    flow.made(Ok(()));
    flow.press(Press::PauseKey);
    flow.press(Press::Pause(PauseChoice::Settings));
    flow.press(Press::Settings(SettingsInput::Slider(Setting::Fov, 90.0)));
    flow.press(Press::Settings(SettingsInput::Page(2)));
    flow.press(Press::Settings(SettingsInput::Listen(Action::Jump)));
    let ended = Phase::Ended {
        note: Some(crate::online::Note::Lost),
        rejoin: "KXRT".into(),
    };
    let effects = flow.session(&in_room(ended));
    let kept = GameSettings::read(&GameSettings::path_in(&folder));
    assert_eq!(kept.fov_deg, 90.0, "the settings open over it are kept");
    assert_eq!(flow.settings_menu().rebinding, None, "no row waits on");
    assert!(has(&effects, |e| matches!(e, Effect::HangUp)));
    assert!(has(&effects, |e| matches!(e, Effect::StopMatch)));
    assert_eq!(flow.state(), State::Online);
    let menu = flow.online_menu();
    assert_eq!(menu.status, "The connection to the server was lost.");
    assert_eq!(menu.rejoin, "KXRT");
    let _ = std::fs::remove_dir_all(&folder);
}
