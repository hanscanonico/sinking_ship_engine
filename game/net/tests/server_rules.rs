//! ServerRulesTests (from the Godot test_server_rules.gd): a server's limits (SH12, R9).

use crate::common;
use net::{NetRules, ServerRules};

/// RoomFixtures.rules_with.
pub fn rules_with(change: impl FnOnce(&mut ServerRules)) -> ServerRules {
    let mut changed = ServerRules::load_default(&common::data_root())
        .unwrap_or_else(|error| panic!("{error}"))
        .copy();
    change(&mut changed);
    changed
}

fn names(problems: &[String], field: &str) -> bool {
    problems.iter().any(|problem| problem.contains(field))
}

#[test]
fn the_shipped_rules_have_no_problems() {
    for root in [common::data_root(), common::reference_root()] {
        let rules = ServerRules::load_default(&root).unwrap_or_else(|error| panic!("{error}"));
        assert_eq!(rules.problems(), Vec::<String>::new(), "{root}");
        let net = NetRules::load_default(&root).unwrap();
        assert_eq!(net.problems(), Vec::<String>::new(), "nor the net rules");
    }
}

/// Ours: every field is read, by its Godot name (the loader's `end` refuses one left unread).
#[test]
fn the_shipped_rules_are_read_whole() {
    let rules = ServerRules::load_default(&common::data_root()).unwrap();
    assert_eq!(rules.port, 47923);
    assert_eq!(rules.bind_address, "127.0.0.1");
    assert_eq!(
        rules.default_server_url,
        "wss://shoal.vantage-ledger.com/ws"
    );
    assert_eq!(rules.players_per_room, 8);
    assert_eq!(rules.quick_wait, 15.0);
    assert_eq!((rules.fast, rules.bonuses), (false, true));
    assert_eq!(
        ServerRules::beats(rules.ping_interval),
        30,
        "a second is 30 beats"
    );
}

/// Ours: the extra max_connections are told SERVER_FULL; past them a socket is closed at once.
#[test]
fn the_socket_holds_twice_the_connections() {
    let rules = rules_with(|rules| rules.max_connections = 64);
    assert_eq!(rules.limits().max_connections, 128);
    assert_eq!(
        rules.limits().inbound_bytes,
        (rules.packet_bytes * rules.packets_per_second) as usize
    );
}

/// A waiting client is heard only through its pongs, a ping_interval apart plus the round trip.
#[test]
fn silence_outlasts_two_pings_and_a_second() {
    for silence in [1.1, 2.0, 2.9] {
        let refused = rules_with(|rules| {
            rules.ping_interval = 1.0;
            rules.silence_timeout = silence;
        });
        assert!(
            names(&refused.problems(), "silence_timeout"),
            "{silence} s is refused"
        );
    }

    let rules = rules_with(|changed| {
        changed.ping_interval = 1.0;
        changed.silence_timeout = 3.0;
    });
    assert_eq!(rules.problems(), Vec::<String>::new(), "3 s is enough");
}

/// A loading player is in a room too.
#[test]
fn loading_is_given_at_least_the_silence() {
    let rules = rules_with(|changed| {
        changed.silence_timeout = 10.0;
        changed.load_timeout = 9.0;
    });
    assert!(
        names(&rules.problems(), "load_timeout"),
        "less than the silence is refused"
    );
    let rules = rules_with(|changed| {
        changed.silence_timeout = 10.0;
        changed.load_timeout = 10.0;
    });
    assert_eq!(rules.problems(), Vec::<String>::new(), "as long is enough");
}

#[test]
fn bad_server_rules_are_told() {
    let rules = rules_with(|changed| {
        changed.port = 0x10000;
        changed.max_rooms = 0;
        changed.refusal_linger = 0.01;
        changed.name_length = 256;
        changed.players_per_room = 255;
    });
    let problems = rules.problems();
    for told in [
        "server: port must be within 1…65535",
        "server: max_rooms must be at least 1",
        "server: refusal_linger must be at least a tick",
        "server: name_length must be at most 255",
        "server: players_per_room must be at most 254",
    ] {
        assert!(problems.contains(&told.to_string()), "{told}: {problems:?}");
    }
}

#[test]
fn heavy_ships_are_bounded_and_never_quick() {
    let shipped = ServerRules::load_default(&common::data_root()).unwrap();
    assert_eq!(shipped.heavy_ships, vec!["titanic".to_string()]);
    assert_eq!(shipped.max_heavy_rooms, 2);
    let unbounded = rules_with(|changed| {
        changed.heavy_ships = vec!["titanic".to_string()];
        changed.max_heavy_rooms = 0;
    });
    assert!(names(&unbounded.problems(), "max_heavy_rooms"));
    let quick = rules_with(|changed| {
        changed.heavy_ships = vec!["steamer".to_string()];
        changed.max_heavy_rooms = 1;
        changed.quick_ships = vec!["steamer".to_string()];
    });
    assert!(names(
        &quick.problems(),
        "no quick_ships may be heavy_ships"
    ));
}

/// NamesAreBounded: "Ada\n" trimmed here, but refused by the codec (printable ASCII only).
#[test]
fn names_are_bounded() {
    let rules = ServerRules::load_default(&common::data_root()).unwrap();
    let longest = "N".repeat(rules.name_length as usize);
    for refused in ["", "   ", &format!("{longest}N"), "Zoë", "<b>"] {
        assert_eq!(rules.clean_name(refused), "", "{refused:?} is refused");
    }

    assert_eq!(
        rules.clean_name(&longest),
        longest,
        "the longest name is welcome"
    );
    assert_eq!(rules.clean_name("Mary-Jo O'Neil"), "Mary-Jo O'Neil");
    assert_eq!(
        rules.clean_name(" \tAda\n"),
        "Ada",
        "trimmed as strip_edges trims"
    );
}

#[test]
fn strip_edges_takes_every_character_up_to_the_space() {
    assert_eq!(ServerRules::strip_edges("\u{1}\t a b \r\n"), "a b");
    assert_eq!(
        ServerRules::strip_edges(" \u{a0}x"),
        "\u{a0}x",
        "a no-break space stays"
    );
    assert_eq!(ServerRules::strip_edges("   "), "");
}
