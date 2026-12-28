//! The menus' models (the Unity game's CodeSlotsTests and CreditsTextTests among them).

use std::path::PathBuf;
use std::sync::Arc;

use drawing::dusk::TimeOfDay;
use shell::code_slots::{self, CodeSlots};
use shell::credits::{self, Kind};
use shell::main_menu::{self, MainMenu, MenuAction, MenuInput};
use shell::pause_menu::{self, PauseAction, PauseChoice};
use shell::{KeyWords, Language, Seats, Words};
use sim::match_choices::MatchChoices;
use sim::match_rules::MatchRules;
use sim::match_sim::MatchSim;

fn data_root() -> PathBuf {
    PathBuf::from(bots::data_root())
}

fn rules() -> Arc<MatchRules> {
    Arc::new(
        MatchRules::load(&bots::data_root(), MatchRules::DEFAULT_PATH).expect("the match rules"),
    )
}

// ---- CodeSlotsTests ----

#[test]
fn a_letter_typed_fills_its_slot_and_moves_on() {
    let mut slots = CodeSlots::new();
    assert_eq!(slots.type_letter(0, 'k'), 1, "either case, upper-cased");
    assert_eq!(
        slots.type_letter(1, 'I'),
        1,
        "an I is taken and left out, the focus staying"
    );
    assert_eq!(slots.type_letter(1, '3'), -1, "a digit is not taken");
    assert_eq!(slots.type_letter(1, 'B'), 2);
    assert_eq!(slots.type_letter(2, 'C'), 3);
    assert_eq!(
        slots.type_letter(3, 'D'),
        code_slots::CODE_LENGTH as i32,
        "past the last slot"
    );
    assert_eq!(slots.code(), "KBCD");
}

#[test]
fn backspace_empties_its_slot_else_the_one_before() {
    let mut slots = CodeSlots::new();
    slots.set("AB");
    assert_eq!(slots.erase(2), 1, "an empty slot clears the one before");
    assert_eq!(slots.code(), "A");
    assert_eq!(slots.erase(0), 0);
    assert_eq!(slots.erase(0), 0, "the first stays the first");
    assert_eq!(slots.code(), "");
}

#[test]
fn a_slot_turns_round_the_code_letters() {
    let mut slots = CodeSlots::new();
    slots.turn(0, 1);
    assert_eq!(
        slots.get(0),
        Some('A'),
        "an empty slot turned up starts at the first"
    );
    slots.turn(1, -1);
    assert_eq!(slots.get(1), Some('Z'), "and turned down at the last");
    slots.turn(1, 1);
    assert_eq!(slots.get(1), Some('A'), "round from the last to the first");
    slots.turn(0, -1);
    assert_eq!(slots.get(0), Some('Z'));
    slots.set("H");
    slots.turn(0, 1);
    assert_eq!(slots.get(0), Some('J'), "past the I nobody can read apart");
}

#[test]
fn a_paste_fills_the_codes_letters_only() {
    let mut slots = CodeSlots::new();
    slots.set("w-x y!zzz");
    assert_eq!(
        slots.code(),
        "WXYZ",
        "the code's letters, the rest left out, no more than its length"
    );
    slots.set("");
    assert_eq!(slots.code(), "");
    assert_eq!(code_slots::letters("abcdef"), "ABCD");
}

// ---- CreditsTextTests ----

#[test]
fn a_link_is_its_words_and_its_address() {
    assert_eq!(
        credits::plain("[Poly Haven](https://polyhaven.com) and `code`"),
        "Poly Haven (https://polyhaven.com) and code"
    );
    assert_eq!(credits::plain("[a](a) **b**"), "a b");
}

#[test]
fn a_table_is_a_line_a_row_without_its_header() {
    let lines = credits::from(
        "## Sounds\n\nCopied as it is\ninto the game.\n\n| File | Licence |\n| --- | --- |\n| `ship/horn` | CC0 1.0 |\n\n- one rule\n",
    );
    assert_eq!(
        lines,
        [
            (Kind::Heading, "Sounds".to_string()),
            (
                Kind::Paragraph,
                "Copied as it is into the game.".to_string()
            ),
            (Kind::Row, "ship/horn · CC0 1.0".to_string()),
            (Kind::Item, "one rule".to_string()),
        ]
    );
}

fn asset(name: &str) -> String {
    let assets = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../assets");
    std::fs::read_to_string(assets.join(name)).unwrap_or_else(|e| panic!("{name}: {e}"))
}

#[test]
fn the_credits_are_for_players() {
    let lines = credits::lines(&Language::english(), &asset("CREDITS.md"));
    assert_eq!(lines[0], (Kind::Heading, credits::NAME.to_string()));
    let headings = lines.iter().filter(|(kind, _)| *kind == Kind::Heading);
    assert!(headings.count() > 5);
    for note in [
        "ADR",
        "sinking_ship",
        "assets/",
        "tools/",
        ".py",
        ".md",
        "`",
        "](",
    ] {
        let found = lines.iter().find(|(_, text)| text.contains(note));
        assert_eq!(found, None, "a developer's note: {note}");
    }
}

