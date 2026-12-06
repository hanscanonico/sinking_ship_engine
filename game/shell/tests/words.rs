//! The language and what the HUD, the dials, the results and the menu say: the Unity game's
//! LanguageTests, HudTextTests, DialTextTests, ResultsTextTests and MenuTextTests.

// The Unity tests' 3.14 is a heel, not pi.
#![allow(clippy::approx_constant)]

use std::path::PathBuf;

use shell::language::{self, Language};
use shell::{dial_text, hud_text, menu_text, results_text, KeyWords, PoCatalog, Seats, Words};
use sim::match_rules::MatchGoal;
use sim::match_stats::MatchStats;
use sim::player_state::Cause;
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

/// Says something in a language with the default keys, seat 0 played here.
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
    assert_eq!(language::pick("de"), language::SOURCE);
    assert_eq!(language::pick(""), language::SOURCE);
    assert_eq!(language::chosen("es", "fr", "en"), "es");
    assert_eq!(language::chosen("", "fr", "es"), "fr");
    assert_eq!(language::chosen("", "", "es"), "es");
    assert_eq!(language::chosen("", "", "ja"), "en");
    assert_eq!(language::codes(), ["en", "fr", "es"]);
}

#[test]
fn the_hud_speaks_french() {
    let fr = french();
    say(&fr, |words| {
        assert_eq!(words.seat_name(0), "Vous");
        assert_eq!(words.seat_name(3), "Bot 3");
        assert_eq!(words.ordinal(1), "1er");
        assert_eq!(words.ordinal(4), "4e");
        assert_eq!(
            words.goal(MatchGoal::Survival, true),
            "Restez à bord tant qu'il flotte."
        );
        assert_eq!(
            words.spectating(Cause::Cold, 5, 8, 3),
            "À la mer — 5e sur 8   ·   par les yeux de Bot 3\nQ / E pour changer"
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
        height == "2,3 m sous la mer" || height == "2,2 m sous la mer",
        "{height}"
    );
    assert_eq!(
        dial_text::lurch(&fr, -1.0, &fr.key("Shift")),
        "EMBARDÉE SUR BÂBORD — TENEZ BON (Maj)"
    );
    assert_eq!(fr.with_article("lifebuoy"), "la bouée");
    assert_eq!(menu_text::shown(&fr, "small_titanic"), "Petit Titanic");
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
fn english_is_as_the_code_writes_it() {
    let en = Language::english();
    say(&en, |words| {
        assert_eq!(
            words.controls(),
            "WASD move  ·  Space jump  ·  F / left click shove  ·  Shift / right click brace  ·  G grab  ·  Esc pause"
        );
        assert_eq!(words.switch_once_out(), "Q / E to switch once you are out");
    });
    assert_eq!(
        dial_text::lurch(&en, 1.0, "Shift"),
        "LURCH TO STARBOARD — BRACE (Shift)"
    );
    assert_eq!(
        en.titled("forward hold, main deck"),
        "Forward Hold, Main Deck"
    );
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
    for code in ["fr", "es"] {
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
}

/// The literals a Rust source asks a language for: `.t("…")`, `.t_in("…", "…")` and
/// `f!(lang, "…")` (rustfmt's line breaks read as spaces).
fn asked(source: &str, asked: &mut Vec<(String, String)>) {
    let flat: String = source.split_whitespace().collect::<Vec<_>>().join(" ");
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
    more.extend(results_text::SURVIVAL_HEADINGS);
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
        "Be the last one dry. Shove rivals into the sea.",
        "The last one dry wins.",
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
        "R or Start — play again   ·   Q — quit",
        "Esc — watch   ·   R — rematch",
        "play again",
        "watch",
    ]);
    texts.extend(
        more.into_iter()
            .map(|text| (String::new(), text.to_string())),
    );
    let mut missing = Vec::new();
    for code in ["fr", "es"] {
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
fn the_goal_is_asked_of_a_player_and_told_a_watcher() {
    say(&Language::english(), |words| {
        assert_eq!(
            words.goal(MatchGoal::LastStanding, true),
            "Be the last one dry. Shove rivals into the sea."
        );
        assert_eq!(
            words.goal(MatchGoal::LastStanding, false),
            "The last one dry wins."
        );
        assert_eq!(
            words.goal(MatchGoal::Survival, true),
            "Stay aboard as long as she floats."
        );
        assert_eq!(
            words.goal(MatchGoal::Survival, false),
            "They stay aboard as long as she floats."
        );
    });
}

#[test]
fn the_spectating_line_says_how_the_seat_went_and_whose_eyes_the_view_is_in() {
    say(&Language::english(), |words| {
        assert_eq!(
            words.spectating(Cause::Cold, 5, 8, 3),
            "Overboard — 5th of 8   ·   through Bot 3's eyes\nQ / E to switch"
        );
        assert!(words
            .spectating(Cause::WithHer, 8, 8, 2)
            .starts_with("Sunk — 8th of 8"));
        assert!(words
            .spectating(Cause::Drowned, 2, 8, 0)
            .contains("through your own eyes"));
        assert_eq!(words.out_word(Cause::Cold, true), "Frozen");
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
            "Overboard — 5th of 8   ·   free camera\nQ / E to switch   ·   C eyes\nV follow   ·   B ghost"
        );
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
fn the_last_one_dry_is_told_so() {
    say(&Language::english(), |words| {
        assert_eq!(words.title(&ended(6, 0), 0, false, false), "Last one dry!");
    });
}

#[test]
fn a_seat_shoved_over_is_told_who_shoved_it() {
    say(&Language::english(), |words| {
        let mut stats = ended(6, 0);
        stats.seats[3].out_by = 2;
        assert_eq!(
            words.title(&stats, 3, false, false),
            "Overboard — 4th of 6 — shoved by Bot 2"
        );
        // A seat that went down inside her was shoved by nobody, whoever touched it last.
        stats.seats[3].out_cause = Cause::WithHer;
        assert_eq!(words.title(&stats, 3, false, false), "Sunk — 4th of 6");
    });
}

#[test]
fn the_sea_wins_when_nobody_stays_dry() {
    say(&Language::english(), |words| {
        assert_eq!(
            words.title(&ended(4, -1), 0, false, false),
            "The sea wins — nobody stays dry"
        );
        assert_eq!(
            words.title(&ended(4, -1), -1, false, false),
            "The sea wins — nobody stays dry"
        );
    });
}

#[test]
fn survival_tells_how_long_the_seat_lasted() {
    say(&Language::english(), |words| {
        let mut stats = ended(4, -1);
        assert_eq!(
            words.title(&stats, 1, true, false),
            "Survived 01:30.0 · 2nd"
        );
        stats.seats[1].out_cause = Cause::WithHer;
        assert_eq!(
            words.title(&stats, 1, true, false),
            "Survived 01:30.0 · 2nd — sunk with her"
        );
    });
}

#[test]
fn a_watcher_is_told_who_won() {
    say(&Language::english(), |words| {
        assert_eq!(
            words.title(&ended(4, 2), -1, false, false),
            "Last one dry: Bot 3"
        );
        assert_eq!(
            words.title(&ended(4, -1), -1, true, false),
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
            words.row(&stats.seats[1], false),
            ["2nd", "Bot 1", "01:30.0", "4", "1"]
        );
        assert_eq!(words.row(&stats.seats[0], false)[1], "You");
        assert_eq!(words.row(&stats.seats[0], true)[1], "Bot 1");
    });
}

#[test]
fn a_ship_is_named_as_a_heading() {
    assert_eq!(results_text::titled("trawler"), "Trawler");
    assert_eq!(results_text::titled("small_titanic"), "Small Titanic");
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
    assert_eq!(menu_text::shown(&en, "small_titanic"), "Small Titanic");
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
