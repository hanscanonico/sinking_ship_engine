//! The Unity game's LanguageTests, HudTextTests, DialTextTests, ResultsTextTests, MenuTextTests.

#![expect(
    clippy::approx_constant,
    reason = "the Unity tests' 3.14 is a heel, not pi"
)]

use shell::keys::Action;
use std::path::PathBuf;

use shell::language::{self, Language};
use shell::{dial_text, hud_text, menu_text, results_text, KeyWords, PoCatalog, Seats, Words};
use sim::match_stats::MatchStats;
use sim::player_state::Cause;
use sim::ship_blocker::ShipBlocker;
use sim::ship_layout::ShipLayout;
use sim::ship_lift::ShipLift;
use sim::ship_platform::ShipPlatform;
use sim::ship_room::ShipRoom;
use sim::snapshot_field::{SnapValue, Snapshot};
use sim::ticks::Ticks;
use std::sync::Arc;

fn data_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../data")
}

fn french() -> Language {
    Language::load("fr", &data_root())
}

fn spanish() -> Language {
    Language::load("es", &data_root())
}

fn say<R>(lang: &Language, said: impl FnOnce(&Words) -> R) -> R {
    let keys = KeyWords::keyboard(lang);
    let seats = Seats::offline();
    said(&Words::new(lang, &keys, &seats))
}

fn seats(outs: &[bool]) -> Vec<Arc<Snapshot>> {
    outs.iter()
        .map(|out| {
            let mut seat = Snapshot::new();
            seat.insert("out".into(), SnapValue::Bool(*out));
            Arc::new(seat)
        })
        .collect()
}

// ---- LanguageTests ----

#[test]
fn the_reader_reads_entries_contexts_run_on_strings_and_escapes() {
    let catalog = PoCatalog::parse(concat!(
        "# a comment\n",
        "msgid \"\"\nmsgstr \"\"\n\"Language: fr\\n\"\n\n",
        "msgid \"Play\"\nmsgstr \"Jouer\"\n\n",
        "msgctxt \"replay\"\nmsgid \"Play\"\nmsgstr \"Lecture\"\n\n",
        "msgid \"\"\n\"Two \"\n\"lines\\n%s\"\nmsgstr \"Deux \"\n\"lignes\\n%s\"\n\n",
        "msgid \"Say \\\"hi\\\"\"\nmsgstr \"Dis « salut » \\\\\"\n\n",
        "msgid \"Untranslated\"\nmsgstr \"\"\n\n",
        "msgid \"%d seat\"\nmsgid_plural \"%d seats\"\nmsgstr[0] \"%d joueur\"\nmsgstr[1] \"%d joueurs\"\n",
    ));
    assert_eq!(catalog.find("Play", ""), Some("Jouer"));
    assert_eq!(
        catalog.find("Play", "replay"),
        Some("Lecture"),
        "a msgctxt tells two uses apart"
    );
    assert_eq!(
        catalog.find("Two lines\n%s", ""),
        Some("Deux lignes\n%s"),
        "a string run over several lines"
    );
    assert_eq!(catalog.find("Say \"hi\"", ""), Some("Dis « salut » \\"));
    assert_eq!(
        catalog.find("Untranslated", ""),
        None,
        "an empty msgstr is no translation"
    );
    assert_eq!(catalog.find("", ""), None, "the header is no entry");
    assert_eq!(
        catalog.find("%d seat", ""),
        Some("%d joueur"),
        "a plural keeps its first form"
    );
    assert_eq!(catalog.count(), 5);
}

#[test]
fn a_missing_text_stays_english() {
    assert_eq!(
        Language::english().t("Play"),
        "Play",
        "nothing loaded is English"
    );
    let fr = french();
    assert_eq!(fr.t("Play"), "Jouer");
    assert_eq!(fr.t("No such words anywhere"), "No such words anywhere");
    assert_eq!(fr.t_in("Play", "no such context"), "Play");
    assert_eq!(fr.t(""), "");
    assert_eq!(Language::load("en", &data_root()).t("Play"), "Play");
}

