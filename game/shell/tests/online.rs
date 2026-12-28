//! The online screens' models (ADR 0118), the Unity game's OnlineLinkTests and RoomTextTests.

use std::path::PathBuf;

use net::room_choices::RoomChoices;
use net::room_roster::Player;
use net::{Refusal, RoomRoster, ServerRules};
use shell::online_link::{self, Ask, OnlineLink};
use shell::online_menu::{CodeEdit, OnlineAction, OnlineInput, OnlineMenu};
use shell::room_screen::{RoomScreen, RoomShown};
use shell::{room_text, Language};
use sim::ticks::Ticks;

const SERVER: &str = "ws://127.0.0.1:47923";

fn rules() -> ServerRules {
    ServerRules::load_default(&bots::data_root()).expect("the server's rules")
}

fn english() -> Language {
    Language::english()
}

fn roster(you_host: bool, you_watch: bool, everyone_watches: bool) -> RoomRoster {
    RoomRoster {
        code: "KXRT".to_owned(),
        players: vec![
            Player::new("Ada", true, false, everyone_watches),
            Player::new("Bea", false, false, you_watch || everyone_watches),
        ],
        you: if you_host { 0 } else { 1 },
        choices: RoomChoices {
            ship: "steamer".to_owned(),
            bot_tier: "normal".to_owned(),
            seats: 4,
            time: "dusk".to_owned(),
            ..RoomChoices::default()
        },
        ..RoomRoster::default()
    }
}

// ---- RoomTextTests ----

#[test]
fn the_host_is_told_to_start_and_the_others_to_wait() {
    let lang = english();
    let status = |roster: &RoomRoster| room_text::status(roster, false, false, -1, &lang);
    assert!(status(&roster(true, false, false)).starts_with("You host"));
    assert_eq!(
        status(&roster(false, false, false)),
        "Waiting for the host to start."
    );
    assert!(status(&roster(false, true, false)).ends_with("You watch: you take no seat."));
    assert_eq!(
        status(&roster(true, false, true)),
        "Everyone here watches: someone has to play."
    );
}

#[test]
fn a_match_on_just_over_or_begun_is_said_so() {
    let lang = english();
    let mut playing = roster(true, false, false);
    playing.playing = true;
    assert!(room_text::status(&playing, false, false, -1, &lang).starts_with("A match is on"));
    assert!(room_text::status(&playing, true, false, -1, &lang).starts_with("That match is over"));
    assert!(room_text::status(&playing, false, true, -1, &lang).starts_with("The match begins"));
}

#[test]
fn a_quick_game_counts_down_from_when_its_roster_came() {
    let lang = english();
    let mut quick = roster(false, false, false);
    quick.quick = true;
    quick.starts_in = i64::from(Ticks::RATE) * 15;
    let ends = room_text::quick_ends_ms(Some(&quick), 2000);
    assert_eq!(ends, 17000);
    assert_eq!(room_text::seconds_until(ends, 2000), 15);
    assert_eq!(
        room_text::seconds_until(ends, 16001),
        1,
        "a part of a second is a whole one"
    );
    assert_eq!(room_text::seconds_until(ends, 18000), 0);
    assert!(room_text::status(&quick, false, false, 15, &lang).contains("15 s"));
    assert_eq!(
        room_text::status(&quick, false, false, 0, &lang),
        "Quick game: starting…"
    );
    assert_eq!(
        room_text::quick_ends_ms(Some(&roster(true, false, false)), 2000),
        -1,
        "a room its host starts counts nothing"
    );
    assert_eq!(room_text::aboard(2, 8, &lang), "Aboard · 2 of 8");
}

#[test]
fn the_seats_are_named_as_the_room_lists_its_players() {
    let names = room_text::seat_names(&english(), 4, 0, &["Ada".into(), "Bea".into()]);
    assert_eq!(names, ["You", "Bea", "Bot 2", "Bot 3"]);
    let french = Language::load("fr", &PathBuf::from(bots::data_root()));
    assert_eq!(
        room_text::seat_names(&french, 2, 1, &["Ada".into(), "Bea".into()]),
        ["Ada", &french.t("You")]
    );
}

