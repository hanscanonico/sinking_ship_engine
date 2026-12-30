//! The Unity game's GameSettingsTests, SessionTallyTests and KnockoutFeedTests, and the results.

use std::path::{Path, PathBuf};

use drawing::graphics_quality::{self, Preset};
use shell::game_settings::{self, GameSettings, Window};
use shell::knockout_feed::{self, KnockoutFeed};
use shell::match_results::{self, ResultsAction, ResultsPress, ResultsScreen};
use shell::session::{SessionPoints, SessionTally};
use shell::settings_menu::{SettingsInput, SettingsMenu};
use shell::{feed_text, KeyWords, Language, Seats, Words};
use sim::bonus_kind::BonusKind;
use sim::match_stats::MatchStats;
use sim::player_state::Cause;
use sim::sim_event::{EventKind, SimEvent};
use sim::snapshot_field::Snapshot;
use sim::vec4::Vec4;

fn data_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../data")
}

struct TempFile(PathBuf);

impl TempFile {
    fn new(tag: &str) -> TempFile {
        let unique = format!(
            "shell_{tag}_{}_{:?}.json",
            std::process::id(),
            std::thread::current().id()
        )
        .replace(['(', ')'], "");
        TempFile(std::env::temp_dir().join(unique))
    }

    fn path(&self) -> &Path {
        &self.0
    }

    fn write(&self, text: &str) {
        std::fs::write(&self.0, text).unwrap();
    }
}

impl Drop for TempFile {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

// ---- GameSettingsTests ----

#[test]
fn none_saved_is_the_godot_games_defaults() {
    let file = TempFile::new("defaults");
    let settings = GameSettings::read(file.path());
    assert_eq!(settings.master, 0.8);
    assert_eq!(settings.music, 0.6);
    assert_eq!(settings.effects, 1.0);
    assert_eq!(settings.mouse_deg_per_pixel, 0.12);
    assert_eq!(settings.fov_deg, 100.0);
    assert!(!settings.invert_y);
    assert!(settings.vsync);
    assert_eq!(
        settings.language, "",
        "the system's until the player picks one"
    );
}

#[test]
fn saved_settings_read_back() {
    let file = TempFile::new("saved");
    let mut settings = GameSettings {
        music: 0.25,
        invert_y: true,
        fov_deg: 95.0,
        stick_deg_per_second: 240.0,
        window: Window::Windowed,
        ..GameSettings::default()
    };
    settings.save(file.path()).unwrap();
    let read = GameSettings::read(file.path());
    assert_eq!(read.music, 0.25);
    assert!(read.invert_y);
    assert_eq!(read.fov_deg, 95.0);
    assert_eq!(read.stick_deg_per_second, 240.0);
    assert_eq!(read.window, Window::Windowed);
}

#[test]
fn how_the_sound_is_heard_is_saved_and_a_file_without_it_is_the_defaults() {
    let file = TempFile::new("heard");
    let mut settings = GameSettings {
        night_sound: true,
        mono: true,
        mute_in_background: false,
        ..GameSettings::default()
    };
    settings.save(file.path()).unwrap();
    let read = GameSettings::read(file.path());
    assert!(read.night_sound && read.mono && !read.mute_in_background);
    file.write("{\"music\": 0.3}");
    let old = GameSettings::read(file.path());
    assert!(!old.night_sound && !old.mono && old.mute_in_background);
}

#[test]
fn the_settings_say_their_version_and_a_file_without_one_reads_as_ever() {
    let file = TempFile::new("version");
    GameSettings::default().save(file.path()).unwrap();
    let saved: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(file.path()).unwrap()).unwrap();
    assert_eq!(saved["version"], game_settings::VERSION);
    file.write("{\"music\": 0.3, \"invertY\": true}");
    let read = GameSettings::read(file.path());
    assert_eq!(read.music, 0.3);
    assert!(read.invert_y);
}