#[test]
fn a_pattern_is_filled_in_with_its_placeholders_in_order() {
    let en = Language::english();
    assert_eq!(
        shell::f!(en, "%s — %s of %d", "Overboard", "4th", 6),
        "Overboard — 4th of 6"
    );
    assert_eq!(en.format("Seed %d", &[1701i64.into()]), "Seed 1701");
    assert_eq!(en.format("%.0f%% of her", &[41.6.into()]), "42% of her");
    assert_eq!(
        en.format("%.0f%% of her", &["41".into()]),
        "41% of her",
        "a number given written stands"
    );
    assert_eq!(en.format("100% sure", &[]), "100% sure", "a lone % is a %");
    let fr = french();
    assert_eq!(
        shell::f!(fr, "Seats left %d / %d", 3, 8),
        "Encore en lice 3 / 8"
    );
    assert_eq!(
        shell::f!(fr, "%s shoved %s into the sea", "Bot 1", "Vous"),
        "Bot 1 a poussé Vous à la mer"
    );
    assert_eq!(
        fr.format("%.1f", &[2.5.into()]),
        "2,5",
        "the decimal mark is the language's"
    );
}

#[test]
fn the_language_is_the_runs_then_the_saved_then_the_systems() {
    assert_eq!(language::pick("fr_CA"), "fr");
    assert_eq!(language::pick("es-MX"), "es");
    assert_eq!(language::pick("de_AT"), "de");
    assert_eq!(language::pick("it-CH"), "it");
    assert_eq!(language::pick("nl"), language::SOURCE);
    assert_eq!(language::pick(""), language::SOURCE);
    assert_eq!(language::chosen("es", "fr", "en"), "es");
    assert_eq!(language::chosen("", "fr", "es"), "fr");
    assert_eq!(language::chosen("", "", "es"), "es");
    assert_eq!(language::chosen("", "", "ja"), "en");
    assert_eq!(language::codes(), ["en", "fr", "es", "de", "it"]);
}

#[test]
fn the_hud_speaks_french() {
    let fr = french();
    say(&fr, |words| {
        assert_eq!(words.seat_name(0), "Vous");
        assert_eq!(words.seat_name(3), "Bot 3");
        assert_eq!(words.ordinal(1), "1er");
        assert_eq!(words.ordinal(4), "4e");
        assert_eq!(words.goal(true), "Restez à bord tant que le navire flotte.");
        assert_eq!(
            words.spectating_from(
                &hud_text::OutLine {
                    cause: Cause::Cold,
                    place: 5,
                    seats: 8,
                    aboard: false,
                },
                &hud_text::ViewLine {
                    eyes: 3,
                    ..Default::default()
                }
            ),
            "À la mer — 5e sur 8   ·   à travers les yeux de Bot 3\nQ / E pour changer   ·   C caméra libre\nB fantôme"
        );
        assert!(words.controls().starts_with(
            "WASD se déplacer  ·  Espace sauter  ·  F / clic gauche pousser  ·  Maj / clic droit tenir bon"
        ), "{}", words.controls());
        assert_eq!(
            words.climb(),
            "Maintenez W pour grimper",
            "forward held, as the Godot game names it"
        );
    });
    assert_eq!(dial_text::heel(&fr, 3.14), "Gîte +3,1°\ntribord bas");
    assert_eq!(dial_text::trim(&fr, 0.01), "Assiette +0,0°\nà plat");
    let height = dial_text::height(&fr, -2.25);
    assert!(
        height == "2,3 m sous la flottaison" || height == "2,2 m sous la flottaison",
        "{height}"
    );
    assert_eq!(
        dial_text::lurch(&fr, -1.0, &fr.key("Shift")),
        "COUP DE GÎTE À BÂBORD — TENEZ BON (Maj)"
    );
    assert_eq!(fr.with_article("lifebuoy"), "la bouée");
    assert_eq!(menu_text::shown(&fr, "freighter"), "Cargo");
    assert_eq!(menu_text::shown(&fr, "normal"), "Normal");
    assert_eq!(menu_text::fold(&fr, true), "− Partie personnalisée");
    assert_eq!(
        fr.titled("forward hold, main deck"),
        "Cale avant, pont principal",
        "a name put together from its parts"
    );
    assert_eq!(
        fr.titled("grand piano, main deck"),
        "Grand Piano, Main Deck",
        "English unless every part is known"
    );
    assert_eq!(
        fr.titled("two-berth first-class stateroom, C deck"),
        "Cabine de première classe à deux couchettes, pont C",
        "the Titanic's rooms (#233)"
    );
    assert_eq!(
        fr.titled("bar, D deck"),
        "Bar, pont D",
        "a word spelled alike in both is known"
    );
}

