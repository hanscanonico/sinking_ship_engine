use shell::credits::Kind;
use shell::logbook::{Entry, Honour, Logbook, Played};
use shell::Language;
use sim::ticks::Ticks;

fn entry(ship: &str, seats: i32, place: i32) -> Entry {
    Entry {
        ship: ship.into(),
        seats,
        place,
        dry_ticks: 90 * Ticks::RATE,
        shoves: 4,
        knockouts: 1,
    }
}

fn fleet() -> Vec<String> {
    vec!["tug".into(), "trawler".into()]
}

#[test]
fn a_match_is_counted_under_its_ship_and_in_all() {
    let mut book = Logbook::default();
    assert!(book
        .enter(&entry("tug", 6, 4), Played::default(), &fleet())
        .is_empty());
    let earned = book.enter(&entry("tug", 6, 1), Played::default(), &fleet());
    assert_eq!(earned, [Honour::LastOneDry]);
    book.enter(&entry("trawler", 2, 2), Played::default(), &fleet());
    assert_eq!((book.matches, book.wins, book.podiums), (3, 1, 1));
    assert_eq!((book.knockouts, book.shoves), (3, 12));
    assert_eq!(book.dry_ticks, 270 * Ticks::RATE as u64);
    assert_eq!((book.run, book.best_run), (0, 1), "a loss ends the run");
    let tug = &book.ships["tug"];
    assert_eq!((tug.matches, tug.wins, tug.best_place), (2, 1, 1));
    assert_eq!(book.ships["trawler"].best_place, 2);
}