#[test]
fn a_setting_out_of_its_range_is_kept_to_it() {
    let file = TempFile::new("range");
    file.write("{\"master\": 4, \"fovDeg\": 10, \"mouseDegPerPixel\": -1, \"stickDegPerSecond\": 9000, \"window\": 9}");
    let read = GameSettings::read(file.path());
    assert_eq!(read.master, 1.0);
    assert_eq!(read.fov_deg, game_settings::FOV_MIN);
    assert_eq!(read.mouse_deg_per_pixel, game_settings::MOUSE_MIN);
    assert_eq!(read.stick_deg_per_second, game_settings::STICK_MAX);
    assert_eq!(read.window, Window::Borderless);
}

#[test]
fn a_file_that_is_not_settings_is_the_defaults() {
    let file = TempFile::new("garbage");
    file.write("not json at all");
    assert_eq!(GameSettings::read(file.path()).music, 0.6);
    let _ = std::fs::remove_file(shell::files::aside(file.path()));
}

#[test]
fn the_graphics_are_the_games_own_until_picked() {
    let file = TempFile::new("graphics");
    let settings = GameSettings::read(file.path());
    assert_eq!(settings.quality, game_settings::AUTOMATIC);
    assert_eq!(settings.render_scale, game_settings::AUTOMATIC as f32);
    assert_eq!(
        settings.preset(),
        Preset::High,
        "the look as tuned, until the GPU is timed"
    );
    assert_eq!(settings.render_scale(), 1.0);
    assert_eq!(settings.max_fps, 0, "no cap");
    assert!(!settings.show_fps, "until the player asks for it");
}

const FULL_HD: u32 = 1920 * 1080;
const FAST: f32 = 0.1;
const SLOW: f32 = 9.0;

#[test]
fn a_gpu_is_timed_once_and_its_preset_found_again_from_the_file() {
    let file = TempFile::new("gpu_timed");
    let mut settings = GameSettings::default();
    settings.suit("a fast one", FULL_HD, || FAST);
    assert_eq!(settings.preset(), Preset::High);
    settings.save(file.path()).unwrap();
    let mut read = GameSettings::read(file.path());
    assert_eq!(read.timed_gpu, settings.timed_gpu);
    read.suit("a fast one", FULL_HD, || panic!("known, and on High"));
    assert_eq!(read.preset(), Preset::High);

    read.suit("a weak one", FULL_HD, || SLOW);
    assert_eq!(read.preset(), Preset::Low, "another GPU is timed anew");
    assert_eq!(read.render_scale(), 0.5, "and Low's scale comes with it");
    assert_eq!(read.quality, game_settings::AUTOMATIC, "still the game's");
}

#[test]
fn a_gpu_left_on_less_than_high_is_timed_again_and_its_best_kept() {
    let mut settings = GameSettings::default();
    settings.suit("busy", FULL_HD, || SLOW);
    assert_eq!(settings.preset(), Preset::Low);
    settings.suit("busy", FULL_HD, || FAST);
    assert_eq!(settings.preset(), Preset::High);
    let mut weak = GameSettings::default();
    weak.suit("weak", FULL_HD, || SLOW);
    weak.suit("weak", FULL_HD, || SLOW * 2.0);
    assert_eq!(weak.timed_gpu.unwrap().pass_ms, SLOW);
}

#[test]
fn a_preset_picked_is_kept_whatever_the_gpu() {
    let mut settings = GameSettings {
        quality: Preset::High as i32,
        ..GameSettings::default()
    };
    settings.suit("weak", FULL_HD, || SLOW);
    assert_eq!(settings.preset(), Preset::High);
    settings.suit("weak", FULL_HD, || panic!("nothing hangs on it"));
    let mut menu = SettingsMenu::open(0);
    menu.input(&mut settings, SettingsInput::Defaults);
    assert_eq!(
        settings.preset(),
        Preset::Low,
        "the defaults are this GPU's"
    );
}

