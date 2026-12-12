//! Ours (ADR 0118 item 3): a private room's host chooses its match, which every member is shown
//! and BEGIN carries; a quick game plays the server's ships in turn. Both ends make one match,
//! its config the server's to the data hash; forged choices are refused, the room's left alone.

use crate::room_fixtures::{
    default_rules, flat_rules, net, with, Player, RoomFixtures, SERVER_PEER,
};
use net::room_choices::TIMES;
use net::room_roster::Player as Listed;
use net::wire_codec::Kind;
use net::{
    ClientEvent, ClientState, LoopbackTransport, NetClock, NetConditions, Refusal, RoomChoices,
    RoomClient, RoomCodec, RoomRoster, RoomServer, Transport,
};
use sim::fleet::Fleet;
use sim::match_choices::MatchChoices;
use sim::match_config::MatchConfig;
use sim::seed_streams::SeedStreams;
use std::sync::{Arc, Mutex};

/// A player's choices as the offline menu picks them.
fn picked(ship: &str, scenario: &str, seats: i32) -> MatchChoices {
    let mut choices = MatchChoices::new();
    choices.ship = ship.to_string();
    choices.scenario = scenario.to_string();
    choices.seats = seats;
    choices
}

/// The config the server plays a client's room's match by.
fn served(fixture: &mut RoomFixtures, player: Player) -> Arc<MatchConfig> {
    let room = fixture.room(player);
    Arc::clone(&room.host.as_ref().expect("a match on").runner.sim.config)
}

/// The choices a client's room shows it.
fn shown(fixture: &mut RoomFixtures, player: Player) -> RoomChoices {
    let roster = fixture.client(player).roster.clone();
    roster.expect("a client in a room").choices
}

/// A private room's host picks a ship by her scenario, seats, pace, bonuses, bots and time of
/// day: every member is shown them, and the match each begins is the server's, to its hash.
#[test]
fn a_hosts_choices_are_shown_to_the_room_and_played() {
    let mut fixture = RoomFixtures::new();
    let players = fixture.room_of(2);
    let standard = shown(&mut fixture, players[1]);
    assert_eq!(
        standard.ship, "steamer",
        "the match rules' ship until chosen"
    );
    assert_eq!((standard.seats, standard.bot_tier.as_str()), (8, "normal"));
    let marks: Vec<usize> = players.iter().map(|p| fixture.mark(*p)).collect();
    let mut choices = picked("", "tug_coast", 3);
    choices.fast = true;
    choices.bonuses = false;
    choices.bot_tier = "easy".to_string();
    fixture.client(players[0]).choose(&choices, "night");
    fixture.beat(1);
    let expected = RoomChoices {
        ship: "tug".to_string(),
        scenario: "tug_coast".to_string(),
        bot_tier: "easy".to_string(),
        seats: 3,
        fast: true,
        bonuses: false,
        crowd: false,
        time: "night".to_string(),
    };
    for player in &players {
        assert_eq!(
            shown(&mut fixture, *player),
            expected,
            "every member is shown"
        );
    }

    assert!(
        fixture.logged("ship tug · tug_coast · 3 seats · fast · bonuses off · easy bots · night")
    );
    fixture.client(players[0]).start_match();
    fixture.beat(1);
    let server = served(&mut fixture, players[0]);
    assert_eq!(Fleet::name_of(&server.ship), "tug");
    assert_eq!(server.seats, 3);
    assert_eq!(server.bot_tier, "easy", "its bots the tier chosen");
    assert!(server.bonus_rules.is_none(), "no bonuses");
    assert_eq!(server.scenario.clock, fixture.match_rules.fast_clock);
    for (player, mark) in players.iter().zip(&marks) {
        let begun = fixture.begun(*player, *mark);
        assert_eq!(begun.len(), 1, "the match began");
        let (config, _) = &begun[0];
        assert_eq!(config.data_hash(), server.data_hash(), "one match");
        assert_eq!(
            (Fleet::name_of(&config.ship), config.seats),
            ("tug", 3),
            "the client's of the choices BEGIN carried"
        );
        assert_eq!(
            fixture.client(*player).played(),
            &expected,
            "and drawn at night"
        );
    }

    assert!(fixture.logged("match begins · tug · tug_coast · seed"));
}