// ---- OnlineLinkTests ----

#[test]
fn a_server_address_is_plain() {
    let long = format!("ws://{}.example.org/ws", "a".repeat(64));
    for good in [
        "ws://127.0.0.1:47923",
        "wss://ship.example.org/ws",
        "ws://localhost:8080/ws",
        "wss://xn--bcher-kva.example/a_b/c.d~e-f",
        "ws://10.0.0.255/",
        "ws://0.0.0.0:1",
        "ws://a:65535",
    ] {
        assert!(online_link::is_server_url(good), "{good}");
    }
    for bad in [
        "WS://ship.example.org/ws",
        "Wss://ship.example.org/ws",
        "data:text/html,x",
        "ws://-/ws",
        "ws://-ship.example.org/ws",
        "ws://ship-.example.org/ws",
        "ws://ship.-example.org/ws",
        "ws://ship.example.org./ws",
        "ws://.ship.example.org/ws",
        "ws://ship..example.org/ws",
        "ws://.../ws",
        &long,
        "ws://ship.example.org/../ws",
        "ws://ship.example.org/ws/..",
        "ws://ship.example.org/./ws",
        "ws://0x7f000001/ws",
        "ws://0x7f.0.0.1/ws",
        "ws://0177.0.0.1/ws",
        "ws://2130706433/ws",
        "ws://127.1/ws",
        "ws://1.2.3.256/ws",
        "ws://1.2.3.4.5/ws",
        "ws://ship.example.0x10/ws",
        "ws://ship.example.org:0/ws",
        "ws://ship.example.org:+80/ws",
        "ws://ship.example.org:-80/ws",
        "ws://ship.example.org:65536/ws",
        "ws://ship.example.org\\@eve.example.net/ws",
        "ws://ship\\.example.org/ws",
        "ws://ship .example.org/ws",
        "ws://ship.example.org /ws",
        "ws://ship\t.example.org/ws",
        "ws://ship\n.example.org/ws",
        "ws://ship\u{1}.example.org/ws",
        "ws://ship\u{7f}.example.org/ws",
    ] {
        assert!(!online_link::is_server_url(bad), "{bad:?} is refused");
    }
}

#[test]
fn the_online_screens_links_are_checked() {
    let (rules, lang) = (rules(), english());
    let made = OnlineLink::of(SERVER, &Ask::Join("kxrt".into()), " Bea ", &rules, &lang);
    assert!(made.playable(), "{:?}", made.problems);
    assert_eq!(made.room(), "KXRT");
    assert_eq!(made.player_name, "Bea");
    assert_eq!(made.server_url, SERVER);
    let quick = OnlineLink::of(SERVER, &Ask::Quick, "Bea", &rules, &lang);
    assert!(quick.playable(), "a quick game names no room");
    assert_eq!(quick.room(), "");
    let bad = |server: &str, ask: Ask, name: &str| {
        !OnlineLink::of(server, &ask, name, &rules, &lang).playable()
    };
    assert!(
        bad(SERVER, Ask::Quick, "<b>"),
        "its name is checked all the same"
    );
    assert!(bad("http://127.0.0.1:47923", Ask::Create, "Bea"));
    assert!(bad(SERVER, Ask::Join("KXR".into()), "Bea"));
    assert!(bad(SERVER, Ask::Join(String::new()), "Bea"));
    assert!(bad(SERVER, Ask::Join("KXRT".into()), "<b>"));
}

#[test]
fn the_name_rule_is_the_servers() {
    let rules = rules();
    let rule = online_link::name_rule(&rules, &english());
    assert!(rule.contains(&rules.name_length.to_string()));
    for mark in ServerRules::NAME_PUNCTUATION.trim().chars() {
        assert!(rule.contains(mark));
        let name = format!("A{mark}B");
        assert_eq!(rules.clean_name(&name), name, "{mark} is taken");
    }
}