#[test]
fn a_weak_gpu_draws_less_of_a_large_window_until_a_scale_is_picked() {
    const LAPTOP: u32 = 2560 * 1600;
    let mut settings = GameSettings::default();
    settings.suit("weak", LAPTOP, || SLOW);
    assert_eq!(settings.render_scale(), 0.35);
    let mut menu = SettingsMenu::open(0);
    menu.input(&mut settings, SettingsInput::Defaults);
    assert_eq!(settings.render_scale(), 0.35, "the defaults are this GPU's");
    settings.quality = Preset::Low as i32;
    assert_eq!(settings.render_scale(), 0.35, "Low, picked, is that Low");
    settings.quality = Preset::Medium as i32;
    assert_eq!(settings.render_scale(), 1.0);
    settings.render_scale = 0.5;
    assert_eq!(settings.render_scale(), 0.5, "the player's own");
}

#[test]
fn a_gpu_time_that_is_none_is_not_read() {
    let file = TempFile::new("gpu_none");
    for said in ["null", "0", "-3", "\"fast\""] {
        file.write(&format!("{{\"gpuName\": \"x\", \"gpuPassMs\": {said}}}"));
        assert_eq!(GameSettings::read(file.path()).timed_gpu, None, "{said}");
    }
}

#[test]
fn a_preset_brings_its_render_scale_until_one_is_picked() {
    let mut settings = GameSettings {
        quality: Preset::Low as i32,
        ..GameSettings::default()
    };
    assert_eq!(settings.render_scale(), 0.5);
    settings.render_scale = 0.8;
    assert_eq!(
        settings.render_scale(),
        0.8,
        "the player's over the preset's"
    );
    settings.quality = Preset::High as i32;
    assert_eq!(settings.render_scale(), 0.8);
}

#[test]
fn graphics_out_of_their_range_are_kept_to_them() {
    let file = TempFile::new("graphics_range");
    file.write("{\"quality\": 9, \"renderScale\": 0.05, \"maxFps\": 75}");
    let read = GameSettings::read(file.path());
    assert_eq!(read.preset(), Preset::High);
    assert_eq!(read.render_scale, graphics_quality::SCALE_MIN);
    assert_eq!(read.max_fps, 0, "a cap not on offer is none");
    assert_eq!(read.brightness, 0.0, "none said, none");
    file.write("{\"quality\": -7, \"renderScale\": 0.73, \"maxFps\": 144, \"brightness\": 7}");
    let read = GameSettings::read(file.path());
    assert_eq!(read.brightness, 1.0);
    assert_eq!(read.quality, game_settings::AUTOMATIC);
    assert_eq!(read.render_scale, 0.75, "to the nearest 5 %");
    assert_eq!(read.max_fps, 144);
}

#[test]
fn saved_graphics_read_back() {
    let file = TempFile::new("graphics_saved");
    GameSettings {
        quality: 1,
        render_scale: 0.6,
        max_fps: 60,
        show_fps: false,
        brightness: -0.5,
        press_to_hold: true,
        stick_dead_zone: 0.3,
        swap_sticks: true,
        ..GameSettings::default()
    }
    .save(file.path())
    .unwrap();
    let read = GameSettings::read(file.path());
    assert_eq!(read.brightness, -0.5);
    assert!(read.press_to_hold);
    assert_eq!((read.stick_dead_zone, read.swap_sticks), (0.3, true));
    assert!(!GameSettings::default().press_to_hold);
    assert_eq!(read.preset(), Preset::Medium);
    assert_eq!(read.render_scale(), 0.6);
    assert_eq!(read.max_fps, 60);
    assert!(!read.show_fps);
}

#[test]
fn the_language_is_saved_with_the_other_settings() {
    let file = TempFile::new("language");
    GameSettings {
        language: "es".into(),
        ..GameSettings::default()
    }
    .save(file.path())
    .unwrap();
    assert_eq!(GameSettings::read(file.path()).language, "es");
    GameSettings {
        language: "klingon".into(),
        ..GameSettings::default()
    }
    .save(file.path())
    .unwrap();
    assert_eq!(
        GameSettings::read(file.path()).language,
        "",
        "a language not on offer is none"
    );
}

