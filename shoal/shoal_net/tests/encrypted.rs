//! A client over `wss://` on loopback: a relay ends the TLS before a server of ours, as the tunnel.

use std::io::{ErrorKind, Read, Write};
use std::net::{Ipv4Addr, TcpListener, TcpStream};
use std::path::PathBuf;
use std::sync::{Arc, Once};
use std::thread;
use std::time::{Duration, Instant};

use rustls::pki_types::pem::PemObject;
use rustls::pki_types::{CertificateDer, PrivateKeyDer};
use rustls::{ServerConfig, ServerConnection};
use shoal_net::{Limits, Transport, WebSocketTransport, SERVER_PEER};

const PATIENCE: Duration = Duration::from_secs(10);
/// Past a TLS record (16 KB), and all of them together under the 64 KB a client has on its way.
const LARGE: usize = 40_000;
/// How long the relay waits on one side before it looks at the other.
const TURN: Duration = Duration::from_millis(2);

/// For 127.0.0.1 alone, good until 2126; its key guards nothing.
fn loopback(file: &str) -> PathBuf {
    let tests = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests");
    tests.join("loopback").join(file)
}

/// The client trusts the test's certificate and no other.
fn trust_the_loopback() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| std::env::set_var("SSL_CERT_FILE", loopback("cert.pem")));
}

fn relay(client: TcpStream, server: TcpStream, config: Arc<ServerConfig>) -> std::io::Result<()> {
    let (mut client, mut server) = (client, server);
    client.set_read_timeout(Some(TURN))?;
    server.set_read_timeout(Some(TURN))?;
    let mut session = ServerConnection::new(config).map_err(std::io::Error::other)?;
    let mut bytes = [0u8; 8192];
    let waits = |kind| matches!(kind, ErrorKind::WouldBlock | ErrorKind::TimedOut);
    loop {
        let mut sealed = rustls::Stream::new(&mut session, &mut client);
        match sealed.read(&mut bytes) {
            Ok(0) => return Ok(()),
            Ok(read) => server.write_all(&bytes[..read])?,
            Err(error) if waits(error.kind()) => {}
            Err(error) => return Err(error),
        }
        match server.read(&mut bytes) {
            Ok(0) => return Ok(()),
            Ok(read) => sealed.write_all(&bytes[..read])?,
            Err(error) if waits(error.kind()) => {}
            Err(error) => return Err(error),
        }
    }
}

/// Listens on `host` before the server on `behind`; its port.
fn tunnel(host: Ipv4Addr, behind: u16) -> u16 {
    let certificate = CertificateDer::from_pem_file(loopback("cert.pem")).expect("a certificate");
    let key = PrivateKeyDer::from_pem_file(loopback("key.pem")).expect("its key");
    let config = ServerConfig::builder_with_provider(Arc::new(rustls_graviola::default_provider()))
        .with_safe_default_protocol_versions()
        .expect("TLS 1.2 and 1.3")
        .with_no_client_auth()
        .with_single_cert(vec![certificate], key)
        .expect("a certificate and its key");
    let config = Arc::new(config);
    let listener = TcpListener::bind((host, 0)).expect("a port on loopback");
    let port = listener.local_addr().expect("its address").port();
    thread::spawn(move || {
        for client in listener.incoming().flatten() {
            let server = TcpStream::connect(("127.0.0.1", behind)).expect("the server behind");
            let config = Arc::clone(&config);
            thread::spawn(move || relay(client, server, config));
        }
    });
    port
}

fn server() -> WebSocketTransport {
    let mut server = WebSocketTransport::new();
    let handshake = Duration::from_secs(3);
    let limits = Limits::server(LARGE, 120, 4 * LARGE, handshake, 2 + 8, 128);
    server
        .listen(0, "127.0.0.1", limits)
        .expect("the server listens");
    server
}

fn dialled(host: Ipv4Addr, server: &WebSocketTransport) -> WebSocketTransport {
    trust_the_loopback();
    let port = tunnel(host, server.port());
    let mut client = WebSocketTransport::new();
    client
        .dial(&format!("wss://{host}:{port}/ws"), Limits::default())
        .expect("a wss:// URL");
    client
}

fn until(what: &str, mut test: impl FnMut() -> bool) {
    let start = Instant::now();
    while !test() {
        assert!(start.elapsed() < PATIENCE, "never: {what}");
        thread::sleep(TURN);
    }
}

#[test]
fn packets_go_each_way_whole_and_in_order_under_tls() {
    let mut server = server();
    let mut client = dialled(Ipv4Addr::LOCALHOST, &server);
    let (mut peers, mut reached) = (Vec::new(), Vec::new());
    until("both ends opened", || {
        server.poll();
        client.poll();
        peers.extend(server.opened());
        reached.extend(client.opened());
        assert!(client.closed().is_empty(), "the client was refused");
        !peers.is_empty() && !reached.is_empty()
    });
    assert_eq!(reached, [SERVER_PEER]);

    let sent: Vec<Vec<u8>> = [1, 300, LARGE, 7, LARGE / 2]
        .iter()
        .map(|&long| (0..long).map(|at| (long + at * 31) as u8).collect())
        .collect();
    for bytes in &sent {
        client.send(SERVER_PEER, bytes);
        server.send(peers[0], bytes);
    }
    let (mut at_server, mut at_client) = (Vec::new(), Vec::new());
    until("every packet came", || {
        server.poll();
        client.poll();
        at_server.extend(server.receive().into_iter().map(|packet| packet.bytes));
        at_client.extend(client.receive().into_iter().map(|packet| packet.bytes));
        at_server.len() >= sent.len() && at_client.len() >= sent.len()
    });
    assert!(at_server == sent, "changed on the way to the server");
    assert!(at_client == sent, "changed on the way to the client");

    client.close(SERVER_PEER);
    let mut gone = Vec::new();
    until("the server heard it hang up", || {
        server.poll();
        client.poll();
        gone.extend(server.closed());
        !gone.is_empty()
    });
    assert_eq!(gone, peers);
}

#[test]
#[cfg_attr(target_os = "macos", ignore = "a Mac answers to 127.0.0.1 alone")]
fn a_server_whose_certificate_names_another_is_never_opened() {
    let mut server = server();
    let mut client = dialled(Ipv4Addr::new(127, 0, 0, 2), &server);
    let mut closed = Vec::new();
    until("the client was told", || {
        server.poll();
        client.poll();
        assert!(client.opened().is_empty(), "a stranger was trusted");
        closed.extend(client.closed());
        !closed.is_empty()
    });
    assert_eq!(closed, [SERVER_PEER]);
}