#[test]
fn the_hud_speaks_spanish() {
    let es = spanish();
    say(&es, |words| {
        assert_eq!(words.ordinal(2), "2.º");
        assert_eq!(words.seats_left(&seats(&[false])), "Quedan 1 / 1");
        assert_eq!(words.climb(), "Mantén W para trepar");
    });
    assert_eq!(dial_text::lurch(&es, 1.0, ""), "BANDAZO A ESTRIBOR");
}

#[test]
fn a_noun_inside_a_line_keeps_its_capital_in_german_alone() {
    let said = |code: &str| {
        let lang = Language::load(code, &data_root());
        KeyWords::keyboard(&lang).both(Action::Shove).to_string()
    };
    assert_eq!(said("de"), "F / Linksklick");
    assert_eq!(said("fr"), "F / clic gauche");
    assert_eq!(said("en"), "F / left click");
}

#[test]
fn english_is_as_the_code_writes_it() {
    let en = Language::english();
    say(&en, |words| {
        assert_eq!(
            words.controls(),
            "WASD move  ·  Space jump  ·  F / left click shove  ·  Shift / right click brace  ·  E grab  ·  Esc pause"
        );
        assert_eq!(words.switch_once_out(), "Q / E to switch once you are out");
    });
    // Online nothing pauses: the key is said as the menu's.
    let keys = KeyWords::keyboard(&en);
    let online = Seats {
        online: true,
        ..Seats::offline()
    };
    let words = Words::new(&en, &keys, &online);
    let controls = words.controls();
    assert!(controls.ends_with("E grab  ·  Esc menu"), "{controls}");
    // Nor is there a rematch: the results lead back to the room.
    assert_eq!(words.out_hint(), "Esc — watch");
    assert_eq!(words.results_hint(), "R or Start — back to room");
    assert_eq!(
        dial_text::lurch(&en, 1.0, "Shift"),
        "LURCH TO STARBOARD — BRACE (Shift)"
    );
    assert_eq!(
        en.titled("forward hold, main deck"),
        "Forward Hold, Main Deck"
    );
}

#[test]
fn a_rider_is_told_the_lift_and_not_the_room_it_passes() {
    let mut layout = ShipLayout {
        platforms: vec![ShipPlatform::default(); 2],
        rooms: vec![ShipRoom {
            name: "hall".into(),
            ..ShipRoom::default()
        }],
        ..ShipLayout::default()
    };
    let car = "first-class lift, port";
    for name in ["", car] {
        layout.blockers.push(ShipBlocker {
            name: name.into(),
            ..ShipBlocker::default()
        });
    }
    layout.lifts.push(ShipLift {
        name: car.into(),
        ..ShipLift::default()
    });
    let (crate_top, floor) = (2, 3);
    for (lang, lift, hall) in [
        (Language::english(), "First-class Lift", "Hall"),
        (french(), "Ascenseur de première classe", "Hall"),
    ] {
        say(&lang, |words| {
            assert_eq!(words.place(&layout, 0, floor), lift);
            assert_eq!(words.place(&layout, 0, crate_top), hall);
            assert_eq!(words.place(&layout, 0, 0), hall);
        });
    }
}

