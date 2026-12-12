//! The wire between processes over this machine's loopback (the Unity port's
//! `WebSocketTransportTests`): ends open, packets go whole and in order, either end closes, and
//! a hostile client is let go. Its rooms-over-the-socket case is `game/net`'s.

use std::io::{Read, Write};
use std::net::TcpStream;
use std::thread;
use std::time::{Duration, Instant};

use shoal_net::{
    accept_of, key_of, Limits, Packet, Transport, WebSocketTransport, WireError, SERVER_PEER,
};

const PATIENCE: Duration = Duration::from_secs(5);

/// `data/net/server.json`'s, the wire codec's smallest packet (2 bytes and its 8-byte hash).
fn rules(packet_bytes: usize, packets_per_second: usize, handshake_timeout: f64) -> Limits {
    Limits::server(
        packet_bytes,
        packets_per_second,
        65536,
        Duration::from_secs_f64(handshake_timeout),
        2 + 8,
        128,
    )
}

fn server_rules() -> Limits {
    rules(256, 120, 3.0)
}

fn server(limits: Limits) -> WebSocketTransport {
    let mut server = WebSocketTransport::new();
    server
        .listen(0, "127.0.0.1", limits)
        .expect("the server listens");
    assert!(server.port() > 0, "the system gave a port");
    server
}

fn client(server: &WebSocketTransport) -> WebSocketTransport {
    let mut client = WebSocketTransport::new();
    let url = format!("ws://127.0.0.1:{}/ws", server.port());
    client.dial(&url, Limits::default()).expect("a ws:// URL");
    client
}

type Ends<'a, 'b> = &'a mut [&'b mut WebSocketTransport];

/// Polls every end until a test holds, failing past `PATIENCE`.
fn until(ends: Ends<'_, '_>, what: &str, mut test: impl FnMut(Ends<'_, '_>) -> bool) {
    let start = Instant::now();
    loop {
        for end in ends.iter_mut() {
            end.poll();
        }
        if test(ends) {
            return;
        }
        assert!(start.elapsed() < PATIENCE, "never: {what}");
        thread::sleep(Duration::from_millis(2));
    }
}

/// Polls every end for so long.
fn wait(ends: Ends<'_, '_>, most: Duration) {
    let start = Instant::now();
    while start.elapsed() < most {
        for end in ends.iter_mut() {
            end.poll();
        }
        thread::sleep(Duration::from_millis(2));
    }
}

/// A server and a client open to each other, and the client's peer number on the server.
fn pair(limits: Limits) -> (WebSocketTransport, WebSocketTransport, i32) {
    let mut server = server(limits);
    let mut client = client(&server);
    let (mut opened, mut reached) = (Vec::new(), Vec::new());
    until(
        &mut [&mut server, &mut client],
        "both ends opened",
        |ends| {
            opened.extend(ends[0].opened());
            reached.extend(ends[1].opened());
            opened.len() == 1 && reached.len() == 1
        },
    );
    assert_eq!(reached, [SERVER_PEER], "a client's one peer is the server");
    assert_ne!(opened[0], SERVER_PEER);
    (server, client, opened[0])
}

/// Receives on the first end until so many packets have come.
fn gather(ends: Ends<'_, '_>, count: usize) -> Vec<Packet> {
    let mut packets = Vec::new();
    until(ends, &format!("{count} packets"), |ends| {
        packets.extend(ends[0].receive());
        packets.len() >= count
    });
    packets
}

#[test]
fn packets_go_each_way_whole_and_in_order() {
    let (mut server, mut client, peer) = pair(server_rules());
    let sent: Vec<Vec<u8>> = (0..50usize)
        .map(|index| (0..index * 7).map(|at| (index + at * 31) as u8).collect())
        .collect();
    for bytes in &sent {
        client.send(SERVER_PEER, bytes);
        server.send(peer, bytes);
    }
    let at_server = gather(&mut [&mut server, &mut client], sent.len());
    let at_client = gather(&mut [&mut client, &mut server], sent.len());
    for (index, bytes) in sent.iter().enumerate() {
        assert_eq!(
            at_server[index],
            Packet::new(peer, bytes.clone()),
            "packet {index} at the server"
        );
        assert_eq!(
            at_client[index],
            Packet::new(SERVER_PEER, bytes.clone()),
            "packet {index} at the client"
        );
    }
}

