//! UntrustedPeersTests (from the Godot test_untrusted_peers.gd), the server's and the client's
//! part (the codec's alone is `room_codec`): every byte a client sends is hostile input (SH12,
//! R9), refused without a panic and its connection closed.

// Garbage, a packet cut short, one too big, one of a server's kind, a flood, a bad name, a guessed
// code too many, a silence, a client that stops reading. Rooms and connections are capped, the
// matches built budgeted, and a client's input reaches its own seat alone.

use crate::room_fixtures::{default_rules, flat_rules, net, with, RoomFixtures, SERVER_PEER};
use crate::rooms::last_input;
use net::room_roster::Player;
use net::shared_source::held;
use net::wire_codec::Kind;
use net::{
    ClientState, LoopbackTransport, NetClock, NetConditions, Refusal, RoomClient, RoomCodec,
    RoomRoster, RoomServer, ServerRules, Transport, WireCodec,
};
use sim::input_frame::InputFrame;
use sim::input_source::IdleSource;
use sim::seed_streams::SeedStreams;
use sim::sim_rng::SimRng;
use sim::ticks::Ticks;
use sim::vec2i::Vec2i;
use std::sync::{Arc, Mutex};

type End = Arc<Mutex<LoopbackTransport>>;

/// A walk to starboard on a tick, claiming to be a seat's.
fn walk(seat: i32, tick: i32) -> InputFrame {
    InputFrame::new(seat, tick, Vec2i::new(0, InputFrame::AXIS_MAX), 0, 0)
}

/// Sends bytes as a fresh end's first words (after a HELLO, when hello) and returns the end once
/// the server has had them.
fn send_raw(fixture: &mut RoomFixtures, bytes: &[u8], hello: bool) -> End {
    let end = fixture.raw_end();
    if hello {
        fixture.hello(&end, "Raw");
    }

    held(&end).send(SERVER_PEER, bytes);
    fixture.beat(1);
    end
}

/// Asserts the server refused an end for a reason and then let it go.
fn assert_turned_away(fixture: &mut RoomFixtures, end: &End, reason: Refusal) {
    let name = RoomCodec::REFUSAL_NAMES[reason as usize];
    assert_eq!(fixture.refusal(end), reason as i64, "refused for {name}");
    fixture.beat(ServerRules::beats(fixture.rules.refusal_linger));
    assert_eq!(held(end).closed(), vec![SERVER_PEER], "and let go");
}

fn one_player() -> RoomRoster {
    RoomRoster {
        code: "ABCD".to_string(),
        you: 0,
        players: vec![Player::new("Ada", true, false, false)],
        ..RoomRoster::default()
    }
}

fn resized(bytes: &[u8], size: usize) -> Vec<u8> {
    let mut resized = bytes.to_vec();
    resized.resize(size, 0);
    resized
}

#[test]
fn garbage_before_a_hello_is_turned_away() {
    let mut fixture = RoomFixtures::new();
    let mut noise = SimRng::new(7);
    let mut random: Vec<u8> = (0..40).map(|_| noise.randi_range(0, 255) as u8).collect();
    random[0] = 0xFF;
    let mut other_data = random.clone();
    other_data[0] = WireCodec::PROTOCOL_VERSION as u8;
    let join = fixture.codec.encode_join("ABCD");
    let input = fixture.codec.wire.encode_inputs(&[walk(0, 0)]);
    let cases = [
        (Vec::new(), Refusal::Malformed),
        (vec![WireCodec::PROTOCOL_VERSION as u8], Refusal::Malformed),
        (random, Refusal::Version),
        (other_data, Refusal::Data),
        (join, Refusal::Malformed),
        (input, Refusal::Malformed),
    ];
    for (bytes, reason) in cases {
        let end = send_raw(&mut fixture, &bytes, false);
        assert_turned_away(&mut fixture, &end, reason);
    }

    assert_eq!(fixture.server.connection_count(), 0);
}