#[test]
fn the_first_server_is_the_releases_or_this_machines() {
    let rules = rules();
    assert_eq!(online_link::first_server(&rules), rules.default_server_url);
    let mut bare = rules.copy();
    bare.default_server_url = "http://nowhere".into();
    assert_eq!(
        online_link::first_server(&bare),
        format!("ws://127.0.0.1:{}", rules.port)
    );
}

#[test]
fn every_refusal_has_its_sentence_in_every_language() {
    let root = PathBuf::from(bots::data_root());
    for code in ["fr", "es", "de", "it"] {
        let lang = Language::load(code, &root);
        for reason in 0..online_link::REFUSALS.len() as i32 {
            let said = online_link::refusal(&lang, reason);
            assert_ne!(
                said,
                online_link::REFUSALS[reason as usize],
                "{code} {reason}"
            );
        }
        for line in [
            online_link::NO_CONNECTION,
            online_link::LOST,
            online_link::AWAY,
            online_link::NO_DATA,
            room_text::MATCH,
            room_text::STEADY,
            room_text::NO_BONUSES,
        ] {
            assert_ne!(lang.t(line), line, "{code}: {line}");
        }
        // Italian's word is the English one: held to being in the catalogue.
        let catalog = shell::language::load_catalog(&root, code);
        assert!(catalog.find("Scenario", "").is_some(), "{code}: Scenario");
    }
    assert_eq!(
        online_link::refusal(&english(), 99),
        "The server refused this game."
    );
}

// ---- The Online screen ----

#[test]
fn the_online_screen_connects_only_a_link_with_no_problem() {
    let (rules, lang) = (rules(), english());
    let mut menu = OnlineMenu::new(SERVER, "");
    let press = |menu: &mut OnlineMenu, input| menu.input(input, &rules, &lang);
    assert_eq!(press(&mut menu, OnlineInput::Quick), None, "no name yet");
    assert!(menu.problem && menu.status.starts_with("A name is"));
    assert_eq!(press(&mut menu, OnlineInput::Name("Ada".into())), None);
    assert!(!menu.problem && menu.status.is_empty(), "editing clears it");
    assert_eq!(press(&mut menu, OnlineInput::Join), None, "no code yet");
    for letter in ['k', 'x', 'r', 't'] {
        press(&mut menu, OnlineInput::Code(CodeEdit::Type(letter)));
    }
    assert_eq!(menu.code(), "KXRT");
    assert_eq!(menu.slot, 4, "past the last slot: Join's");
    let Some(OnlineAction::Connect(link)) = press(&mut menu, OnlineInput::Join) else {
        panic!("the code joined");
    };
    assert_eq!(link.ask, Ask::Join("KXRT".into()));
    assert_eq!(link.player_name, "Ada");
    assert_eq!(link.server_url, SERVER);

    // The server is typed (a LAN's): a bad one is the problem, a good one is played on.
    press(&mut menu, OnlineInput::Server("lan box".into()));
    assert_eq!(press(&mut menu, OnlineInput::Quick), None);
    assert!(menu.problem && menu.status.starts_with("The server must be"));
    press(
        &mut menu,
        OnlineInput::Server(" ws://192.168.1.20:47923 ".into()),
    );
    assert!(!menu.problem, "editing clears it");
    let Some(OnlineAction::Connect(link)) = press(&mut menu, OnlineInput::Quick) else {
        panic!("the LAN's server dialled");
    };
    assert_eq!(link.server_url, "ws://192.168.1.20:47923");

    // While it connects the choices wait; Back gives up.
    menu.connecting(&lang);
    assert_eq!(press(&mut menu, OnlineInput::Create), None);
    assert_eq!(
        press(&mut menu, OnlineInput::Back),
        Some(OnlineAction::GiveUp)
    );
    assert_eq!(
        press(&mut menu, OnlineInput::Back),
        Some(OnlineAction::Close)
    );
}