#[test]
fn the_time_of_day_is_one_on_offer() {
    let file = TempFile::new("dusk");
    file.write("{\"timeOfDay\": \"dusk\"}");
    assert_eq!(GameSettings::read(file.path()).time_of_day, "dusk");
    file.write("{\"timeOfDay\": \"midnight\"}");
    assert_eq!(GameSettings::read(file.path()).time_of_day, "afternoon");
}

// ---- SessionTallyTests ----

const NAMES: [&str; 4] = ["You", "Bot 1", "Bot 2", "Bot 3"];

fn names() -> Vec<String> {
    NAMES.iter().map(|name| name.to_string()).collect()
}

fn table() -> SessionPoints {
    SessionPoints::load(&data_root())
}

fn row(points: &SessionPoints, seats: i32) -> Vec<i32> {
    (1..=seats)
        .map(|place| points.for_place(place, seats))
        .collect()
}

fn seat_out(tick: i32, seat: i32, place: i32, credit: i32) -> SimEvent {
    SimEvent::seat_out(tick, seat, place, Cause::Cold, credit, -1)
}

/// Stats of a match ended with these seats placed 1st, 2nd, … in turn.
fn ended(order: &[i32]) -> MatchStats {
    let mut stats = MatchStats::new(order.len() as i32, 0);
    let mut events = Vec::new();
    for at in (1..order.len()).rev() {
        events.push(seat_out(90 + at as i32, order[at], at as i32 + 1, -1));
    }
    events.push(SimEvent::match_ended(120, order[0]));
    stats.add(&events);
    stats
}

fn rows(tally: &SessionTally) -> Vec<String> {
    tally
        .standings()
        .iter()
        .map(|line| format!("{} {} {}", line.name, line.points, line.rank))
        .collect()
}

#[test]
fn the_points_table_is_data_and_valid() {
    let points = table();
    assert!(points.problems().is_empty());
    assert_eq!(points.by_place, [10, 7, 5, 4, 3, 2, 1, 0]);
}

#[test]
fn a_full_match_reads_the_table_straight() {
    assert_eq!(row(&table(), 8), [10, 7, 5, 4, 3, 2, 1, 0]);
}

#[test]
fn fewer_seats_spread_over_the_table() {
    let points = table();
    assert_eq!(row(&points, 1), [10], "alone, the win is the top");
    assert_eq!(row(&points, 2), [10, 0]);
    assert_eq!(row(&points, 4), [10, 5, 2, 0]);
    assert_eq!(row(&points, 6), [10, 7, 4, 3, 1, 0]);
    assert_eq!(
        points.for_place(0, 4),
        0,
        "a seat never placed earns nothing"
    );
}

#[test]
fn a_bad_table_says_so() {
    let bad = |by_place: Vec<i32>| SessionPoints { by_place }.problems().len();
    assert_eq!(bad(vec![5, 7, 0]), 1, "a worse place worth more");
    assert_eq!(bad(vec![3, -1]), 1, "negative points");
    assert_eq!(bad(vec![]), 1, "no places");
}

#[test]
fn three_matches_add_up_by_name() {
    let mut tally = SessionTally::new(table());
    tally.begin(4, false);
    tally.count(&ended(&[0, 1, 2, 3]), &names());
    tally.begin(4, true);
    tally.count(&ended(&[2, 0, 1, 3]), &names());
    tally.begin(4, true);
    tally.count(&ended(&[0, 2, 3, 1]), &names());
    assert_eq!(tally.matches(), 3);
    assert_eq!(
        rows(&tally),
        ["You 25 1", "Bot 2 17 2", "Bot 1 7 3", "Bot 3 2 4"],
        "most points first"
    );
}

