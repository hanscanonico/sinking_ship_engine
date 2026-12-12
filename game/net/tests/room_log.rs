//! RoomLogTests (from the Godot test_room_log.gd): what the server's log says of a room, the lines
//! an operator reads to know who plays, who hosts, and who the bots stand in for.

use crate::room_fixtures::RoomFixtures;

#[test]
fn a_match_every_seat_of_which_a_player_takes_has_no_bots() {
    let mut fixture = RoomFixtures::new();
    let players = fixture.room_of(fixture.match_rules.seats as usize);
    fixture.client(players[0]).start_match();
    fixture.beat(1);
    assert!(fixture.logged("match begins"));
    assert!(
        !fixture.logged("bots on the rest"),
        "no seat is left for a bot"
    );
}

#[test]
fn a_match_with_seats_to_spare_says_bots_take_them() {
    let mut fixture = RoomFixtures::new();
    let players = fixture.room_of(2);
    fixture.client(players[0]).start_match();
    fixture.beat(1);
    assert!(fixture.logged("Player 1 seat 1 · bots on the rest"));
}

#[test]
fn the_host_leaving_names_who_hosts_now() {
    let mut fixture = RoomFixtures::new();
    let players = fixture.room_of(3);
    fixture.client(players[0]).leave_room();
    fixture.beat(1);
    assert!(fixture.logged("Player 0 left"));
    assert!(fixture.logged("Player 1 hosts now"), "the new host named");
    let roster = fixture.client(players[1]).roster.clone().unwrap();
    assert!(roster.you_host(), "as the room says");
}

#[test]
fn a_player_leaving_leaves_the_host_unnamed() {
    let mut fixture = RoomFixtures::new();
    let players = fixture.room_of(3);
    fixture.client(players[2]).leave_room();
    fixture.beat(1);
    assert!(fixture.logged("Player 2 left"));
    assert!(!fixture.logged("hosts now"), "the host is the same");
}