#[test]
fn short_unknown_and_server_only_packets_are_turned_away() {
    let mut fixture = RoomFixtures::new();
    let join = fixture.codec.encode_join("ABCD");
    let cut_short = resized(&join, join.len() - 2);
    let create = fixture.codec.encode_bare(Kind::Create);
    let too_long = resized(&create, create.len() + 1);
    let mut no_kind = create;
    no_kind[1 + WireCodec::HASH_BYTES] = WireCodec::KIND_COUNT as u8;
    let mut not_ascii = fixture.codec.encode_join("ABCD");
    let last = not_ascii.len() - 1;
    not_ascii[last] = 0xC3;
    let packets = [
        cut_short,
        too_long,
        no_kind,
        not_ascii,
        fixture.codec.encode_bare(Kind::Welcome),
        fixture
            .codec
            .encode_begin(1, 0, &seated(8), "0123456789abcdef", ""),
        fixture.codec.encode_hello("Twice"),
    ];
    for bytes in packets {
        let end = send_raw(&mut fixture, &bytes, true);
        assert_turned_away(&mut fixture, &end, Refusal::Malformed);
    }
}

#[test]
fn an_oversized_packet_is_turned_away() {
    let mut fixture = RoomFixtures::new();
    let big = resized(
        &fixture.codec.encode_join("ABCD"),
        fixture.rules.packet_bytes as usize + 1,
    );
    let end = send_raw(&mut fixture, &big, true);
    assert_turned_away(&mut fixture, &end, Refusal::Malformed);
}

#[test]
fn names_are_bounded() {
    let mut fixture = RoomFixtures::new();
    let longest = "N".repeat(fixture.rules.name_length as usize);
    let too_long = format!("{longest}N");
    let refused = ["", "   ", too_long.as_str(), "Zoë", "<b>", "Ada\n"];
    let mut typed: Vec<&str> = refused.to_vec();
    typed.extend([longest.as_str(), "Mary-Jo O'Neil"]);
    let clients: Vec<_> = typed
        .iter()
        .map(|name| fixture.connect_client(name))
        .collect();
    fixture.beat(1);
    for (index, name) in refused.iter().enumerate() {
        let client = fixture.client(clients[index]);
        assert_eq!(client.state, ClientState::Closed, "{name:?} is refused");
        let reasons = [Refusal::Name as i32, Refusal::Malformed as i32];
        assert!(reasons.contains(&client.close_reason), "{name:?}");
    }

    let welcome = clients.len() - 2;
    assert_eq!(
        fixture.client(clients[welcome]).state,
        ClientState::Lobby,
        "the longest name is welcome"
    );
    assert_eq!(
        fixture.client(clients[welcome + 1]).state,
        ClientState::Lobby
    );
}

#[test]
fn room_attempts_are_capped() {
    let mut fixture = RoomFixtures::new();
    let guesser = fixture.connect_client("Guesser");
    let mark = fixture.mark(guesser);
    fixture.beat(1);
    for _ in 0..=fixture.rules.room_attempts {
        fixture.client(guesser).join_room("ZZZZ");
        fixture.beat(1);
    }

    let reasons = fixture.refusals(guesser, mark);
    assert_eq!(
        reasons.len() as i32,
        fixture.rules.room_attempts,
        "every guess refused"
    );
    assert!(reasons
        .iter()
        .all(|reason| *reason == Refusal::NoRoom as i32));
    let client = fixture.client(guesser);
    assert_eq!(
        client.state,
        ClientState::Closed,
        "one too many ends the connection"
    );
    assert_eq!(client.close_reason, Refusal::Attempts as i32);
}

/// Attempts come back one an attempt_refill, so a player going from room to room is not cut
/// off; a burst past room_attempts still is.
#[test]
fn room_attempts_come_back_with_time() {
    let mut fixture = RoomFixtures::of(Some(with(|rules| rules.attempt_refill = 1.0)), None);
    let guesser = fixture.connect_client("Guesser");
    let mark = fixture.mark(guesser);
    fixture.beat(1);
    for _ in 0..fixture.rules.room_attempts {
        fixture.client(guesser).join_room("ZZZZ");
        fixture.beat(1);
    }

    fixture.beat(Ticks::RATE);
    fixture.client(guesser).join_room("ZZZZ");
    fixture.beat(1);
    assert_eq!(
        fixture.client(guesser).state,
        ClientState::Lobby,
        "one more, a refill later"
    );
    let refused = fixture.refusals(guesser, mark).len() as i32;
    assert_eq!(refused, fixture.rules.room_attempts + 1);
    fixture.client(guesser).join_room("ZZZZ");
    fixture.beat(1);
    let client = fixture.client(guesser);
    assert_eq!(client.state, ClientState::Closed, "but not two");
    assert_eq!(client.close_reason, Refusal::Attempts as i32);
}