#[test]
fn level_points_share_a_rank() {
    let mut tally = SessionTally::new(table());
    tally.begin(2, false);
    tally.count(&ended(&[0, 1]), &names());
    tally.begin(2, true);
    tally.count(&ended(&[1, 0]), &names());
    assert_eq!(
        rows(&tally),
        ["You 10 1", "Bot 1 10 1"],
        "in the order first counted"
    );
}

#[test]
fn a_match_not_ended_counts_nothing() {
    let mut tally = SessionTally::new(table());
    tally.begin(2, false);
    tally.count(&MatchStats::new(2, 0), &names());
    assert_eq!(tally.matches(), 0);
}

#[test]
fn a_new_play_or_the_menu_starts_a_new_session() {
    let mut tally = SessionTally::new(table());
    tally.begin(4, false);
    tally.count(&ended(&[0, 1, 2, 3]), &names());
    tally.begin(4, false);
    assert_eq!(tally.matches(), 0, "a Play is a new session");
    assert!(tally.standings().is_empty());
    tally.count(&ended(&[0, 1, 2, 3]), &names());
    tally.reset();
    assert_eq!(tally.matches(), 0, "the menu ends it");
    assert!(tally.standings().is_empty());
}

#[test]
fn another_seat_count_starts_a_new_session() {
    let mut tally = SessionTally::new(table());
    tally.begin(4, false);
    tally.count(&ended(&[0, 1, 2, 3]), &names());
    tally.begin(2, true);
    assert_eq!(tally.matches(), 0, "a rematch of other seats starts afresh");
    tally.count(&ended(&[1, 0]), &names());
    assert_eq!(rows(&tally), ["Bot 1 10 1", "You 0 2"]);
    tally.count(&ended(&[0, 1, 2, 3]), &names());
    assert_eq!(
        tally.matches(),
        1,
        "a match of other seats counted is a new session too"
    );
}

#[test]
fn the_out_plate_is_due_once_the_seat_is_out_and_the_match_goes_on() {
    let mut stats = MatchStats::new(4, 0);
    assert!(!match_results::out_due(Some(&stats), 0), "still in");
    stats.add(&[seat_out(90, 0, 4, -1)]);
    assert!(
        match_results::out_due(Some(&stats), 0),
        "out, the match going on"
    );
    assert!(
        !match_results::out_due(Some(&stats), 1),
        "another seat still in"
    );
    assert!(
        !match_results::out_due(Some(&stats), -1),
        "nobody played: a watcher's match"
    );
    assert!(!match_results::out_due(None, 0));
    stats.add(&[
        seat_out(95, 2, 3, -1),
        seat_out(97, 3, 2, -1),
        SimEvent::match_ended(120, 1),
    ]);
    assert!(
        !match_results::out_due(Some(&stats), 0),
        "the match over: the results' turn"
    );
}

#[test]
fn a_press_is_heard_once_the_guard_is_past_and_only_where_it_does_something() {
    let mut screen = ResultsScreen::default();
    screen.update(10.0, true, false);
    assert!(screen.out_up());
    assert_eq!(
        screen.press(10.2, ResultsPress::Pause, false, false),
        None,
        "inside the guard"
    );
    assert_eq!(
        screen.press(11.0, ResultsPress::Quit, false, false),
        None,
        "the out plate has no quit"
    );
    assert_eq!(
        screen.press(11.0, ResultsPress::Pause, false, false),
        Some(ResultsAction::Watch)
    );
    assert!(!screen.out_up(), "watching on closes it");
    screen.update(12.0, true, false);
    assert!(!screen.out_up(), "offered once a match");
    screen.update(20.0, false, true);
    assert!(screen.shown());
    assert_eq!(screen.press(20.5, ResultsPress::Again, false, false), None);
    assert_eq!(
        screen.press(21.0, ResultsPress::Again, false, true),
        None,
        "not while her sinking is worked out"
    );
    assert_eq!(
        screen.press(21.0, ResultsPress::WatchReplay, false, false),
        None,
        "no replay to watch"
    );
    assert_eq!(
        screen.press(21.0, ResultsPress::WatchReplay, true, false),
        Some(ResultsAction::WatchReplay)
    );
    assert_eq!(
        screen.press(21.0, ResultsPress::Again, false, false),
        Some(ResultsAction::Again)
    );
}