#[test]
fn a_days_sinking_keeps_the_best_of_the_day_and_counts_the_days_running() {
    let mut book = Logbook::default();
    assert_eq!(book.daily_best(20_440), None);
    let on = |day| Played {
        daily: Some(day),
        ..Played::default()
    };
    let dry = |place, seconds| Entry {
        dry_ticks: seconds * Ticks::RATE,
        ..entry("tug", 8, place)
    };
    book.enter(&dry(4, 60), on(20_440), &fleet());
    book.enter(&dry(6, 200), on(20_440), &fleet());
    assert_eq!(book.daily_best(20_440), Some((4, 60 * Ticks::RATE)));
    book.enter(&dry(4, 90), on(20_440), &fleet());
    book.enter(&dry(2, 30), Played::default(), &fleet());
    assert_eq!(
        book.daily_best(20_440),
        Some((4, 90 * Ticks::RATE)),
        "the drier"
    );
    assert_eq!((book.daily_days, book.daily_run), (1, 1));
    book.enter(&dry(3, 10), on(20_441), &fleet());
    assert_eq!((book.daily_days, book.daily_run), (2, 2));
    assert_eq!(book.daily_best(20_440), None, "only the last day is kept");
    book.enter(&dry(1, 10), on(20_443), &fleet());
    assert_eq!(
        (book.daily_days, book.daily_run, book.daily_best_run),
        (3, 1, 2)
    );
    // The days running stand through the morrow and are gone once a day is missed.
    let tides = |today| book.toward(Honour::SevenTides, &fleet(), today);
    assert_eq!(tides(20_443), Some((1, 7)));
    assert_eq!(tides(20_444), Some((1, 7)));
    assert_eq!(tides(20_445), Some((0, 7)));
    assert_eq!(book.toward(Honour::NightWatch, &fleet(), 20_443), None);
    let folder = std::env::temp_dir().join(format!("last_one_dry-daily-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let kept = folder.join("logbook.json");
    book.save(&kept).unwrap();
    assert_eq!(Logbook::read(&kept), book);
    let _ = std::fs::remove_dir_all(&folder);
    let said: Vec<String> = book
        .lines(&Language::english(), str::to_string, &fleet(), 20_443)
        .into_iter()
        .map(|(_, line)| line)
        .collect();
    assert!(
        said.contains(&"Days' sinkings played · 3".to_string()),
        "{said:?}"
    );
    assert!(said.contains(&"Most days running · 2".to_string()));
}

#[test]
fn each_honour_is_earned_by_what_it_says_and_once() {
    let mut book = Logbook::default();
    let night = Played {
        night: true,
        online: true,
        daily: None,
    };
    let clean = Entry {
        shoves: 0,
        knockouts: 3,
        dry_ticks: 301 * Ticks::RATE,
        ..entry("tug", 8, 1)
    };
    let earned = book.enter(&clean, night, &fleet());
    assert_eq!(
        earned,
        [
            Honour::LastOneDry,
            Honour::DryFeet,
            Honour::Brawler,
            Honour::CleanHands,
            Honour::NightWatch,
            Honour::FullHouse,
            Honour::OpenWaters,
        ]
    );
    assert!(book.enter(&clean, night, &fleet()).is_empty(), "none twice");
    let third = book.enter(&entry("trawler", 4, 1), Played::default(), &fleet());
    assert_eq!(third, [Honour::ThreeInARow, Honour::EveryDeck]);
    for _ in 3..9 {
        assert!(book
            .enter(&entry("tug", 4, 1), Played::default(), &fleet())
            .is_empty());
    }
    let tenth = book.enter(&entry("tug", 4, 1), Played::default(), &fleet());
    assert_eq!(tenth, [Honour::OldSalt]);
    // Seven days' sinkings running among them; a day missed starts the count again.
    let mut tides = Vec::new();
    for at in 10..49 {
        let day = if at < 16 { 100 + at } else { 101 + at };
        let daily = Played {
            daily: (at < 24).then_some(day),
            ..Played::default()
        };
        let earned = book.enter(&entry("tug", 4, 1), daily, &fleet());
        tides.extend(earned.into_iter().map(|honour| (at, honour)));
    }
    assert_eq!(tides, [(22, Honour::SevenTides)]);
    assert_eq!((book.daily_days, book.daily_best_run), (14, 8));
    let fiftieth = book.enter(&entry("tug", 4, 1), Played::default(), &fleet());
    assert_eq!(fiftieth, [Honour::FiftySinkings, Honour::Admiral]);
    assert_eq!(book.honours.len(), Honour::ALL.len());
}

#[test]
fn it_is_kept_and_read_back_and_none_kept_is_empty() {
    let folder = std::env::temp_dir().join(format!("last_one_dry-logbook-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    let path = Logbook::path_in(&folder);
    assert_eq!(Logbook::read(&path), Logbook::default());
    let mut book = Logbook::default();
    book.enter(&entry("tug", 6, 1), Played::default(), &fleet());
    book.enter(&entry("trawler", 6, 3), Played::default(), &fleet());
    book.save(&path).unwrap();
    assert_eq!(Logbook::read(&path), book);
    std::fs::write(&path, "{ not json").unwrap();
    assert_eq!(
        Logbook::read(&path),
        Logbook::default(),
        "a file that does not read"
    );
    std::fs::write(
        &path,
        "{\"matches\": 2, \"honours\": [\"old_salt\", \"no_such\"]}",
    )
    .unwrap();
    let old = Logbook::read(&path);
    assert_eq!(
        (old.matches, old.honours.as_slice()),
        (2, &[Honour::OldSalt][..])
    );
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn its_page_says_the_service_the_ships_and_the_honours() {
    let en = Language::english();
    let named = |ship: &str| ship.to_uppercase();
    let mut book = Logbook::default();
    assert_eq!(
        book.lines(&en, named, &fleet(), 0).len(),
        1,
        "nothing entered yet"
    );
    book.enter(&entry("tug", 6, 1), Played::default(), &fleet());
    book.enter(&entry("tug", 6, 5), Played::default(), &fleet());
    let lines = book.lines(&en, named, &fleet(), 0);
    let rows: Vec<&str> = lines.iter().map(|(_, line)| line.as_str()).collect();
    for wanted in [
        "Matches played · 2",
        "Won · 1 (50%)",
        "Time dry · 0 h 3 min",
        "Longest dry · 01:30.0",
        "TUG · played 2 · won 1 · best 1st · longest dry 01:30.0",
        "Honours · 1 of 13",
        "Last one dry — Win a match.",
        "Still to earn",
        "Admiral — Win fifty matches. (1 / 50)",
        "Three in a row — Win three matches running. (0 / 3)",
        "Every deck — Win aboard every ship of the fleet. (1 / 2)",
        "Fifty sinkings — Play fifty matches. (2 / 50)",
        "Night watch — Win at night.",
    ] {
        assert!(rows.contains(&wanted), "{wanted}: {rows:#?}");
    }
    let earned = lines.iter().filter(|(kind, _)| *kind == Kind::Item).count();
    assert_eq!(earned, 1, "the earned as items, the rest as rows");
}

#[test]
fn every_word_of_it_is_translated() {
    let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../data");
    for code in ["es", "fr", "de", "it"] {
        let lang = Language::load(code, &root);
        for honour in Honour::ALL {
            let (name, how) = honour.words();
            assert_ne!(lang.t(how), how, "{code}: {how}");
            assert!(!lang.t(name).is_empty());
        }
        for words in [
            "Logbook",
            "Service",
            "Ships",
            "Still to earn",
            "Matches played · %d",
            "Won · %d (%d%%)",
            "In the first three · %d",
            "Longest run of wins · %d",
            "Knockouts · %d",
            "Shoves landed · %d",
            "Time dry · %d h %d min",
            "Longest dry · %s",
            "%s · played %d · won %d · best %s · longest dry %s",
            "Honours · %d of %d",
            "Nothing entered yet. Your first match will be.",
            "Entered in your logbook: %s",
            "Days' sinkings played · %d",
            "Most days running · %d",
            "Today's sinking · %s",
            "Today's sinking · %s · best %s",
            "Today's sinking · best %s · %s day running",
        ] {
            assert_ne!(lang.t(words), words, "{code}: {words}");
        }
    }
}