#[test]
fn the_code_is_typed_erased_turned_and_pasted() {
    let (rules, lang) = (rules(), english());
    let mut menu = OnlineMenu::new(SERVER, "Ada");
    let edit = |menu: &mut OnlineMenu, edit| {
        menu.input(OnlineInput::Code(edit), &rules, &lang);
    };
    edit(&mut menu, CodeEdit::Paste(" ab-cd ".into()));
    assert_eq!(menu.code(), "ABCD");
    edit(&mut menu, CodeEdit::Erase);
    assert_eq!(
        menu.code(),
        "ABC",
        "Backspace past the last slot empties the last"
    );
    edit(&mut menu, CodeEdit::Slot(0));
    edit(&mut menu, CodeEdit::Turn(1));
    assert_eq!(menu.code(), "BBC");
    edit(&mut menu, CodeEdit::Type('i'));
    assert_eq!(menu.code(), "BBC", "an I is no code letter");
    assert_eq!(menu.slot, 0);
}

#[test]
fn a_slot_taken_up_is_put_down_by_what_is_no_turn_of_it() {
    let (rules, lang) = (rules(), english());
    let mut menu = OnlineMenu::new(SERVER, "Ada");
    let mut edit = |edit| {
        menu.input(OnlineInput::Code(edit), &rules, &lang);
        (menu.slot, menu.taken_up)
    };
    assert_eq!(edit(CodeEdit::TakeUp(2)), (2, true));
    assert_eq!(edit(CodeEdit::Turn(1)), (2, true));
    assert_eq!(edit(CodeEdit::Beside(1)), (3, true));
    assert_eq!(edit(CodeEdit::Beside(1)), (3, true), "none past the last");
    assert_eq!(edit(CodeEdit::TakeUp(3)), (3, false), "pressed again");
    assert_eq!(edit(CodeEdit::TakeUp(3)), (3, true));
    assert_eq!(edit(CodeEdit::TakeUp(0)), (0, true), "another's instead");
    assert_eq!(edit(CodeEdit::Beside(-1)), (0, true));
    assert_eq!(edit(CodeEdit::Type('k')), (1, false));
    assert_eq!(edit(CodeEdit::TakeUp(1)), (1, true));
    assert_eq!(edit(CodeEdit::PutDown), (1, false));
}

#[test]
fn a_session_ended_says_why_and_offers_its_room_back() {
    let (rules, lang) = (rules(), english());
    let mut menu = OnlineMenu::new(SERVER, "Ada");
    menu.open(&lang.t(online_link::LOST), "KXRT");
    assert!(menu.problem);
    assert_eq!(menu.code(), "KXRT");
    let Some(OnlineAction::Connect(link)) = menu.input(OnlineInput::Rejoin, &rules, &lang) else {
        panic!("rejoined");
    };
    assert_eq!(link.room(), "KXRT");
}

// ---- The room screen ----

fn shown<'a>(roster: &'a RoomRoster, serial: u64, note: &'a str) -> RoomShown<'a> {
    RoomShown {
        roster,
        serial,
        note,
        just_ended: false,
        beginning: false,
        heard_ms: 0,
        now_ms: 0,
    }
}

#[test]
fn the_room_lists_every_seat_its_bots_and_its_watchers() {
    let lang = english();
    let mut room = roster(true, false, false);
    room.players.push(Player::new("Cy", false, false, true));
    room.players[1].bot = true;
    let (model, _) = RoomScreen::new().show(&shown(&room, 1, ""), &lang);
    assert_eq!(model.code, "KXRT");
    assert_eq!(model.aboard, "Aboard · 2 of 4");
    let names: Vec<&str> = model.rows.iter().map(|row| row.name.as_str()).collect();
    assert_eq!(
        names,
        [
            "Ada",
            "Bea",
            "A bot takes this seat",
            "A bot takes this seat",
            "Cy"
        ]
    );
    assert!(model.rows[0].you);
    let tags = |at: usize| -> Vec<String> {
        model.rows[at]
            .tags
            .iter()
            .map(|(tag, _)| tag.clone())
            .collect()
    };
    assert_eq!(tags(0), ["host", "you"]);
    assert_eq!(tags(1), ["gone · a bot plays"]);
    assert_eq!(model.rows[4].lead, "·");
    assert_eq!(tags(4), ["watching"]);
    assert!(model.start_enabled && model.watch_enabled);
}