/// A source added to the registers is added to the credits.
#[test]
fn the_credits_name_everyone_the_registers_do() {
    let credited = asset("CREDITS.md");
    let mut authors: Vec<String> = Vec::new();
    for row in asset("SOURCES.md").lines() {
        let cells: Vec<&str> = row.split('|').map(str::trim).collect();
        if row.contains("polyhaven.com/a/") && !cells[3].starts_with('(') {
            authors.extend(cells[3].split(", ").map(str::to_string));
        }
    }
    let sounds = asset("audio/SOURCES.md");
    let by = |after: &str| {
        after
            .split([';', '|', '\n'])
            .next()
            .unwrap()
            .trim()
            .to_string()
    };
    for recording in sounds.split("](https://freesound.org/s/").skip(1) {
        let (_, after) = recording.split_once(") by ").expect("its author");
        authors.push(by(after));
    }
    for page in sounds.split("](https://freesound.org/people/").skip(1) {
        authors.push(page.split('/').next().unwrap().to_string());
    }
    assert!(authors.len() > 200, "{} sources read", authors.len());
    for author in &authors {
        assert!(
            credited.contains(author.as_str()),
            "{author} is not credited"
        );
    }
}

// ---- The main menu ----

fn menu() -> MainMenu {
    let mut choices = MatchChoices::new();
    choices.ship = "steamer".into();
    MainMenu::new(&data_root(), &rules(), &choices, TimeOfDay::Afternoon)
}

#[test]
fn the_menu_offers_the_fleet_the_tiers_and_the_seats_a_ship_takes() {
    let en = Language::english();
    let menu = menu();
    let ships = menu.ships(&en);
    assert!(
        ships.shown.contains(&"Steamer".to_string()),
        "{:?}",
        ships.shown
    );
    assert_eq!(ships.shown[ships.index as usize], "Steamer");
    assert!(!menu.tiers(&en).shown.is_empty());
    let layout = menu.picked_layout().expect("her layout").clone();
    assert_eq!(menu.seat_counts.first(), Some(&layout.min_seats));
    assert_eq!(menu.seat_counts.last(), Some(&layout.max_seats));
    assert_eq!(menu.times(&en).shown, ["Afternoon", "Dusk", "Night"]);
    assert!(!menu.custom_open, "nothing custom, the fold is shut");
    assert_eq!(menu.fold(&en), "+ Custom match");
}

#[test]
fn play_makes_the_choices_or_says_what_is_wrong() {
    let rules = rules();
    let mut menu = menu();
    assert!(menu
        .input(&rules, MenuInput::Seed("17a01".into()))
        .is_none());
    assert_eq!(menu.seed, "1701", "the seed field keeps digits");
    match menu.input(&rules, MenuInput::Watch) {
        Some(MenuAction::Play(choices)) => {
            assert_eq!(choices.ship, "steamer");
            assert_eq!(choices.seed_text, "1701");
            assert!(choices.watch);
        }
        other => panic!("Watch plays: {other:?}"),
    }
    menu.set_baking(&Language::english(), true);
    assert!(
        menu.input(&rules, MenuInput::Play).is_none(),
        "held while her sinking is worked out"
    );
    assert_eq!(menu.problem, main_menu::WORKING);
    menu.set_baking(&Language::english(), false);
    menu.seat_counts = vec![99];
    menu.seats = 0;
    assert!(
        menu.input(&rules, MenuInput::Play).is_none(),
        "seats she cannot take"
    );
    assert!(!menu.problem.is_empty());
}

#[test]
fn the_other_buttons_ask_the_game() {
    let rules = rules();
    let mut menu = menu();
    assert!(matches!(
        menu.input(&rules, MenuInput::Time(1)),
        Some(MenuAction::PickTime(TimeOfDay::Dusk))
    ));
    assert_eq!(menu.time, TimeOfDay::Dusk);
    assert!(matches!(
        menu.input(&rules, MenuInput::Settings),
        Some(MenuAction::OpenSettings)
    ));
    assert!(matches!(
        menu.input(&rules, MenuInput::Credits),
        Some(MenuAction::OpenCredits)
    ));
    assert!(matches!(
        menu.input(&rules, MenuInput::Replays),
        Some(MenuAction::OpenReplays)
    ));
    assert!(matches!(
        menu.input(&rules, MenuInput::Quit),
        Some(MenuAction::Quit)
    ));
    menu.input(&rules, MenuInput::Fold);
    assert!(menu.custom_open);
}

#[test]
fn the_eye_frames_her_right_of_the_plate() {
    let config = bots::config("steamer", 1701, 4);
    let sim = MatchSim::create(&config);
    let (middle, length) = main_menu::frame(&config.ship);
    assert!(length >= 10.0);
    let pose = sim.schedule.pose_at(0);
    let eye = main_menu::eye(middle, length, &pose, 0.0, 60.0, 16.0 / 9.0);
    let off = ((eye.eye.x - middle.x).powi(2) + (eye.eye.z - middle.z).powi(2)).sqrt();
    assert!(off > length * 0.25, "far enough off to see her whole");
    assert!(
        (eye.eye.y - main_menu::HEIGHT as f64).abs() < 1e-6,
        "at its height, no drift at time 0"
    );
    assert!(eye.pitch.abs() < 0.5);
}

// ---- The pause ----

#[test]
fn the_pause_lists_the_keys_and_its_buttons_ask_the_game() {
    let en = Language::english();
    let keys = KeyWords::keyboard(&en);
    let seats = Seats::offline();
    let words = Words::new(&en, &keys, &seats);
    let model = pause_menu::model(&words, false);
    assert_eq!(model.title, "Paused");
    assert!(model
        .controls
        .ends_with("\nQ / E to switch once you are out"));
    let out = pause_menu::model(&words, true);
    assert_eq!(
        out.controls, "Q / E to switch   ·   C free camera\nB ghost   ·   V follow",
        "a watcher's keys are the view's"
    );
    assert!(pause_menu::shown(true, false, false));
    assert!(!pause_menu::shown(true, true, false), "not over the menu");
    assert_eq!(pause_menu::choose(PauseChoice::Menu), PauseAction::ToMenu);
    assert_eq!(pause_menu::choose(PauseChoice::Resume), PauseAction::Resume);
}