// ---- KnockoutFeedTests ----

const COLD: Cause = Cause::Cold;

fn out_line(names: &[&str], out: i32, credit: i32, own: i32, cause: Cause, aboard: bool) -> String {
    let names: Vec<String> = names.iter().map(|name| name.to_string()).collect();
    feed_text::out(
        &Language::english(),
        &names,
        out,
        credit,
        own,
        cause,
        aboard,
    )
}

#[test]
fn a_line_names_the_shover_and_the_shoved() {
    assert_eq!(
        out_line(&NAMES, 3, 2, 0, COLD, false),
        "Bot 2 shoved Bot 3 into the sea"
    );
    assert_eq!(
        out_line(&NAMES, 3, -1, 0, COLD, false),
        "Bot 3 went into the sea"
    );
    assert_eq!(
        out_line(&NAMES, 3, 0, 0, COLD, false),
        "You shoved Bot 3 into the sea"
    );
    assert_eq!(
        out_line(&NAMES, 0, 1, 0, COLD, false),
        "Bot 1 shoved you into the sea"
    );
    assert_eq!(
        out_line(&NAMES, 0, -1, 0, COLD, false),
        "You went into the sea"
    );
}

#[test]
fn you_is_the_own_seat_whatever_its_name() {
    let named = ["Ann", "Bob", "Bea", "Di"];
    assert_eq!(
        out_line(&named, 0, 2, 2, COLD, false),
        "You shoved Ann into the sea"
    );
    assert_eq!(
        out_line(&named, 2, 1, 2, COLD, false),
        "Bob shoved you into the sea"
    );
    assert_eq!(
        out_line(&named, 2, -1, 2, COLD, false),
        "You went into the sea"
    );
    assert_eq!(
        out_line(&named, 2, 1, -1, COLD, false),
        "Bob shoved Bea into the sea",
        "a watcher has no own seat"
    );
}

#[test]
fn a_seat_out_with_her_went_down_with_her() {
    assert_eq!(
        out_line(&NAMES, 0, -1, 0, Cause::WithHer, false),
        "You went down with her"
    );
    assert_eq!(
        out_line(&NAMES, 3, 1, 0, Cause::WithHer, false),
        "Bot 3 went down with her",
        "whoever shoved it last"
    );
}

#[test]
fn a_seat_out_aboard_is_the_colds() {
    assert_eq!(out_line(&NAMES, 0, -1, 0, COLD, true), "The cold got you");
    assert_eq!(out_line(&NAMES, 1, -1, 0, COLD, true), "The cold got Bot 1");
    assert_eq!(
        out_line(&NAMES, 0, -1, 0, COLD, false),
        "You went into the sea"
    );
    assert_eq!(
        out_line(&NAMES, 0, 1, 0, COLD, true),
        "Bot 1 shoved you into the sea",
        "a shove keeps its credit"
    );
}

#[test]
fn a_seat_out_of_breath_drowned() {
    for aboard in [false, true] {
        assert_eq!(
            out_line(&NAMES, 0, -1, 0, Cause::Drowned, aboard),
            "You drowned"
        );
        assert_eq!(
            out_line(&NAMES, 1, -1, 0, Cause::Drowned, aboard),
            "Bot 1 drowned"
        );
    }
    assert_eq!(
        out_line(&NAMES, 1, 2, 0, Cause::Drowned, false),
        "Bot 2 shoved Bot 1 into the sea"
    );
}