fn specs(text: &str) -> Vec<String> {
    let chars: Vec<char> = text.chars().collect();
    let mut found = Vec::new();
    let mut at = 0;
    while at < chars.len() {
        if chars[at] == '%' && at + 1 < chars.len() {
            let next = chars[at + 1];
            if matches!(next, 's' | 'd' | '%') {
                found.push(format!("%{next}"));
                at += 2;
                continue;
            }
            if next == '.' {
                let mut end = at + 2;
                while end < chars.len() && chars[end].is_ascii_digit() {
                    end += 1;
                }
                if end > at + 2 && end < chars.len() && chars[end] == 'f' {
                    found.push(chars[at..=end].iter().collect());
                    at = end + 1;
                    continue;
                }
            }
        }
        at += 1;
    }
    found
}

#[test]
fn every_placeholder_is_kept_in_order() {
    for code in ["fr", "es", "de", "it"] {
        for path in language::catalog_paths(&data_root(), code) {
            let text = std::fs::read_to_string(&path).expect("the catalogue is there");
            let catalog = PoCatalog::parse(&text);
            assert!(catalog.count() > 10, "{}", path.display());
            for (context, id) in catalog.keys() {
                let said = catalog.find(id, context).unwrap();
                assert_eq!(specs(said), specs(id), "{}: {id}", path.display());
            }
        }
    }
}

#[test]
fn both_languages_say_the_same_texts_and_the_ports_own_are_its_own() {
    let read = |code: &str, at: usize| {
        PoCatalog::parse(
            &std::fs::read_to_string(&language::catalog_paths(&data_root(), code)[at]).unwrap(),
        )
    };
    let sorted = |catalog: &PoCatalog| {
        let mut keys: Vec<String> = catalog.keys().map(|(c, id)| format!("{c}|{id}")).collect();
        keys.sort();
        keys
    };
    let (fr_godot, es_godot, fr_own, es_own) =
        (read("fr", 0), read("es", 0), read("fr", 1), read("es", 1));
    assert_eq!(
        sorted(&fr_godot),
        sorted(&es_godot),
        "the Godot game's two catalogues"
    );
    assert_eq!(
        sorted(&fr_own),
        sorted(&es_own),
        "the port's own two catalogues"
    );
    for (context, id) in fr_own.keys() {
        assert_eq!(
            fr_godot.find(id, context),
            None,
            "already the Godot game's: {id}"
        );
    }
    for code in ["de", "it"] {
        assert_eq!(sorted(&read(code, 0)), sorted(&fr_godot), "{code}.po");
        assert_eq!(sorted(&read(code, 1)), sorted(&fr_own), "{code}.unity.po");
    }
}

/// The literals of `.t`, `.t_in` and `f!` calls (rustfmt's line breaks read as spaces).
fn asked(source: &str, asked: &mut Vec<(String, String)>) {
    // Line breaks alone: a text's own runs of spaces are kept.
    let lines: Vec<&str> = source.lines().map(str::trim).collect();
    let flat = lines.join(" ").replace("( ", "(");
    let literal_at = |from: usize| -> Option<(String, usize)> {
        let rest = &flat[from..];
        if !rest.starts_with('"') {
            return None;
        }
        let mut text = String::new();
        let mut chars = rest[1..].char_indices();
        while let Some((at, glyph)) = chars.next() {
            match glyph {
                '"' => return Some((text, from + 1 + at + 1)),
                '\\' => match chars.next().map(|(_, c)| c) {
                    Some('n') => text.push('\n'),
                    Some(other) => text.push(other),
                    None => {}
                },
                _ => text.push(glyph),
            }
        }
        None
    };
    for opener in [".t(", ".t_in(", ".key("] {
        for (at, _) in flat.match_indices(opener) {
            if let Some((text, end)) = literal_at(at + opener.len()) {
                let context = if opener == ".key(" {
                    language::KEY_CONTEXT.to_string()
                } else if opener == ".t_in(" {
                    flat[end..]
                        .strip_prefix(", ")
                        .and_then(|rest| literal_at(flat.len() - rest.len()))
                        .map(|(context, _)| context)
                        .unwrap_or_default()
                } else {
                    String::new()
                };
                asked.push((context, text));
            }
        }
    }
    for (at, _) in flat.match_indices("f!(") {
        let rest = &flat[at + 3..];
        let Some(comma) = rest.find(", ") else {
            continue;
        };
        if rest[..comma].contains(' ') {
            continue;
        }
        if let Some((text, _)) = literal_at(at + 3 + comma + 2) {
            asked.push((String::new(), text));
        }
    }
}