#[test]
fn servers_peers_are_numbered_in_the_order_they_connect() {
    let mut server = server(server_rules());
    let mut opened = Vec::new();
    let mut clients = Vec::new();
    for index in 0..3 {
        clients.push(client(&server));
        until(
            &mut [&mut server],
            &format!("client {index} opened"),
            |ends| {
                opened.extend(ends[0].opened());
                opened.len() == index + 1
            },
        );
    }
    assert_eq!(opened, [2, 3, 4]);
}

#[test]
fn dialing_nothing_tells_the_server_closed_never_opened() {
    let mut gone = server(server_rules());
    let port = gone.port();
    gone.shut();
    let mut client = WebSocketTransport::new();
    client
        .dial(&format!("ws://127.0.0.1:{port}"), Limits::default())
        .expect("a ws:// URL");
    let mut closed = Vec::new();
    until(&mut [&mut client], "the dial gave up", |ends| {
        closed.extend(ends[0].closed());
        !closed.is_empty()
    });
    assert_eq!(closed, [SERVER_PEER]);
    assert!(client.opened().is_empty());
}

#[test]
fn an_address_that_is_no_web_socket_is_refused_at_once() {
    let mut client = WebSocketTransport::new();
    let refused = client.dial("http://127.0.0.1:1", Limits::default());
    assert!(matches!(refused, Err(WireError::NotAWebSocketUrl(_))));
    assert!(refused.unwrap_err().to_string().contains("ws://"));
    let unbound = client.listen(0, "not an address", server_rules());
    assert!(matches!(unbound, Err(WireError::NotAnAddress(_))));
}

#[test]
fn closing_a_peer_sends_what_was_sent_first_and_tells_both_ends() {
    let (mut server, mut client, peer) = pair(server_rules());
    server.send(peer, &[1, 2, 3]);
    server.close(peer);
    assert_eq!(
        server.closed(),
        [peer],
        "closing is told at once on the end that closed"
    );
    assert_eq!(server.backlog(peer), 0, "a closed peer holds nothing");
    let (mut packets, mut closed) = (Vec::new(), Vec::new());
    until(
        &mut [&mut server, &mut client],
        "the client told closed",
        |ends| {
            packets.extend(ends[1].receive());
            closed.extend(ends[1].closed());
            !closed.is_empty()
        },
    );
    assert_eq!(
        packets,
        [Packet::new(SERVER_PEER, vec![1, 2, 3])],
        "what was sent before the close arrived"
    );
    assert_eq!(closed, [SERVER_PEER]);
    wait(&mut [&mut server, &mut client], Duration::from_millis(100));
    assert!(server.closed().is_empty(), "told once");
}

#[test]
fn a_client_hanging_up_is_told_closed_on_the_server() {
    let (mut server, mut client, peer) = pair(server_rules());
    client.close(SERVER_PEER);
    assert_eq!(client.closed(), [SERVER_PEER]);
    let mut closed = Vec::new();
    until(&mut [&mut server, &mut client], "the server told", |ends| {
        closed.extend(ends[0].closed());
        !closed.is_empty()
    });
    assert_eq!(closed, [peer]);
    server.send(peer, &[9]);
    client.send(SERVER_PEER, &[9]);
    wait(&mut [&mut server, &mut client], Duration::from_millis(100));
    assert!(
        server.receive().is_empty(),
        "nothing goes to or comes from a closed peer"
    );
    assert!(client.receive().is_empty());
}

#[test]
fn shutting_tells_every_open_peer_closed() {
    let (mut server, mut client, peer) = pair(server_rules());
    server.shut();
    assert_eq!(server.closed(), [peer]);
    let mut closed = Vec::new();
    until(&mut [&mut server, &mut client], "the client told", |ends| {
        closed.extend(ends[1].closed());
        !closed.is_empty()
    });
    let mut late = WebSocketTransport::new();
    late.dial(
        &format!("ws://127.0.0.1:{}", server.port()),
        Limits::default(),
    )
    .expect("a ws:// URL");
    let mut refused = Vec::new();
    until(&mut [&mut late], "a shut server listens no more", |ends| {
        refused.extend(ends[0].closed());
        !refused.is_empty()
    });
    server.poll();
    assert!(server.opened().is_empty());
}