/// The fields are the host's of a waiting private room: never a guest's, a quick game's or in play.
#[test]
fn the_rooms_choices_are_shown_and_only_its_host_may_change_them() {
    let lang = english();
    let room = roster(true, false, false);
    let (model, _) = RoomScreen::new().show(&shown(&room, 1, ""), &lang);
    let lines: Vec<(&str, &str)> = model
        .choices
        .iter()
        .map(|(name, value)| (name.as_str(), value.as_str()))
        .collect();
    assert_eq!(
        lines,
        [
            ("Ship", "Steamer"),
            ("Seats", "4"),
            ("Bots", "Normal"),
            ("Time of day", "Dusk"),
            ("Rules", "Steady sinking · Bonuses"),
        ]
    );
    assert!(model.choosing);
    let guest = roster(false, false, false);
    assert!(
        !RoomScreen::new()
            .show(&shown(&guest, 1, ""), &lang)
            .0
            .choosing
    );
    let mut quick = roster(true, false, false);
    quick.quick = true;
    assert!(
        !RoomScreen::new()
            .show(&shown(&quick, 1, ""), &lang)
            .0
            .choosing
    );
    let mut playing = roster(true, false, false);
    playing.playing = true;
    assert!(
        !RoomScreen::new()
            .show(&shown(&playing, 1, ""), &lang)
            .0
            .choosing
    );

    // The room holds the seats chosen, its bots in those nobody plays.
    let mut two = roster(true, false, false);
    two.choices.seats = 2;
    two.choices.fast = true;
    two.choices.bonuses = false;
    two.choices.scenario = "steamer_holed".to_owned();
    let (model, _) = RoomScreen::new().show(&shown(&two, 1, ""), &lang);
    assert_eq!(model.aboard, "Aboard · 2 of 2");
    assert_eq!(model.rows.len(), 2);
    assert_eq!(model.choices[1].0, "Scenario");
    assert_eq!(model.choices[5].1, "Fast sinking · No bonuses");
    assert_eq!(
        online_link::refusal(&lang, Refusal::Choices as i32),
        "The server does not take these choices: choose others."
    );
}

#[test]
fn the_hosts_start_is_asked_once_a_showing() {
    let lang = english();
    let room = roster(true, false, false);
    let mut screen = RoomScreen::new();
    screen.show(&shown(&room, 1, ""), &lang);
    assert!(screen.start(&room, false), "asked");
    assert!(!screen.start(&room, false), "once");
    let (model, _) = screen.show(&shown(&room, 1, ""), &lang);
    assert!(!model.start_enabled);
    assert_eq!(model.start, "Starting…");
    let (model, _) = screen.show(&shown(&room, 1, "Busy"), &lang);
    assert!(model.start_enabled, "a refusal is the server's answer");
    let guest = roster(false, false, false);
    assert!(!RoomScreen::new().start(&guest, false), "the host's alone");
}

#[test]
fn a_start_pressed_as_the_last_match_lingers_is_asked_as_the_room_opens() {
    let lang = english();
    let mut lingering = roster(true, false, false);
    lingering.playing = true;
    let mut screen = RoomScreen::new();
    let ended = RoomShown {
        just_ended: true,
        ..shown(&lingering, 1, "")
    };
    let (model, _) = screen.show(&ended, &lang);
    assert!(model.status.starts_with("That match is over"));
    assert!(model.start_enabled);
    assert!(!screen.start(&lingering, true), "queued, not sent");
    let open = roster(true, false, false);
    let (_, start_now) = screen.show(&shown(&open, 2, ""), &lang);
    assert!(start_now, "sent as the room opens");
}

#[test]
fn the_command_lines_ask_is_named_by_a_word() {
    assert_eq!(Ask::named("quick"), Ask::Quick);
    assert_eq!(Ask::named("Create"), Ask::Create);
    assert_eq!(Ask::named("kxrt"), Ask::Join("kxrt".into()));
    assert_eq!(Ask::named("join KXRT"), Ask::Join("KXRT".into()));
}