#[test]
fn every_text_the_code_asks_for_is_in_each_catalogue() {
    let mut texts = Vec::new();
    let src = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("src");
    for entry in std::fs::read_dir(&src).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().is_some_and(|ext| ext == "rs") {
            asked(&std::fs::read_to_string(&path).unwrap(), &mut texts);
        }
    }
    assert!(
        texts.len() > 40,
        "the scan finds the code's texts: {}",
        texts.len()
    );
    let mut more: Vec<&str> = Vec::new();
    more.extend(results_text::HEADINGS);
    more.extend([
        "starboard low",
        "port low",
        "bow low",
        "stern low",
        "Sunk",
        "Drowned",
        "Frozen",
        "Overboard",
        "Stay aboard as long as she floats.",
        "They stay aboard as long as she floats.",
        "LURCH TO PORT",
        "LURCH TO STARBOARD",
        "LURCH TO PORT — BRACE (%s)",
        "LURCH TO STARBOARD — BRACE (%s)",
        "%s m under the sea",
        "%s m above the sea",
        "In the water",
        "In the sea",
        "let go",
        "follow",
        "eyes",
        "ghost",
        "R or Start — play again",
        "Photo mode · %s, %s, %s fly · %s faster · %s, %s zoom · %s takes it · %s back",
        "random",
        "Esc — watch   ·   R — rematch",
        "Esc — watch",
        "R or Start — back to room",
        "back to room",
        "play again",
        "watch",
    ]);
    texts.extend(
        more.into_iter()
            .map(|text| (String::new(), text.to_string())),
    );
    let mut missing = Vec::new();
    for code in ["fr", "es", "de", "it"] {
        let catalog = language::load_catalog(&data_root(), code);
        for (context, text) in &texts {
            if text.is_empty() || text.chars().all(|c| !c.is_alphabetic()) {
                continue;
            }
            if catalog.find(text, context).is_none() {
                missing.push(format!("{code} [{context}] {}", text.replace('\n', "\\n")));
            }
        }
    }
    missing.sort();
    missing.dedup();
    assert!(
        missing.is_empty(),
        "texts the code asks for that a catalogue lacks: {missing:#?}"
    );
}

#[test]
fn every_wound_s_words_are_in_each_catalogue() {
    let fleet = sim::Fleet::new(&data_root().to_string_lossy(), None);
    let mut told = vec![sim::match_transcript::MatchTranscript::SURE_HIT_TOLD.to_owned()];
    for ship in fleet.names() {
        for setting in ["open_sea", "coast"] {
            let Ok(Some(scenario)) = fleet.setting(&format!("{ship}_{setting}")) else {
                continue;
            };
            for cause in scenario.hit.iter().flat_map(|bands| bands.causes.iter()) {
                told.push(cause.told.clone());
            }
        }
    }

    assert!(told.len() > 20, "the fleet's causes: {}", told.len());
    for code in ["fr", "es", "de", "it"] {
        let catalog = language::load_catalog(&data_root(), code);
        for text in &told {
            assert!(catalog.find(text, "").is_some(), "{code} lacks \"{text}\"");
        }
    }
}