/// Building a match stalls every room: the server builds starts_per_second at most, one
/// connection waits start_cooldown between two, and a START past either is refused BUSY.
#[test]
fn match_builds_are_budgeted() {
    let rules = with(|rules| {
        rules.starts_per_second = 1;
        rules.start_cooldown = 5.0;
    });
    let mut fixture = RoomFixtures::of(Some(rules), Some(flat_rules(None)));
    let first = fixture.room_of(1)[0];
    let second = fixture.room_of(1)[0];
    let busy = fixture.mark(second);
    fixture.client(first).start_match();
    fixture.client(second).start_match();
    fixture.beat(1);
    assert_eq!(fixture.client(first).state, ClientState::Playing);
    assert_eq!(
        fixture.refusals(second, busy),
        vec![Refusal::Busy as i32],
        "one build a second"
    );
    assert_eq!(
        fixture.room(second).phase,
        net::RoomPhase::Waiting,
        "nothing was built for it"
    );
    assert!(fixture.room(second).host.is_none());
    fixture.beat(Ticks::RATE);
    fixture.client(second).start_match();
    fixture.beat(1);
    assert_eq!(
        fixture.client(second).state,
        ClientState::Playing,
        "a second later, one more"
    );
    let again = fixture.mark(first);
    fixture.client(first).leave_room();
    fixture.client(first).create_room();
    fixture.beat(Ticks::RATE);
    fixture.client(first).start_match();
    fixture.beat(1);
    assert_eq!(
        fixture.refusals(first, again),
        vec![Refusal::Busy as i32],
        "too soon after its last"
    );
    assert_eq!(fixture.client(first).state, ClientState::Room);
    fixture.beat(ServerRules::beats(fixture.rules.start_cooldown));
    fixture.client(first).start_match();
    fixture.beat(1);
    assert_eq!(
        fixture.client(first).state,
        ClientState::Playing,
        "its cooldown over"
    );
}

#[test]
fn a_flood_is_cut_off() {
    let mut fixture = RoomFixtures::new();
    let end = fixture.raw_end();
    fixture.hello(&end, "Raw");
    for packet in 0..=fixture.rules.packets_per_second {
        let pong = fixture.codec.encode_stamp(Kind::Pong, i64::from(packet));
        held(&end).send(SERVER_PEER, &pong);
    }

    fixture.beat(1);
    assert_turned_away(&mut fixture, &end, Refusal::Flood);
}

#[test]
fn a_silent_connection_times_out() {
    let mut fixture = RoomFixtures::new();
    let end = fixture.raw_end();
    fixture.beat(ServerRules::beats(fixture.rules.hello_timeout) + 1);
    assert_turned_away(&mut fixture, &end, Refusal::Timeout);
}

/// A client gone without closing its socket sends neither inputs nor pongs: once its match was
/// up, past silence_timeout its seat is a bot's and its connection closed, however long
/// load_timeout is. A player who only answers pings is still there.
#[test]
fn a_silent_player_is_given_up() {
    let rules = with(|rules| {
        rules.silence_timeout = 3.0;
        rules.load_timeout = 9.0;
    });
    let mut fixture = RoomFixtures::of(Some(rules), Some(flat_rules(None)));
    let players = fixture.room_of(2);
    fixture.client(players[0]).start_match();
    fixture.beat(1);
    let mut played = fixture.client(players[1]).play(Some(Box::new(IdleSource)));
    net::PlayedMatch::step(&mut played);
    fixture.beat(1);
    fixture.hush(players[1]);
    fixture.beat(ServerRules::beats(fixture.rules.silence_timeout));
    assert!(fixture.room(players[0]).is_bot(1), "its seat is a bot's");
    assert!(fixture.logged("went silent"));
    let roster = fixture.client(players[0]).roster.clone().unwrap();
    assert_eq!(roster.players.len(), 2);
    assert!(roster.players[1].bot, "the others are told");
    assert_eq!(
        fixture.client(players[0]).state,
        ClientState::Playing,
        "the one answering pings plays on"
    );
    fixture.beat(ServerRules::beats(fixture.rules.refusal_linger));
    assert_eq!(
        held(&fixture.end_of(players[1])).closed(),
        vec![SERVER_PEER]
    );
    assert_eq!(fixture.server.connection_count(), 1);
}