#[test]
fn a_bonus_names_its_kind_and_its_room_or_who_took_it() {
    let en = Language::english();
    let kind = BonusKind {
        title: "Double life".into(),
        mark: Vec4::new(0.2, 0.4, 1.0, 1.0),
        ..BonusKind::default()
    };
    let named: Vec<String> = ["Ann", "Bob", "Bea", "Di"]
        .iter()
        .map(|n| n.to_string())
        .collect();
    assert_eq!(
        feed_text::came(&en, &kind, "engine_room"),
        "Double life: Engine Room"
    );
    assert_eq!(
        feed_text::taken(&en, &names(), 0, 0, &kind),
        "You took Double life"
    );
    assert_eq!(
        feed_text::taken(&en, &named, 3, 0, &kind),
        "Di took Double life"
    );
    let ink = knockout_feed::ink(&kind);
    assert!((ink[2] - 1.0).abs() < 1e-6);
    assert!(
        (ink[0] - (0.2 + 0.8 * knockout_feed::INK_LIGHTER)).abs() < 1e-6,
        "its mark, lightened"
    );
}

/// Bonus lines only where the own seat is in them (ADR 0113); one come loose is always said.
#[test]
fn bonus_lines_are_the_own_seats_alone() {
    let en = Language::english();
    let keys = KeyWords::keyboard(&en);
    let seats = Seats::offline();
    let words = Words::new(&en, &keys, &seats);
    let config = bots::config("steamer", 1701, 4);
    let mut sim = sim::match_sim::MatchSim::new(config);
    let snapshot = sim.snapshot();
    let mut feed = KnockoutFeed::new();
    feed.setup_named(names(), 0);
    let taken = |seat: i32| SimEvent::bonus_taken(100, seat, 0, -1);
    let knocked = |seat: i32, by: i32| SimEvent::bonus_knocked_loose(100, seat, 0, by);
    let between_bots = [knocked(2, 3), taken(3), knocked(3, 2), taken(2)];
    feed.add(&words, Some(&sim), &snapshot, &between_bots);
    assert!(feed.lines().is_empty(), "{:?}", feed.lines());
    feed.add(
        &words,
        Some(&sim),
        &snapshot,
        &[
            taken(0),
            knocked(0, 3),
            knocked(2, 0),
            SimEvent::bonus_came(100, 0, -1),
        ],
    );
    let texts: Vec<String> = feed.lines().iter().map(|l| l.text.clone()).collect();
    assert_eq!(
        texts,
        [
            "You took Double life",
            "Bot 3 knocked Double life loose from you",
            "You knocked Double life loose from Bot 2",
            "Double life is up for grabs"
        ]
    );
}

/// Those below from the start are told in one line, in every language (ADR 0610).
#[test]
fn bonuses_below_are_told_in_one_line() {
    let below = [SimEvent::new(EventKind::BonusesBelow, 90, -1)];
    let mut told = std::collections::BTreeSet::new();
    for language in ["en", "de", "es", "fr", "it"] {
        let lang = Language::load(language, std::path::Path::new(&bots::data_root()));
        let keys = KeyWords::keyboard(&lang);
        let seats = Seats::offline();
        let words = Words::new(&lang, &keys, &seats);
        let mut feed = KnockoutFeed::new();
        feed.setup_named(names(), 0);
        feed.add(&words, None, &Snapshot::new(), &below);
        assert_eq!(feed.lines().len(), 1, "{language}");
        told.insert(feed.lines()[0].text.clone());
    }
    assert!(told.contains("Bonuses lie below, until the water takes them"));
    assert_eq!(told.len(), 5, "each in its own words: {told:?}");
}