/// Every choice a host may forge is refused (CHOICES), the room's left as it was: no ship of
/// the fleet, a path for a name, another ship's scenario, seats past hers or fewer than the
/// players, a bot tier or time of day there is none of, a crowd; one not the host is NOT_HOST.
#[test]
fn forged_choices_are_refused() {
    let mut fixture = RoomFixtures::new();
    let players = fixture.room_of(2);
    let standard = shown(&mut fixture, players[0]);
    let mut crowd = picked("steamer", "", 64);
    crowd.crowd = true;
    let mut no_tier = picked("tug", "", 2);
    no_tier.bot_tier = "nightmare".to_string();
    let mut tier_path = picked("tug", "", 2);
    tier_path.bot_tier = "../bots/easy".to_string();
    let forged = [
        (picked("nope", "", 0), "no such ship"),
        (picked("../ships/tug", "", 0), "a path for a ship"),
        (picked("flat_deck", "", 0), "a ship file of no fleet's"),
        (picked("tug", "barque_coast", 0), "another ship's scenario"),
        (picked("tug", "tug_coast.json", 0), "a scenario's file"),
        (
            picked("", "../sinking/tug_coast", 0),
            "a path for a scenario",
        ),
        (picked("tug", "tug_nowhere", 0), "no such scenario"),
        (picked("tug", "", 7), "seats past hers"),
        (picked("tug", "", 1), "fewer seats than players"),
        (no_tier, "no such bot tier"),
        (tier_path, "a path for a bot tier"),
        (crowd, "a crowd"),
    ];
    let forged = forged.map(|(choices, said)| (choices, "afternoon", said));
    let times = [(picked("tug", "", 2), "noon", "no such time of day")];
    for (choices, time, said) in forged.into_iter().chain(times) {
        let mark = fixture.mark(players[0]);
        fixture.client(players[0]).choose(&choices, time);
        fixture.beat(1);
        assert_eq!(
            fixture.refusals(players[0], mark),
            vec![Refusal::Choices as i32],
            "{said}: refused"
        );
        assert_eq!(fixture.room(players[0]).choices, standard, "{said}: kept");
        assert_eq!(fixture.client(players[0]).state, ClientState::Room);
    }

    let mark = fixture.mark(players[1]);
    fixture
        .client(players[1])
        .choose(&picked("tug", "", 2), "afternoon");
    fixture.beat(1);
    assert_eq!(
        fixture.refusals(players[1], mark),
        vec![Refusal::NotHost as i32]
    );
    assert_eq!(fixture.room(players[0]).choices, standard);
    assert_eq!(fixture.server.connection_count(), 2, "nobody cut off");
}

/// A room holds no more players than its match's seats: a JOIN past them, or a watcher's WATCH
/// to play, is ROOM_FULL; a player who watches frees a seat.
#[test]
fn a_room_holds_no_more_players_than_its_seats() {
    let mut fixture = RoomFixtures::new();
    let players = fixture.room_of(2);
    fixture
        .client(players[0])
        .choose(&picked("tug", "", 2), "afternoon");
    fixture.beat(1);
    let code = fixture.code_of(players[0]);
    let third = fixture.connect_client("Third");
    fixture.beat(1);
    let mark = fixture.mark(third);
    fixture.client(third).join_room(&code);
    fixture.beat(1);
    assert_eq!(
        fixture.refusals(third, mark),
        vec![Refusal::RoomFull as i32]
    );

    fixture.client(players[1]).watch(true);
    fixture.beat(1);
    fixture.client(third).join_room(&code);
    fixture.beat(1);
    assert_eq!(fixture.room(players[0]).members.len(), 3, "a seat freed");
    let mark = fixture.mark(players[1]);
    fixture.client(players[1]).watch(false);
    fixture.beat(1);
    assert_eq!(
        fixture.refusals(players[1], mark),
        vec![Refusal::RoomFull as i32]
    );
    assert_eq!(fixture.room(players[0]).players(), 2, "still two to play");
    fixture.client(players[0]).start_match();
    fixture.beat(1);
    assert_eq!(fixture.room(players[0]).phase, net::RoomPhase::Playing);
}