/// A client's match may take a while to load, its scene built in one frame longer than
/// silence_timeout on a loaded machine: until its first input its silence is held to
/// load_timeout instead, counted from the match's start, not from the last pong before it.
#[test]
fn a_player_loading_the_match_is_not_given_up() {
    let rules = with(|rules| {
        rules.silence_timeout = 3.0;
        rules.load_timeout = 9.0;
    });
    let mut fixture = RoomFixtures::of(Some(rules), Some(flat_rules(None)));
    let loading = ServerRules::beats(fixture.rules.load_timeout);
    let players = fixture.room_of(2);
    fixture.hush(players[1]);
    fixture.beat(ServerRules::beats(fixture.rules.silence_timeout) / 2);
    fixture.client(players[0]).start_match();
    fixture.beat(1);
    fixture.beat(loading - 1);
    let room = fixture.room(players[0]);
    assert!(
        !room.is_bot(1),
        "a whole load_timeout from the start, past silence_timeout"
    );
    assert!(
        !room.is_bot(0),
        "nor the one only answering pings while it loads"
    );

    // Loaded now: one still loading at load_timeout is let go (ADR 0118).
    fixture.load(&players[..1]);
    fixture.beat(1);
    assert!(fixture.room(players[0]).is_bot(1), "and no longer");
    assert!(fixture.logged("went silent loading its match"));
}

/// The stamp of a PING an end has been sent, or -1 when none came.
fn ping_stamp(fixture: &RoomFixtures, end: &End) -> i64 {
    let mut stamp = -1;
    for packet in held(end).receive() {
        if let Some(message) = fixture.codec.decode(&packet.bytes) {
            if message.kind == Kind::Ping {
                stamp = message.value;
            }
        }
    }

    stamp
}

/// A ping's stamp travels as a u32: once the server's count passes 2^32 the stamps wrap, and a
/// pong carrying one still answers its ping, so the server goes on pinging.
#[test]
fn ping_stamps_wrap_with_the_wire() {
    let mut fixture = RoomFixtures::new();
    fixture.server.set_pings(0xFFFF_FFFF);
    let end = fixture.raw_end();
    fixture.hello(&end, "Raw");
    let mut stamps = Vec::new();
    for _ in 0..2 {
        let mut stamp = -1;
        for _ in 0..=ServerRules::beats(fixture.rules.ping_interval) {
            fixture.beat(1);
            stamp = ping_stamp(&fixture, &end);
            if stamp >= 0 {
                break;
            }
        }

        stamps.push(stamp);
        let pong = fixture.codec.encode_stamp(Kind::Pong, stamp);
        held(&end).send(SERVER_PEER, &pong);
    }

    assert_eq!(
        stamps,
        vec![0, 1],
        "the count wraps, and the next ping comes"
    );
}

/// A ping lost on the way (or its pong) is sent again once it has been out twice ping_interval:
/// a player who answers every ping that reaches them is never silent.
#[test]
fn a_lost_ping_is_sent_again() {
    let mut fixture = RoomFixtures::new();
    let end = fixture.raw_end();
    fixture.hello(&end, "Raw");
    let create = fixture.codec.encode_bare(Kind::Create);
    held(&end).send(SERVER_PEER, &create);
    fixture.beat(1);
    let mut pings = Vec::new();
    for _ in 0..2 * ServerRules::beats(fixture.rules.silence_timeout) {
        fixture.beat(1);
        let stamp = ping_stamp(&fixture, &end);
        if stamp < 0 {
            continue;
        }

        pings.push(stamp);
        if pings.len() > 1 {
            let pong = fixture.codec.encode_stamp(Kind::Pong, stamp);
            held(&end).send(SERVER_PEER, &pong);
        }
    }

    assert!(
        pings.len() > 2,
        "pinged again after the first went unanswered"
    );
    assert!(!fixture.logged("went silent"));
    assert_eq!(
        fixture.server.room_count(),
        1,
        "the player is still in their room"
    );
}

#[test]
fn a_client_that_stops_reading_is_dropped() {
    let mut fixture = RoomFixtures::new();
    let players = fixture.room_of(2);
    let stalled = fixture.peer_of(players[1]);
    held(&fixture.server_end).stalled.insert(stalled);
    fixture.beat(1);
    assert_eq!(
        fixture.client(players[1]).state,
        ClientState::Closed,
        "its connection is closed"
    );
    assert!(fixture.logged(&format!("(peer {stalled}) stopped reading")));
    assert_eq!(
        fixture.room(players[0]).members.len(),
        1,
        "and it is out of the room"
    );
    assert_eq!(
        fixture.client(players[0]).state,
        ClientState::Room,
        "the others play on"
    );
}

