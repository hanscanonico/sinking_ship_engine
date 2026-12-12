//! HandshakeTests (from the Godot test_handshake.gd): a client's first packet is a HELLO, opened
//! with its protocol version and its match's hash (`WireCodec::match_hash`). Another version or
//! another hash is refused (the refusal names which), the connection closed after refusal_linger.

// The hash covers the match's data, its NetRules and `WireCodec::SIM_BUILD`: two builds that
// would play a match differently are told apart only as far as those say so.

use crate::room_fixtures::{default_rules, net, with, RoomFixtures, SERVER_PEER};
use net::shared_source::held;
use net::wire_codec::Kind;
use net::{
    ClientState, LoopbackTransport, NetClock, NetConditions, Refusal, RoomClient, RoomCodec,
    RoomServer, ServerRules, Transport, WireCodec,
};
use sim::bonus_kind::BonusKind;
use sim::bonus_rules::BonusRules;
use sim::seed_streams::SeedStreams;
use std::sync::{Arc, Mutex};

#[test]
fn version_mismatch_is_refused() {
    let mut fixture = RoomFixtures::new();
    let end = fixture.raw_end();
    let mut hello = fixture.codec.encode_hello("Old");
    hello[0] = (WireCodec::PROTOCOL_VERSION - 1) as u8;
    held(&end).send(SERVER_PEER, &hello);
    fixture.beat(1);
    assert_eq!(
        fixture.refusal(&end),
        Refusal::Version as i64,
        "refused, and told why"
    );
    assert!(!fixture.logged("said hello"), "never welcomed");
    fixture.beat(ServerRules::beats(fixture.rules.refusal_linger));
    assert_eq!(held(&end).closed(), vec![SERVER_PEER], "then let go");
    assert_eq!(fixture.server.connection_count(), 0);
}

#[test]
fn data_hash_mismatch_is_refused() {
    let mut fixture = RoomFixtures::new();
    let mut changed = fixture.match_rules.copy();
    changed.countdown += 1.0;
    let client = fixture.connect_with("Changed", Some(changed), None);
    let mark = fixture.mark(client);
    fixture.beat(1);
    assert_eq!(
        fixture.closings(client, mark),
        vec![Refusal::Data as i32],
        "refused for its data"
    );
    assert_eq!(fixture.client(client).state, ClientState::Closed);
    assert!(fixture.logged("turned away: DATA"));
    assert!(!fixture.logged("said hello"), "never welcomed");
    fixture.beat(ServerRules::beats(fixture.rules.refusal_linger));
    assert_eq!(fixture.server.connection_count(), 0, "and let go");
}

/// Two ends whose NetRules differ would not play a match alike: other data.
#[test]
fn net_rules_mismatch_is_refused() {
    let mut fixture = RoomFixtures::new();
    let mut changed = net().copy();
    changed.input_redundancy += 1;
    let client = fixture.connect_with("Changed", None, Some(changed));
    fixture.beat(1);
    assert_eq!(fixture.client(client).state, ClientState::Closed);
    assert_eq!(
        fixture.client(client).close_reason,
        Refusal::Data as i32,
        "refused for its net rules"
    );
    assert!(fixture.logged("turned away: DATA"));
    assert!(!fixture.logged("said hello"), "never welcomed");
}

/// The pace is the server's, told in BEGIN, so either clock may be the one played: a client whose
/// fast_clock differs is refused as other data at its HELLO rather than left to play out of step.
#[test]
fn fast_clock_mismatch_is_refused() {
    let mut fixture = RoomFixtures::new();
    let mut changed = fixture.match_rules.copy();
    changed.fast_clock += 1.0;
    let client = fixture.connect_with("Changed", Some(changed), None);
    fixture.beat(1);
    assert_eq!(fixture.client(client).state, ClientState::Closed);
    assert_eq!(
        fixture.client(client).close_reason,
        Refusal::Data as i32,
        "refused for its fast clock"
    );
    assert!(!fixture.logged("said hello"), "never welcomed");
}

/// A change to a match's bonus rules.
type Change = fn(&mut BonusRules);

/// Bonuses are the server's to say, told in BEGIN beside the pace (#314): a client whose bonus
/// rules or kinds differ is refused as other data at its HELLO, the server's bonuses on or off.
#[test]
fn bonus_rules_mismatch_is_refused() {
    let changes: [(&str, Change); 2] = [
        ("its bonus rules", |rules| rules.interval += 1.0),
        ("a bonus kind", |rules| {
            let mut kind = BonusKind::clone(&rules.kinds[0]);
            kind.radius += 0.1;
            rules.kinds[0] = Arc::new(kind);
        }),
    ];
    for bonuses in [true, false] {
        for (what, change) in changes {
            let mut fixture = RoomFixtures::of(Some(with(|rules| rules.bonuses = bonuses)), None);
            let mut changed = fixture.match_rules.copy();
            let mut bonus_rules = BonusRules::clone(changed.bonus_rules.as_ref().unwrap());
            change(&mut bonus_rules);
            changed.bonus_rules = Some(Arc::new(bonus_rules));
            let client = fixture.connect_with("Changed", Some(changed), None);
            fixture.beat(1);
            let said = format!(
                "{what}, on a server with bonuses {}",
                if bonuses { "on" } else { "off" }
            );
            assert_eq!(fixture.client(client).state, ClientState::Closed, "{said}");
            assert_eq!(
                fixture.client(client).close_reason,
                Refusal::Data as i32,
                "{said}: refused"
            );
            assert!(!fixture.logged("said hello"), "{said}: never welcomed");
        }
    }
}

/// A packet of the server's own, read by a client of another version, is the server's refusal
/// too: either end can tell.
#[test]
fn a_client_reads_another_version_as_a_refusal() {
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
    let rules = Arc::new(default_rules());
    let wire: Arc<Mutex<dyn Transport + Send>> = Arc::new(Mutex::new(client_end));
    let mut client = RoomClient::new(wire, Arc::clone(&rules), net(), "New");
    client.poll();
    let codec = RoomCodec::new(&RoomServer::data_hash(&rules, &net()));
    let mut welcome = codec.encode_bare(Kind::Welcome);
    welcome[0] = (WireCodec::PROTOCOL_VERSION + 1) as u8;
    server_end.send(2, &welcome);
    client.poll();
    assert_eq!(client.state, ClientState::Closed);
    assert_eq!(client.close_reason, Refusal::Version as i32);
}

#[test]
fn a_matching_hello_is_welcomed() {
    let mut fixture = RoomFixtures::new();
    let client = fixture.connect_client("  Ada  ");
    let mark = fixture.mark(client);
    fixture.beat(1);
    assert!(fixture.welcomed(client, mark));
    assert_eq!(fixture.client(client).state, ClientState::Lobby);
    assert!(fixture.logged("Ada (peer"), "known by the name, trimmed");
}