/// What `Words::place` and `Words::grab` name: a room, a floor, a lift's kind, what hands hold.
#[test]
fn every_name_aboard_is_in_each_catalogue() {
    let fleet = sim::Fleet::new(&data_root().to_string_lossy(), None);
    let mut names = std::collections::BTreeSet::new();
    for ship in fleet.names() {
        let layout = fleet.layout(&ship).unwrap().expect("a ship of the fleet");
        let layout = Arc::new(layout);
        let spaced = |name: &str| (String::new(), name.replace('_', " "));
        names.extend(layout.rooms.iter().map(|room| spaced(&room.name)));
        names.extend(layout.platforms.iter().map(|floor| spaced(&floor.name)));
        let kinds = layout.lifts.iter().map(|lift| lift.name.split(", ").next());
        names.extend(kinds.flatten().map(spaced));
        for held in sim::GrabReach::holdable_of(&layout) {
            let kind = layout.props[held as usize].kind.replace('_', " ");
            names.insert(("the".to_string(), kind));
        }
    }
    assert!(names.len() > 600, "the fleet's names: {}", names.len());

    let mut missing = Vec::new();
    for code in ["fr", "es", "de", "it"] {
        let catalog = language::load_catalog(&data_root(), code);
        for (context, name) in names.iter().filter(|(_, name)| !name.is_empty()) {
            let has = |part: &str| catalog.find(part, context).is_some();
            if !has(name) && !name.split(", ").all(has) {
                missing.push(format!("{code} [{context}] {name}"));
            }
        }
    }
    assert!(missing.is_empty(), "a catalogue lacks: {missing:#?}");
}

#[test]
fn the_wounds_lead_the_fate_line() {
    let told = [
        "struck head-on, her bow crushed".to_string(),
        "her seams sprang".to_string(),
    ];
    say(&Language::english(), |words| {
        assert_eq!(
            words.wounds(&told, 3),
            "Struck head-on, her bow crushed; her seams sprang: 3 compartments open."
        );
        assert_eq!(
            words.wounds(&told[1..], 1),
            "Her seams sprang: 1 compartment open."
        );
    });
    say(&french(), |words| {
        assert_eq!(
            words.wounds(&told, 4),
            "Choc frontal, proue écrasée\u{a0}; les coutures de la coque ont cédé\u{a0}: 4 compartiments ouverts."
        );
    });
}

// ---- HudTextTests ----

#[test]
fn the_countdown_counts_whole_seconds_then_says_go() {
    say(&Language::english(), |words| {
        let countdown = Ticks::from_seconds(3.0);
        assert_eq!(words.countdown(0, countdown), "3");
        assert_eq!(
            words.countdown(countdown - Ticks::from_seconds(2.0) + 1, countdown),
            "2"
        );
        assert_eq!(words.countdown(countdown - 1, countdown), "1");
        assert_eq!(words.countdown(countdown, countdown), "Go!");
        assert_eq!(
            words.countdown(
                countdown + Ticks::from_seconds(hud_text::GO_SECONDS),
                countdown
            ),
            ""
        );
        assert_eq!(words.countdown(0, 0), "", "no countdown, no Go!");
    });
}

#[test]
fn the_keys_show_through_the_countdown_and_six_seconds_past_it() {
    let countdown = Ticks::from_seconds(3.0);
    let past = countdown + Ticks::from_seconds(hud_text::HINT_SECONDS);
    assert!(hud_text::hinting(0, countdown));
    assert!(hud_text::hinting(past - 1, countdown));
    assert!(!hud_text::hinting(past, countdown));
    assert!(!hud_text::hinting(0, 0));
}

#[test]
fn seats_left_counts_the_seats_not_out() {
    say(&Language::english(), |words| {
        assert_eq!(
            words.seats_left(&seats(&[false, true, false])),
            "Seats left 2 / 3"
        );
    });
}

#[test]
fn places_are_written_as_english_writes_them() {
    let en = Language::english();
    for (place, said) in [
        (1, "1st"),
        (2, "2nd"),
        (3, "3rd"),
        (4, "4th"),
        (11, "11th"),
        (12, "12th"),
        (13, "13th"),
        (21, "21st"),
        (112, "112th"),
    ] {
        assert_eq!(en.ordinal(place), said);
    }
}

#[test]
fn places_are_written_as_german_and_italian_write_them() {
    let german = Language::load("de", &data_root());
    let italian = Language::load("it", &data_root());
    assert_eq!(
        (german.ordinal(1), german.ordinal(12)),
        ("1.".into(), "12.".into())
    );
    assert_eq!(
        (italian.ordinal(1), italian.ordinal(12)),
        ("1º".into(), "12º".into())
    );
    assert_eq!(german.decimal(2.5, 1, false), "2,5");
    assert_eq!(italian.decimal(2.5, 1, true), "+2,5");
}