#[test]
fn a_message_larger_than_the_servers_buffer_ends_its_connection() {
    let (mut server, mut client, peer) = pair(rules(16, 4, 3.0));
    client.send(SERVER_PEER, &[0; 64]);
    let packets = gather(&mut [&mut server, &mut client], 1);
    assert_eq!(packets[0].bytes.len(), 64, "a buffer's worth comes");
    client.send(SERVER_PEER, &[0; 65]);
    let mut closed = Vec::new();
    until(
        &mut [&mut server, &mut client],
        "the server let it go",
        |ends| {
            closed.extend(ends[0].closed());
            !closed.is_empty()
        },
    );
    assert_eq!(closed, [peer]);
    assert!(server.receive().is_empty());
}

#[test]
fn a_peer_is_read_no_further_while_a_buffers_worth_is_unread() {
    let (mut server, mut client, _) = pair(rules(10, 10, 3.0));
    for index in 0..25u8 {
        client.send(SERVER_PEER, &[index, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
    }
    until(
        &mut [&mut server, &mut client],
        "a buffer's worth taken in",
        |ends| ends[0].pending() >= 10,
    );
    wait(&mut [&mut server, &mut client], Duration::from_millis(200));
    let first = server.receive();
    assert_eq!(first.len(), 10, "a hundred bytes unread, then no more read");
    let mut all = first;
    until(
        &mut [&mut server, &mut client],
        "the rest, once read",
        |ends| {
            all.extend(ends[0].receive());
            all.len() >= 25
        },
    );
    for (index, packet) in all.iter().enumerate() {
        assert_eq!(
            usize::from(packet.bytes[0]),
            index,
            "nothing lost, nothing out of order"
        );
    }
}

#[test]
fn a_socket_that_never_shakes_hands_is_let_go_unopened() {
    let mut server = server(rules(256, 120, 0.2));
    let mut silent = TcpStream::connect(("127.0.0.1", server.port())).unwrap();
    silent.set_read_timeout(Some(PATIENCE)).unwrap();
    let start = Instant::now();
    let read = silent.read(&mut [0; 16]).unwrap_or(0);
    assert_eq!(read, 0, "the server hung up");
    assert!(
        start.elapsed() < PATIENCE - Duration::from_secs(1),
        "at its handshake timeout"
    );
    server.poll();
    assert!(server.opened().is_empty());
    assert!(server.closed().is_empty(), "never opened, never closed");
}

/// Ours: past `max_connections` a socket is closed as it is accepted, its client told closed,
/// never opened; one still shaking hands holds its place, and a place let go is taken again.
#[test]
fn connections_past_the_cap_are_closed_at_once() {
    let mut server = server(Limits {
        max_connections: 2,
        ..rules(256, 120, 0.5)
    });
    let mut first = client(&server);
    let mut second = client(&server);
    let mut opened = Vec::new();
    until(
        &mut [&mut server, &mut first, &mut second],
        "two opened",
        |ends| {
            opened.extend(ends[0].opened());
            opened.len() == 2
        },
    );
    let mut third = client(&server);
    until(&mut [&mut third], "the third told closed", |ends| {
        ends[0].closed() == [SERVER_PEER]
    });
    assert!(third.opened().is_empty(), "never opened");
    let mut raw = TcpStream::connect(("127.0.0.1", server.port())).unwrap();
    raw.set_read_timeout(Some(PATIENCE)).unwrap();
    let start = Instant::now();
    assert_eq!(raw.read(&mut [0; 16]).unwrap_or(0), 0, "a raw socket too");
    assert!(
        start.elapsed() < Duration::from_millis(400),
        "at once, not at its timeout"
    );
    server.poll();
    assert!(server.opened().is_empty(), "the server opened nothing more");
    first.shut();
    let mut gone = Vec::new();
    until(&mut [&mut server, &mut first], "the first gone", |ends| {
        gone.extend(ends[0].closed());
        !gone.is_empty()
    });
    assert_eq!(gone.len(), 1);
    assert!(opened.contains(&gone[0]), "one of the two");
    let mut fourth = client(&server);
    let mut reached = Vec::new();
    until(
        &mut [&mut server, &mut fourth],
        "its place taken again",
        |ends| {
            reached.extend(ends[1].opened());
            reached == [SERVER_PEER]
        },
    );
    drop(second);
}

/// Ours: a socket that never shakes hands holds its place in the cap until its timeout.
#[test]
fn a_silent_socket_holds_its_place_until_its_handshake_timeout() {
    let mut server = server(Limits {
        max_connections: 1,
        ..rules(256, 120, 0.3)
    });
    let silent = TcpStream::connect(("127.0.0.1", server.port())).unwrap();
    thread::sleep(Duration::from_millis(50));
    let mut early = client(&server);
    until(
        &mut [&mut early],
        "the dial past the cap told closed",
        |ends| ends[0].closed() == [SERVER_PEER],
    );
    // Its handshake timeout (0.3 s) over, it is let go and its place freed.
    wait(&mut [&mut server], Duration::from_millis(500));
    let mut late = Vec::new();
    let mut after = client(&server);
    until(
        &mut [&mut server, &mut after],
        "a dial once it is",
        |ends| {
            late.extend(ends[1].opened());
            late == [SERVER_PEER]
        },
    );
    drop(silent);
}

#[test]
fn a_request_for_something_else_is_answered_bad_request() {
    let mut server = server(server_rules());
    let mut asker = TcpStream::connect(("127.0.0.1", server.port())).unwrap();
    asker.set_read_timeout(Some(PATIENCE)).unwrap();
    asker
        .write_all(b"GET / HTTP/1.1\r\nHost: here\r\n\r\n")
        .unwrap();
    let mut answer = [0; 64];
    let read = asker.read(&mut answer).unwrap();
    assert!(answer[..read].starts_with(b"HTTP/1.1 400"));
    server.poll();
    assert!(server.opened().is_empty());
}

#[test]
fn a_handshakes_key_is_read_and_answered_as_the_protocol_says() {
    // RFC 6455's own example, section 1.3.
    let request = "GET /chat HTTP/1.1\r\nHost: server.example.com\r\nUpgrade: websocket\r\nConnection: keep-alive, Upgrade\r\nSec-WebSocket-Key: dGhlIHNhbXBsZSBub25jZQ==\r\nsec-websocket-version: 13\r\n\r\n";
    assert_eq!(key_of(request).as_deref(), Some("dGhlIHNhbXBsZSBub25jZQ=="));
    assert_eq!(
        accept_of("dGhlIHNhbXBsZSBub25jZQ=="),
        "s3pPLMBiTxaQ9kYGzzhZRbK+xOo="
    );
    assert_eq!(key_of(&request.replace("GET", "POST")), None);
    assert_eq!(key_of(&request.replace("version: 13", "version: 8")), None);
    assert_eq!(
        key_of(&request.replace("Upgrade: websocket", "Upgrade: h2c")),
        None
    );
}

#[test]
fn sending_to_a_peer_not_open_is_nothing() {
    let mut server = server(server_rules());
    server.send(7, &[1]);
    assert_eq!(server.backlog(7), 0);
    server.close(7);
    assert!(
        server.closed().is_empty(),
        "a peer never open is not told closed"
    );
}

/// The owner's server through its Cloudflare Tunnel, over TLS: the internet, so never in CI.
#[test]
#[ignore = "reaches wss://ship.vantage-ledger.com over the internet"]
fn the_tunnel_is_reached_over_tls() {
    let mut client = WebSocketTransport::new();
    client
        .dial("wss://ship.vantage-ledger.com/ws", Limits::default())
        .expect("a wss:// URL");
    let (mut opened, mut closed) = (Vec::new(), Vec::new());
    until(&mut [&mut client], "the tunnel answered", |ends| {
        opened.extend(ends[0].opened());
        closed.extend(ends[0].closed());
        !opened.is_empty() || !closed.is_empty()
    });
    assert_eq!(
        opened,
        [SERVER_PEER],
        "the TLS and WebSocket handshakes went through"
    );
    client.close(SERVER_PEER);
}