/// A quick game plays the server's ships in turn (`quick_ships`), by its rules, each shown in
/// the room before it starts; its host may choose none of it. Both ends play one match.
#[test]
fn quick_games_play_the_servers_ships_in_turn() {
    let rules = with(|rules| {
        rules.players_per_room = 1;
        rules.starts_per_second = 3;
        rules.quick_ships = vec!["flat_deck".to_string(), "tug".to_string()];
    });
    let mut fixture = RoomFixtures::of(Some(rules), Some(flat_rules(None)));
    for ship in ["flat_deck", "tug", "flat_deck"] {
        let player = fixture.connect_client(ship);
        fixture.beat(1);
        let mark = fixture.mark(player);
        fixture.client(player).quick_game();
        fixture.beat(1);
        let roster = fixture.client(player).roster.clone().expect("a room");
        assert!(roster.quick);
        assert_eq!(roster.choices.ship, ship, "the next ship in turn");
        let begun = fixture.begun(player, mark);
        assert_eq!(begun.len(), 1, "{ship}: full, it starts at once");
        let server = served(&mut fixture, player);
        assert_eq!(Fleet::name_of(&begun[0].0.ship), ship);
        assert_eq!(
            begun[0].0.data_hash(),
            server.data_hash(),
            "{ship}: one match"
        );
        assert_eq!(server.seats, roster.choices.seats);
        let mark = fixture.mark(player);
        fixture
            .client(player)
            .choose(&picked("tug", "", 2), "afternoon");
        fixture.beat(1);
        assert_eq!(
            fixture.refusals(player, mark),
            vec![Refusal::Playing as i32],
            "a quick game's choices are the server's"
        );
    }

    let waiting = with(|rules| rules.quick_ships = vec!["tug".to_string()]);
    let mut fixture = RoomFixtures::of(Some(waiting), Some(flat_rules(None)));
    let player = fixture.connect_client("Waiting");
    fixture.beat(1);
    fixture.client(player).quick_game();
    fixture.beat(1);
    let mark = fixture.mark(player);
    fixture
        .client(player)
        .choose(&picked("flat_deck", "", 2), "afternoon");
    fixture.beat(1);
    assert_eq!(
        fixture.refusals(player, mark),
        vec![Refusal::Choices as i32],
        "nor while it waits"
    );
    assert_eq!(shown(&mut fixture, player).ship, "tug");
}

/// The shipped quick ships each take a room's players, as `RoomServer::problems` holds them;
/// a ship of no fleet's is a problem.
#[test]
fn the_shipped_quick_ships_are_played() {
    let shipped = with(|_| {});
    assert!(!shipped.quick_ships.is_empty());
    let rules = Arc::new(default_rules());
    assert_eq!(
        RoomServer::problems(&shipped, &net(), &rules),
        Vec::<String>::new()
    );
    let none = with(|rules| rules.quick_ships = vec!["nope".to_string()]);
    let problems = RoomServer::problems(&none, &net(), &rules);
    assert!(problems
        .iter()
        .any(|problem| problem.contains("quick_ships")));
    let small = with(|rules| rules.quick_ships = vec!["tug".to_string()]);
    let problems = RoomServer::problems(&small, &net(), &rules);
    assert!(
        problems.iter().any(|problem| problem.contains("seats")),
        "the tug's six seats hold no room of eight: {problems:?}"
    );
}

/// A BEGIN whose match hash is not the match this client makes of its choices is a match its
/// data would not play alike: it hangs up with DATA, and begins nothing.
#[test]
fn a_begin_of_another_match_hash_is_hung_up_on() {
    let rules = Arc::new(default_rules());
    let codec = RoomCodec::new(&RoomServer::data_hash(&rules, &net()).expect("readable data"));
    let mut server_end = LoopbackTransport::new(
        SERVER_PEER,
        NetClock::new(),
        NetConditions::default(),
        SeedStreams::derive_seat(1, 0),
    );
    let client_end = LoopbackTransport::new(
        2,
        NetClock::new(),
        NetConditions::default(),
        SeedStreams::derive_seat(1, 1),
    );
    LoopbackTransport::link(&server_end, &client_end);
    let wire: Arc<Mutex<dyn Transport + Send>> = Arc::new(Mutex::new(client_end));
    let mut client =
        RoomClient::new(wire, Arc::clone(&rules), net(), "Ada").expect("a client of readable data");
    client.poll();
    let roster = RoomRoster {
        code: "ABCD".to_string(),
        you: 0,
        players: vec![Listed::new("Ada", true, false, false)],
        ..RoomRoster::default()
    };
    server_end.send(2, &codec.encode_bare(Kind::Welcome));
    server_end.send(2, &codec.encode_roster(&roster));
    let choices = RoomChoices {
        ship: "steamer".to_string(),
        seats: 2,
        ..RoomChoices::default()
    };
    server_end.send(
        2,
        &codec.encode_begin(1701, 0, &choices, "0123456789abcdef", ""),
    );
    client.poll();
    assert_eq!(client.state, ClientState::Closed, "the client hangs up");
    assert_eq!(client.close_reason, Refusal::Data as i32);
    let began = client
        .take_events()
        .iter()
        .any(|event| matches!(event, ClientEvent::Began { .. }));
    assert!(!began, "and begins nothing");
}

/// The times of day a room may be drawn in are the drawing's, by the same codes.
#[test]
fn the_times_of_day_are_the_drawings() {
    assert_eq!(TIMES, drawing::dusk::CODES);
}