#[test]
fn rooms_and_connections_are_capped() {
    let rules = with(|rules| {
        rules.max_rooms = 1;
        rules.max_connections = 2;
    });
    let mut fixture = RoomFixtures::of(Some(rules), None);
    let first = fixture.connect_client("First");
    let second = fixture.connect_client("Second");
    let mark = fixture.mark(second);
    fixture.beat(1);
    fixture.client(first).create_room();
    fixture.client(second).create_room();
    fixture.beat(1);
    assert_eq!(fixture.server.room_count(), 1);
    assert_eq!(
        fixture.refusals(second, mark),
        vec![Refusal::ServerFull as i32],
        "no room for a room"
    );
    let third = fixture.connect_client("Third");
    fixture.beat(1);
    let client = fixture.client(third);
    assert_eq!(
        client.state,
        ClientState::Closed,
        "no room for a connection"
    );
    assert_eq!(
        client.close_reason,
        Refusal::ServerFull as i32,
        "and told so"
    );
    assert_eq!(fixture.server.connection_count(), 2);
}

/// A peer past max_connections is told the server is full and let go once it has read it,
/// nothing of it kept after; past as many again waiting to be, it is let go at once, untold.
#[test]
fn a_full_server_says_so() {
    let mut fixture = RoomFixtures::of(Some(with(|rules| rules.max_connections = 1)), None);
    let first = fixture.raw_end();
    fixture.hello(&first, "Raw");
    let told = fixture.raw_end();
    let untold = fixture.raw_end();
    fixture.beat(1);
    assert_eq!(fixture.refusal(&told), Refusal::ServerFull as i64);
    assert!(held(&told).closed().is_empty(), "given time to read it");
    assert_eq!(fixture.refusal(&untold), -1);
    assert_eq!(
        held(&untold).closed(),
        vec![SERVER_PEER],
        "one too many, gone at once"
    );
    fixture.beat(ServerRules::beats(fixture.rules.refusal_linger));
    assert_eq!(held(&told).closed(), vec![SERVER_PEER], "then let go");
    let later = fixture.raw_end();
    fixture.beat(1);
    assert_eq!(
        fixture.refusal(&later),
        Refusal::ServerFull as i64,
        "nothing held for the last"
    );
    assert_eq!(fixture.server.connection_count(), 1);
}

/// A peer that opens and closes before the server looks is never a connection, and holds no place.
#[test]
fn a_peer_gone_before_it_is_seen_is_no_connection() {
    let mut fixture = RoomFixtures::new();
    let end = fixture.raw_end();
    LoopbackTransport::unlink(&held(&fixture.server_end).inner, &held(&end));
    fixture.beat(1);
    assert_eq!(fixture.server.connection_count(), 0);
}

/// A client's frames reach its own seat whatever seat they claim; frames from a client in no
/// match reach none.
#[test]
fn inputs_reach_only_their_own_seat() {
    let mut fixture = RoomFixtures::of(None, Some(flat_rules(None)));
    let players = fixture.room_of(2);
    let outsider = fixture.raw_end();
    fixture.hello(&outsider, "Raw");
    fixture.client(players[0]).start_match();
    fixture.beat(1);
    fixture.load(&players[..1]);
    let wire = fixture.codec.wire.clone();
    let sender = fixture.end_of(players[1]);
    for _ in 0..Ticks::RATE {
        let tick = fixture.room(players[0]).host.as_ref().unwrap().tick();
        let claiming = wire.encode_inputs(&[walk(0, tick)]);
        held(&sender).send(SERVER_PEER, &claiming);
        held(&outsider).send(SERVER_PEER, &claiming);
        fixture.beat(1);
    }

    let room = fixture.room(players[0]);
    assert_eq!(
        last_input(room, 1)[1],
        InputFrame::AXIS_MAX,
        "the sender's own seat walks"
    );
    assert_eq!(last_input(room, 0)[1], 0, "the seat it claimed does not");
    assert_eq!(
        fixture.server.connection_count(),
        3,
        "nobody was cut off for it"
    );
}