#[test]
fn the_goal_is_asked_of_a_player_and_told_a_watcher() {
    say(&Language::english(), |words| {
        assert_eq!(words.goal(true), "Stay aboard as long as she floats.");
        assert_eq!(words.goal(false), "They stay aboard as long as she floats.");
    });
}

#[test]
fn the_detached_views_name_their_keys() {
    say(&Language::english(), |words| {
        let out = hud_text::OutLine {
            cause: Cause::Cold,
            place: 5,
            seats: 8,
            aboard: false,
        };
        let free = hud_text::ViewLine {
            eyes: 3,
            free: true,
            ..Default::default()
        };
        assert_eq!(
            words.spectating_from(&out, &free),
            "Overboard — 5th of 8   ·   free camera\nQ / E fly down and up   ·   C eyes\nV follow   ·   B ghost"
        );
        let following = hud_text::ViewLine {
            following: true,
            ..free
        };
        assert!(
            words.view_keys(&following).starts_with("Q / E to switch"),
            "beside a seat they go from one to the next"
        );
        let no_floor = hud_text::ViewLine {
            no_floor: true,
            ..free
        };
        assert_eq!(
            words.viewing(&no_floor),
            "free camera (no floor for a ghost here)"
        );
        let gone = hud_text::ViewLine {
            eyes: 2,
            out: true,
            ..Default::default()
        };
        assert_eq!(words.viewing(&gone), "through Bot 2's eyes (out)");
        let watched = hud_text::ViewLine {
            eyes: 2,
            ..Default::default()
        };
        let seats = Seats::watching();
        let keys = KeyWords::keyboard(words.lang);
        let watcher = Words::new(words.lang, &keys, &seats);
        assert_eq!(
            watcher.watching(&watched),
            "Watching   ·   through Bot 3's eyes\nQ / E to switch   ·   C free camera\nB ghost"
        );
    });
}

// ---- DialTextTests ----

#[test]
fn degrees_are_signed_to_a_tenth_and_level_is_never_negative() {
    let en = Language::english();
    assert_eq!(dial_text::degrees(&en, 3.14), "+3.1°");
    assert_eq!(dial_text::degrees(&en, -12.06), "-12.1°");
    assert_eq!(dial_text::degrees(&en, -0.04), "+0.0°");
}

#[test]
fn the_dials_name_the_low_side() {
    let en = Language::english();
    assert_eq!(dial_text::heel(&en, 17.2), "Heel +17.2°\nstarboard low");
    assert_eq!(dial_text::heel(&en, -2.0), "Heel -2.0°\nport low");
    assert_eq!(dial_text::trim(&en, 12.2), "Trim +12.2°\nbow low");
    assert_eq!(dial_text::trim(&en, -0.01), "Trim +0.0°\nlevel");
}

#[test]
fn the_height_readout_says_above_under_or_at_the_waterline() {
    let en = Language::english();
    assert_eq!(dial_text::height(&en, 5.04), "5.0 m above the sea");
    assert_eq!(dial_text::height(&en, -0.4), "0.4 m under the sea");
    assert_eq!(dial_text::height(&en, 0.02), "At the waterline");
    assert_eq!(dial_text::swimming(&en, true), "In the water");
    assert_eq!(dial_text::swimming(&en, false), "In the sea");
}

#[test]
fn a_lurchs_chip_names_the_key_to_brace_on_only_where_a_press_would() {
    let en = Language::english();
    assert_eq!(
        dial_text::lurch(&en, 0.5, "Shift"),
        "LURCH TO STARBOARD — BRACE (Shift)"
    );
    assert_eq!(dial_text::lurch(&en, -0.5, ""), "LURCH TO PORT");
}

// ---- ResultsTextTests ----

fn ended(seats: i32, winner: i32) -> MatchStats {
    let mut stats = MatchStats::new(seats, 0);
    stats.ended = true;
    stats.winner = winner;
    stats.ended_tick = 3000;
    for seat in 0..seats {
        let line = &mut stats.seats[seat as usize];
        line.place = seat + 1;
        line.dry_ticks = 3000 - seat * 300;
        line.out_cause = if seat == winner {
            Cause::None
        } else {
            Cause::Cold
        };
    }
    stats
}