#[test]
fn lines_stand_four_at_most_and_fade_and_go() {
    let en = Language::english();
    let keys = KeyWords::keyboard(&en);
    let seats = Seats::offline();
    let words = Words::new(&en, &keys, &seats);
    let snapshot = Snapshot::new();
    let out = |seat: i32, credit: i32| seat_out(100, seat, 0, credit);
    let texts = |feed: &KnockoutFeed| -> Vec<String> {
        feed.lines().iter().map(|l| l.text.clone()).collect()
    };
    let mut feed = KnockoutFeed::new();
    feed.add(&words, None, &snapshot, &[out(2, 1)]);
    assert!(feed.lines().is_empty(), "nothing before a match is set up");
    feed.setup_named(names(), 0);
    feed.add(
        &words,
        None,
        &snapshot,
        &[out(2, 1), SimEvent::new(EventKind::Landed, 10, 3)],
    );
    assert_eq!(
        texts(&feed),
        ["Bot 1 shoved Bot 2 into the sea"],
        "from SeatOut only"
    );
    feed.add(
        &words,
        None,
        &snapshot,
        &[out(3, -1), out(1, 0), out(0, 3), out(2, -1)],
    );
    assert_eq!(
        texts(&feed),
        [
            "Bot 3 went into the sea",
            "You shoved Bot 1 into the sea",
            "Bot 3 shoved you into the sea",
            "Bot 2 went into the sea"
        ],
        "the newest at the bottom, four at most"
    );
    feed.tick(knockout_feed::LINE_SECONDS - 0.5);
    assert_eq!(feed.lines().len(), 4, "standing still");
    assert!(
        (feed.lines()[0].opacity() - 0.5).abs() < 1e-4,
        "fading over its last second"
    );
    feed.tick(0.6);
    assert!(feed.lines().is_empty(), "gone once it has stood its time");
    feed.add(&words, None, &snapshot, &[out(3, -1)]);
    feed.setup_named(names(), 0);
    assert!(feed.lines().is_empty(), "a new match clears it");
}

#[test]
fn a_tackle_a_kick_and_a_pull_are_said_where_the_own_seat_is_in_them() {
    let en = Language::english();
    assert_eq!(
        feed_text::tackled(&en, &names(), 0, 2, 0),
        "Bot 2 slide-tackled you"
    );
    assert_eq!(
        feed_text::tackled(&en, &names(), 1, 0, 0),
        "You slide-tackled Bot 1"
    );
    assert_eq!(
        feed_text::tackled(&en, &names(), 1, 3, 0),
        "Bot 3 slide-tackled Bot 1"
    );
    assert_eq!(
        feed_text::kicked(&en, &names(), 0, 2, 0),
        "You kicked Bot 2"
    );
    assert_eq!(
        feed_text::kicked(&en, &names(), 3, 0, 0),
        "Bot 3 kicked you"
    );
    assert_eq!(
        feed_text::pulled_in(&en, &names(), 0, 1, 0),
        "Bot 1 dragged you toward the sea"
    );
    assert_eq!(
        feed_text::pulled_in(&en, &names(), 2, 0, 0),
        "You dragged Bot 2 toward the sea"
    );
    let fr = Language::load("fr", &data_root());
    assert_eq!(
        feed_text::kicked(&fr, &names(), 3, 1, 0),
        "Bot 3 a donné un coup de pied à Bot 1"
    );

    let keys = KeyWords::keyboard(&en);
    let seats = Seats::offline();
    let words = Words::new(&en, &keys, &seats);
    let mut feed = KnockoutFeed::new();
    feed.setup_named(names(), 0);
    let event = |kind: EventKind, seat: i32, target: i32| {
        let mut made = SimEvent::new(kind, 10, seat);
        made.target = target;
        made
    };
    feed.add(
        &words,
        None,
        &Snapshot::new(),
        &[
            event(EventKind::Tackled, 1, 2),
            event(EventKind::Kicked, 3, 1),
            event(EventKind::Tackled, 0, 3),
            event(EventKind::PulledIn, 2, 0),
            event(EventKind::Kicked, 2, 0),
        ],
    );
    let texts: Vec<&str> = feed.lines().iter().map(|l| l.text.as_str()).collect();
    assert_eq!(
        texts,
        [
            "Bot 3 slide-tackled you",
            "You dragged Bot 2 toward the sea",
            "Bot 2 kicked you"
        ],
        "only those the own seat is in"
    );
}