/// Two ends linked outside any fixture: a server's, to send by hand, and a client's.
fn bare_ends() -> (LoopbackTransport, LoopbackTransport) {
    let server_end = LoopbackTransport::new(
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
    (server_end, client_end)
}

/// The client's part (the codec's is `room_codec`): a roster naming a player it does not list or
/// holding no room's code, and a BEGIN past its seats, leave a client as it was.
#[test]
fn a_client_reads_impossible_server_packets_as_nothing() {
    let rules = Arc::new(default_rules());
    let codec = RoomCodec::new(&RoomServer::data_hash(&rules, &net()).expect("readable data"));
    let mut roster = one_player();
    roster.you = 1;
    let past_you = codec.encode_roster(&roster);
    roster.you = 0;
    roster.code = "AB1D".to_string();
    let bad_code = codec.encode_roster(&roster);
    let past_seats = codec.encode_begin(1, 8, &seated(8), "0123456789abcdef", "");
    let (mut server_end, client_end) = bare_ends();
    let wire: Arc<Mutex<dyn Transport + Send>> = Arc::new(Mutex::new(client_end));
    let mut client = RoomClient::new(wire, rules, net(), "Ada").expect("a client of readable data");
    client.poll();
    server_end.send(2, &codec.encode_bare(Kind::Welcome));
    for bytes in [past_you, bad_code, past_seats] {
        server_end.send(2, &bytes);
    }

    client.poll();
    assert_eq!(
        client.state,
        ClientState::Lobby,
        "welcomed, and nothing more"
    );
    assert!(client.roster.is_none());
}

/// The match rules' own match of so many seats, as BEGIN carries its choices.
fn seated(seats: i32) -> net::RoomChoices {
    net::RoomChoices {
        seats,
        ..net::RoomChoices::default()
    }
}

/// A BEGIN of more seats than this client's ship has is a match its data cannot play: it hangs
/// up with DATA at once, rather than leave the server waiting on its load.
#[test]
fn a_begin_past_the_ships_seats_is_hung_up_on() {
    let rules = Arc::new(default_rules());
    let codec = RoomCodec::new(&RoomServer::data_hash(&rules, &net()).expect("readable data"));
    let (mut server_end, client_end) = bare_ends();
    let wire: Arc<Mutex<dyn Transport + Send>> = Arc::new(Mutex::new(client_end));
    let mut client =
        RoomClient::new(wire, Arc::clone(&rules), net(), "Ada").expect("a client of readable data");
    client.poll();
    let max_seats = rules.ship.as_ref().unwrap().max_seats;
    server_end.send(2, &codec.encode_bare(Kind::Welcome));
    server_end.send(2, &codec.encode_roster(&one_player()));
    server_end.send(
        2,
        &codec.encode_begin(1701, 0, &seated(max_seats + 1), "0123456789abcdef", ""),
    );
    client.poll();
    assert_eq!(client.state, ClientState::Closed, "the client hangs up");
    assert_eq!(
        client.close_reason,
        Refusal::Data as i32,
        "on a match its data cannot play"
    );
    let began = client
        .take_events()
        .iter()
        .any(|event| matches!(event, net::ClientEvent::Began { .. }));
    assert!(!began, "and begins nothing");
    assert!(server_end.closed().contains(&2), "the server hears it go");
}

/// A watcher sends no input to end its loading: held to load_timeout from its match's start, it
/// is held to silence_timeout after, answering pings all the while; silent past it, it is let go.
#[test]
fn a_watcher_is_held_to_the_silence_once_loaded() {
    let rules = with(|rules| {
        rules.silence_timeout = 3.0;
        rules.load_timeout = 9.0;
    });
    let mut fixture = RoomFixtures::of(Some(rules), Some(flat_rules(None)));
    let players = fixture.room_of(2);
    fixture.client(players[1]).watch(true);
    fixture.beat(1);
    fixture.client(players[0]).start_match();
    fixture.beat(1);
    let mut played = fixture.client(players[0]).play(Some(Box::new(IdleSource)));
    net::PlayedMatch::step(&mut played);
    fixture.beat(ServerRules::beats(fixture.rules.load_timeout) * 2);
    assert!(
        !fixture.logged("went silent"),
        "a watcher answering pings stays"
    );
    assert_eq!(fixture.server.connection_count(), 2);
    fixture.hush(players[1]);
    fixture.beat(ServerRules::beats(fixture.rules.silence_timeout));
    assert!(
        fixture.logged("went silent"),
        "silent past silence_timeout, it is let go"
    );
    assert!(!fixture.logged("loading its match"));
}