#[test]
fn the_title_tells_how_long_the_seat_lasted() {
    say(&Language::english(), |words| {
        let mut stats = ended(4, -1);
        assert_eq!(words.title(&stats, 1), "Survived 01:30.0 · 2nd");
        stats.seats[1].out_cause = Cause::WithHer;
        assert_eq!(
            words.title(&stats, 1),
            "Survived 01:30.0 · 2nd — sunk with her"
        );
        assert_eq!(words.title(&ended(6, 0), 0), "Survived 01:40.0 · 1st");
    });
}

#[test]
fn the_results_read_the_hud_clock_countdown_and_all() {
    say(&Language::english(), |words| {
        let mut stats = MatchStats::new(2, 90);
        stats.ended = true;
        stats.seats[0].place = 1;
        stats.seats[0].dry_ticks = 3000;
        stats.seats[1].place = 2;
        stats.seats[1].dry_ticks = 2700;
        assert_eq!(words.title(&stats, 1), "Survived 01:33.0 · 2nd");
        assert_eq!(words.row(&stats, &stats.seats[0], false)[2], "01:43.0");
    });
}

#[test]
fn a_watcher_is_told_who_lasted_longest() {
    say(&Language::english(), |words| {
        assert_eq!(
            words.title(&ended(4, -1), -1),
            "Lasted longest: Bot 1 · 01:40.0"
        );
    });
}

#[test]
fn a_row_is_place_name_time_shoves_and_knockouts() {
    say(&Language::english(), |words| {
        let mut stats = ended(3, 0);
        stats.seats[1].shoves_landed = 4;
        stats.seats[1].knockouts = 1;
        assert_eq!(
            words.row(&stats, &stats.seats[1], false),
            ["2nd", "Bot 1", "01:30.0", "4", "1"]
        );
        assert_eq!(words.row(&stats, &stats.seats[0], false)[1], "You");
        assert_eq!(words.row(&stats, &stats.seats[0], true)[1], "Bot 1");
    });
}

#[test]
fn a_ship_is_named_as_a_heading() {
    assert_eq!(results_text::titled("trawler"), "Trawler");
    assert_eq!(results_text::titled("flat_deck"), "Flat Deck");
}

#[test]
fn a_heading_keeps_its_small_words_small() {
    assert_eq!(
        results_text::titled("two-berth third-class room, G deck, aft of O"),
        "Two-berth Third-class Room, G Deck, Aft of O"
    );
    assert_eq!(
        results_text::titled("the bridge and wheelhouse"),
        "The Bridge and Wheelhouse"
    );
}

// ---- MenuTextTests ----

#[test]
fn a_name_is_shown_in_words() {
    let en = Language::english();
    assert_eq!(menu_text::shown(&en, "flat_deck"), "Flat Deck");
    assert_eq!(menu_text::shown(&en, "normal"), "Normal");
}

#[test]
fn a_ship_offers_every_seat_count_she_takes() {
    assert_eq!(menu_text::seat_counts(2, 5), [2, 3, 4, 5]);
    assert_eq!(menu_text::seat_counts(4, 4), [4]);
}

#[test]
fn the_seed_field_keeps_digits_only() {
    assert_eq!(menu_text::seed_typed("17a01 "), "1701");
    assert_eq!(menu_text::seed_typed("-5"), "5");
    assert_eq!(menu_text::seed_typed(""), "");
    assert_eq!(
        menu_text::seed_typed(&"9".repeat(25)).len(),
        menu_text::SEED_DIGITS
    );
}

#[test]
fn the_version_is_dev_when_the_build_sets_none() {
    assert_eq!(menu_text::version(" "), "dev");
    assert_eq!(menu_text::version("0.1"), "v0.1");
}

#[test]
fn the_fold_says_whether_it_is_open() {
    let en = Language::english();
    assert_eq!(menu_text::fold(&en, false), "+ Custom match");
    assert_eq!(menu_text::fold(&en, true), "− Custom match");
}
