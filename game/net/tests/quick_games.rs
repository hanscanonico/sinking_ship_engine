//! QuickGamesTests (from the Godot test_quick_games.gd): no code needed, everyone asking waits in
//! one room, which starts on its own once its wait is over or it is full, bots on the empty
//! seats. Over loopbacks, as RoomClients a menu would drive.

use crate::room_fixtures::{with, RoomFixtures};
use net::{ClientState, RoomPhase, ServerRules};

/// Everyone asking is put in one room, no code needed, which starts on its own once its wait is
/// over (the players seated in the order they asked, bots on the rest), and whoever asks once it
/// is on finds a new one waiting.
#[test]
fn a_quick_game_seats_everyone_waiting_together() {
    let mut fixture = RoomFixtures::new();
    let players: Vec<_> = (0..3)
        .map(|index| fixture.connect_client(&format!("Quick {index}")))
        .collect();
    fixture.beat(1);
    let marks: Vec<usize> = players.iter().map(|player| fixture.mark(*player)).collect();
    for player in &players {
        fixture.client(*player).quick_game();
    }

    fixture.beat(1);
    let code = fixture.code_of(players[0]);
    let wait = ServerRules::beats(fixture.rules.quick_wait);
    for player in &players {
        let client = fixture.client(*player);
        assert_eq!(client.state, ClientState::Room);
        let roster = client.roster.as_ref().unwrap();
        assert_eq!(roster.code, code, "one room for everyone waiting");
        assert!(roster.quick, "and it is a quick game");
        assert!(
            (1..=i64::from(wait)).contains(&roster.starts_in),
            "counting down to its start"
        );
    }

    assert_eq!(fixture.server.room_count(), 1);
    fixture.beat(wait - 1);
    assert_eq!(
        fixture.room(players[0]).phase,
        RoomPhase::Waiting,
        "it waits out its wait"
    );
    fixture.beat(1);
    assert_eq!(
        fixture.room(players[0]).phase,
        RoomPhase::Playing,
        "then starts with nobody pressing Start"
    );
    let seats: Vec<i32> = players
        .iter()
        .zip(&marks)
        .flat_map(|(player, mark)| fixture.begun(*player, *mark))
        .map(|(_, seat)| seat)
        .collect();
    assert_eq!(
        seats,
        vec![0, 1, 2],
        "the players take the first seats, in order"
    );
    let room = fixture.room(players[0]);
    for seat in 0..room.host.as_ref().unwrap().runner.sim.config.seats {
        assert_eq!(room.is_bot(seat), seat >= 3, "seat {seat}");
    }

    let late = fixture.connect_client("Late");
    fixture.beat(1);
    fixture.client(late).quick_game();
    fixture.beat(1);
    assert_eq!(fixture.client(late).state, ClientState::Room);
    assert_ne!(
        fixture.code_of(late),
        code,
        "a quick game on is not joined: a new one waits"
    );
    assert!(fixture.client(late).roster.as_ref().unwrap().quick);
}

/// A quick game that fills starts at once, its wait cut short.
#[test]
fn a_full_quick_game_starts_at_once() {
    let mut fixture = RoomFixtures::of(Some(with(|rules| rules.players_per_room = 2)), None);
    let players = [fixture.connect_client("Ada"), fixture.connect_client("Bea")];
    fixture.beat(1);
    for player in &players {
        fixture.client(*player).quick_game();
    }

    fixture.beat(1);
    assert_eq!(
        fixture.room(players[0]).phase,
        RoomPhase::Playing,
        "full, it starts"
    );
    assert_eq!(fixture.code_of(players[1]), fixture.code_of(players[0]));
    assert!(fixture.logged("is a quick game"));
}

/// A quick game where everyone watches has nobody to play: it waits again rather than start, and
/// starts once someone plays.
#[test]
fn a_quick_game_of_watchers_waits_for_a_player() {
    let mut fixture = RoomFixtures::new();
    let watcher = fixture.connect_client("Ada");
    fixture.beat(1);
    fixture.client(watcher).quick_game();
    fixture.beat(1);
    fixture.client(watcher).watch(true);
    let wait = ServerRules::beats(fixture.rules.quick_wait);
    fixture.beat(wait);
    assert_eq!(
        fixture.room(watcher).phase,
        RoomPhase::Waiting,
        "nobody plays: nothing starts"
    );
    let starts_in = fixture.client(watcher).roster.as_ref().unwrap().starts_in;
    assert!(
        (i64::from(wait - 1)..=i64::from(wait)).contains(&starts_in),
        "it waits again, and says so"
    );
    fixture.client(watcher).watch(false);
    fixture.beat(wait);
    assert_eq!(fixture.room(watcher).phase, RoomPhase::Playing);
}
