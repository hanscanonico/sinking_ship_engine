//! The wire between processes (the Unity port's `WebSocketTransport`): a server listening for
//! clients, or a client whose one peer is the server. Each packet is one binary message.
//! Reliable and ordered (TCP): a lost segment holds up what follows it, never a desync.

// Each connection is worked by two threads of its own, one reading and one writing, and nothing
// they hear reaches the owner until `poll`, which it calls every frame: what has opened, come
// and closed since is taken in then, in the order it happened.

// Parts from the C#: tungstenite frames the messages (two contexts, one a direction, the
// reading one's replies handed to the writer), and a client speaks TLS through rustls.

use std::collections::BTreeMap;
use std::fmt;
use std::io::{self, Read, Write};
use std::net::{IpAddr, Ipv4Addr, Shutdown, SocketAddr, TcpListener, TcpStream, ToSocketAddrs};
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicU64, AtomicUsize, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, OnceLock};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use rustls::pki_types::ServerName;
use rustls::{ClientConfig, ClientConnection, RootCertStore};
use tungstenite::protocol::frame::coding::CloseCode;
use tungstenite::protocol::frame::CloseFrame;
use tungstenite::protocol::{Role, WebSocketConfig, WebSocketContext};
use tungstenite::Message;

use crate::{Packet, Transport};

/// Who the server is to a client.
pub const SERVER_PEER: i32 = 1;

/// A client's buffers when none are given: the engine's defaults, which the Godot game keeps.
pub const DEFAULT_BUFFER_BYTES: usize = 65535;
/// A client's queue of packets out when none is given.
pub const DEFAULT_QUEUED_PACKETS: usize = 4096;
/// A client's handshake timeout when none is given.
pub const DEFAULT_HANDSHAKE_TIMEOUT: Duration = Duration::from_secs(3);

/// The longest HTTP head a handshake may send (a client's request, a server's answer).
pub const REQUEST_BYTES: usize = 8192;

/// How long a closing connection waits for what it still has to send, and its close to be heard.
pub const CLOSE_TIMEOUT: Duration = Duration::from_secs(1);

const ACCEPT_GUID: &str = "258EAFA5-E914-47DA-95CA-C5AB0DC85B11";

/// How often a listener looks for a new connection, and for being shut.
const ACCEPT_NAP: Duration = Duration::from_millis(5);

/// How much a connection reads off its socket at once.
const READ_CHUNK: usize = 16 * 1024;

/// An end's buffers and handshake: what a peer may leave unread, what may wait to go out.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Limits {
    /// Bytes heard and not yet handed out past which a peer is read no further; a message
    /// larger than this ends its connection.
    pub inbound_bytes: usize,
    /// Bytes a peer's way out may hold: a packet that would put more there is not sent.
    pub outbound_bytes: usize,
    /// Packets a peer's way out may hold.
    pub queued_packets: usize,
    /// How long a connection has to finish its handshake.
    pub handshake_timeout: Duration,
    /// Connections a server holds at once, those still shaking hands among them: one more is
    /// closed as it is accepted, no thread started for it. A client's is never reached.
    pub max_connections: usize,
}

impl Default for Limits {
    fn default() -> Limits {
        Limits {
            inbound_bytes: DEFAULT_BUFFER_BYTES,
            outbound_bytes: DEFAULT_BUFFER_BYTES,
            queued_packets: DEFAULT_QUEUED_PACKETS,
            handshake_timeout: DEFAULT_HANDSHAKE_TIMEOUT,
            max_connections: usize::MAX,
        }
    }
}

impl Limits {
    /// A server's, from its rules (the C# `Listen`): a second's packets at most unread, and a
    /// way out of twice the outbound backlog, as many packets as that holds of the smallest.
    pub fn server(
        packet_bytes: usize,
        packets_per_second: usize,
        outbound_backlog: usize,
        handshake_timeout: Duration,
        smallest_packet: usize,
        max_connections: usize,
    ) -> Limits {
        let outbound_bytes = outbound_backlog * 2;
        Limits {
            inbound_bytes: packet_bytes * packets_per_second,
            outbound_bytes,
            queued_packets: outbound_bytes / smallest_packet.max(1),
            handshake_timeout,
            max_connections,
        }
    }
}

/// Why a listen or a dial could not start.
#[derive(Debug)]
pub enum WireError {
    /// A bind address that is none.
    NotAnAddress(String),
    /// A URL that is not `ws://` or `wss://`.
    NotAWebSocketUrl(String),
    /// The port could not be had, or a thread not started.
    Io(io::Error),
}

impl fmt::Display for WireError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            WireError::NotAnAddress(address) => write!(f, "not an address: {address}"),
            WireError::NotAWebSocketUrl(url) => write!(f, "not a ws:// or wss:// address: {url}"),
            WireError::Io(error) => error.fmt(f),
        }
    }
}

impl std::error::Error for WireError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            WireError::Io(error) => Some(error),
            _ => None,
        }
    }
}

impl From<io::Error> for WireError {
    fn from(error: io::Error) -> WireError {
        WireError::Io(error)
    }
}

/// What a connection's threads heard, waiting for the next `poll`.
enum Heard {
    Opened(Arc<Link>),
    Came(Arc<Link>, Vec<u8>),
    Closed(Arc<Link>),
    /// A client's connection that could not be made: the server closed, never opened.
    Failed {
        epoch: u32,
    },
}

/// What a connection's writer is asked to do, in the order asked.
enum Out {
    Packet(Vec<u8>),
    /// Bytes the reading side answers with (a pong, a close's answer), already framed.
    Raw(Vec<u8>),
    /// A TLS session that has something of its own to send.
    Flush,
    /// The owner closes: what was queued goes, then the close, then the other end's answer.
    Hang,
    /// The reading side is done: a close with this code if none went yet, then let go.
    Finish(Option<CloseCode>),
    Stop,
}

struct Flow {
    /// Bytes heard from the peer and not yet handed out by `receive`.
    unread: usize,
    /// Set once the connection is let go, so it is told closed once.
    gone: bool,
}

/// One connection: its socket, its way out and what of its way in is unread.
struct Link {
    peer: i32,
    /// The listen or dial it came of: one from before the last `shut` is let go.
    epoch: u32,
    serial: u64,
    socket: TcpStream,
    out: Sender<Out>,
    /// Bytes and packets queued to go out and not yet gone.
    held: AtomicUsize,
    queued: AtomicUsize,
    /// Set once the owner has asked to close.
    closing: AtomicBool,
    flow: Mutex<Flow>,
    stir: Condvar,
}

impl Link {
    /// So many bytes of the way in handed out: it may be read again.
    fn read(&self, bytes: usize) {
        let mut flow = lock(&self.flow);
        flow.unread = flow.unread.saturating_sub(bytes);
        self.stir.notify_all();
    }

    /// Waits while a buffer's worth is unread; false once the connection is let go.
    fn readable(&self, inbound: usize) -> bool {
        let mut flow = lock(&self.flow);
        while flow.unread >= inbound && !flow.gone {
            flow = self.stir.wait(flow).unwrap_or_else(|e| e.into_inner());
        }
        !flow.gone
    }

    /// Waits at most so long for the connection to be let go.
    fn await_gone(&self, most: Duration) {
        let flow = lock(&self.flow);
        let _ = self
            .stir
            .wait_timeout_while(flow, most, |flow| !flow.gone)
            .map_err(|e| e.into_inner());
    }

    /// Asks the connection to close once what it has to send is gone.
    fn hang(&self) {
        if !self.closing.swap(true, Ordering::AcqRel) {
            let _ = self.out.send(Out::Hang);
        }
    }
}

/// What the owner and the connections' threads share.
struct Shared {
    heard: Sender<Heard>,
    links: Mutex<BTreeMap<u64, Arc<Link>>>,
    next_peer: AtomicI32,
    next_serial: AtomicU64,
    /// The connections a listener accepted whose threads have not ended: `max_connections`'.
    open: AtomicUsize,
}

impl Shared {
    /// A connection done with, by either end or by a fault: told closed once, its socket shut.
    fn gone(&self, link: &Arc<Link>) {
        {
            let mut flow = lock(&link.flow);
            if flow.gone {
                return;
            }
            flow.gone = true;
        }
        link.stir.notify_all();
        let _ = link.socket.shutdown(Shutdown::Both);
        let _ = link.out.send(Out::Stop);
        lock(&self.links).remove(&link.serial);
        let _ = self.heard.send(Heard::Closed(link.clone()));
    }
}

struct Listening {
    stop: Arc<AtomicBool>,
    thread: JoinHandle<()>,
}

/// A WebSocket end: `listen` for a server, `dial` for a client, `poll` every frame.
pub struct WebSocketTransport {
    shared: Arc<Shared>,
    heard: Receiver<Heard>,
    /// The peers whose connection is open, as the owner knows it.
    live: BTreeMap<i32, Arc<Link>>,
    opened: Vec<i32>,
    closed: Vec<i32>,
    inbox: Vec<Packet>,
    inbox_links: Vec<Arc<Link>>,
    listening: Option<Listening>,
    /// Counts the shuts: a connection still being made when one came is let go.
    epoch: u32,
    limits: Limits,
    port: u16,
}

impl Default for WebSocketTransport {
    fn default() -> WebSocketTransport {
        WebSocketTransport::new()
    }
}

impl WebSocketTransport {
    /// An end that neither listens nor has dialled yet.
    pub fn new() -> WebSocketTransport {
        let (heard, hear) = mpsc::channel();
        WebSocketTransport {
            shared: Arc::new(Shared {
                heard,
                links: Mutex::new(BTreeMap::new()),
                next_peer: AtomicI32::new(SERVER_PEER),
                next_serial: AtomicU64::new(0),
                open: AtomicUsize::new(0),
            }),
            heard: hear,
            live: BTreeMap::new(),
            opened: Vec::new(),
            closed: Vec::new(),
            inbox: Vec::new(),
            inbox_links: Vec::new(),
            listening: None,
            epoch: 0,
            limits: Limits::default(),
            port: 0,
        }
    }

    /// The port a server listens on: the one the system gave when it was asked for port 0.
    pub fn port(&self) -> u16 {
        self.port
    }

    /// Packets taken in by `poll` and not yet handed out by `receive`.
    pub fn pending(&self) -> usize {
        self.inbox.len()
    }

    /// Listens on a bind address and port ("" or "*" for every address, port 0 for one the
    /// system picks) for clients, each numbered from 2 in the order they connect.
    pub fn listen(
        &mut self,
        port: u16,
        bind_address: &str,
        limits: Limits,
    ) -> Result<(), WireError> {
        let address = if bind_address.is_empty() || bind_address == "*" {
            IpAddr::V4(Ipv4Addr::UNSPECIFIED)
        } else {
            bind_address
                .parse::<IpAddr>()
                .map_err(|_| WireError::NotAnAddress(bind_address.to_owned()))?
        };
        let listener = TcpListener::bind(SocketAddr::new(address, port))?;
        listener.set_nonblocking(true)?;
        let bound = listener.local_addr()?.port();
        let stop = Arc::new(AtomicBool::new(false));
        let shared = self.shared.clone();
        let (epoch, halt) = (self.epoch, stop.clone());
        let thread = thread::Builder::new()
            .name("shoal_net listen".into())
            .spawn(move || accept_all(&listener, &halt, &shared, epoch, limits))?;
        self.stop_listening();
        self.limits = limits;
        self.port = bound;
        self.listening = Some(Listening { stop, thread });
        Ok(())
    }

    /// Connects to the server at a `ws://` or `wss://` URL within the handshake timeout. A
    /// connection that cannot be made is told at a later `poll` as the server closed.
    pub fn dial(&mut self, url: &str, limits: Limits) -> Result<(), WireError> {
        let address =
            WsUrl::parse(url).ok_or_else(|| WireError::NotAWebSocketUrl(url.to_owned()))?;
        let shared = self.shared.clone();
        let epoch = self.epoch;
        thread::Builder::new()
            .name("shoal_net dial".into())
            .spawn(move || connect(&address, &shared, epoch, limits))?;
        self.limits = limits;
        Ok(())
    }

    /// Takes in what has opened, come and closed since the last `poll`, in the order it
    /// happened: what `opened`, `closed` and `receive` answer from until the next.
    pub fn poll(&mut self) {
        while let Ok(heard) = self.heard.try_recv() {
            match heard {
                Heard::Opened(link) => {
                    if link.epoch != self.epoch {
                        link.hang();
                    } else {
                        self.opened.push(link.peer);
                        self.live.insert(link.peer, link);
                    }
                }
                Heard::Came(link, bytes) => {
                    if self.is_live(&link) {
                        self.inbox.push(Packet::new(link.peer, bytes));
                        self.inbox_links.push(link);
                    } else {
                        link.read(bytes.len());
                    }
                }
                Heard::Closed(link) => {
                    if self.is_live(&link) {
                        self.live.remove(&link.peer);
                        self.closed.push(link.peer);
                    }
                }
                Heard::Failed { epoch } => {
                    if epoch == self.epoch {
                        self.closed.push(SERVER_PEER);
                    }
                }
            }
        }
    }

    /// Stops listening, or hangs up, and lets every connection go; each open one is told closed.
    pub fn shut(&mut self) {
        self.epoch = self.epoch.wrapping_add(1);
        self.stop_listening();
        for link in lock(&self.shared.links).values() {
            link.hang();
        }
        self.closed.extend(self.live.keys().copied());
        self.live.clear();
    }

    /// Lets the port go, once the listener's thread has seen it should.
    fn stop_listening(&mut self) {
        if let Some(listening) = self.listening.take() {
            listening.stop.store(true, Ordering::Release);
            let _ = listening.thread.join();
        }
    }

    /// Whether a connection is the open one of its peer (a client's peer is always the
    /// server's number, a connection from before a shut too).
    fn is_live(&self, link: &Arc<Link>) -> bool {
        self.live
            .get(&link.peer)
            .is_some_and(|live| Arc::ptr_eq(live, link))
    }
}

impl Drop for WebSocketTransport {
    fn drop(&mut self) {
        self.shut();
    }
}

impl Transport for WebSocketTransport {
    fn send(&mut self, peer: i32, bytes: &[u8]) {
        let Some(link) = self.live.get(&peer) else {
            return;
        };
        // Past the peer's own way out the packet is not sent: the server has dropped a client
        // that stopped reading by then.
        if link.held.load(Ordering::Acquire) + bytes.len() > self.limits.outbound_bytes
            || link.queued.load(Ordering::Acquire) >= self.limits.queued_packets
        {
            return;
        }
        link.held.fetch_add(bytes.len(), Ordering::AcqRel);
        link.queued.fetch_add(1, Ordering::AcqRel);
        let _ = link.out.send(Out::Packet(bytes.to_vec()));
    }

    fn receive(&mut self) -> Vec<Packet> {
        let packets = std::mem::take(&mut self.inbox);
        for (link, packet) in self.inbox_links.drain(..).zip(&packets) {
            link.read(packet.bytes.len());
        }
        packets
    }

    fn opened(&mut self) -> Vec<i32> {
        std::mem::take(&mut self.opened)
    }

    fn closed(&mut self) -> Vec<i32> {
        std::mem::take(&mut self.closed)
    }

    fn close(&mut self, peer: i32) {
        if let Some(link) = self.live.remove(&peer) {
            self.closed.push(peer);
            link.hang();
        }
    }

    fn backlog(&self, peer: i32) -> usize {
        self.live
            .get(&peer)
            .map_or(0, |link| link.held.load(Ordering::Acquire))
    }
}

/// The `Sec-WebSocket-Key` of a request that asks to become a WebSocket of version 13 (a GET,
/// its Upgrade websocket and its Connection naming upgrade), or none.
pub fn key_of(request: &str) -> Option<String> {
    let mut lines = request.split("\r\n");
    if !lines.next()?.starts_with("GET ") {
        return None;
    }
    let mut upgrade = false;
    let mut connection = false;
    let mut version = false;
    let mut key = None;
    for line in lines {
        let Some((name, value)) = line.split_once(':') else {
            continue;
        };
        let (name, value) = (name.trim(), value.trim());
        if name.eq_ignore_ascii_case("Upgrade") {
            upgrade = contains_ignoring_case(value, "websocket");
        } else if name.eq_ignore_ascii_case("Connection") {
            connection = contains_ignoring_case(value, "upgrade");
        } else if name.eq_ignore_ascii_case("Sec-WebSocket-Version") {
            version = value == "13";
        } else if name.eq_ignore_ascii_case("Sec-WebSocket-Key") {
            key = Some(value.to_owned());
        }
    }
    let key = key.filter(|key| !key.is_empty())?;
    (upgrade && connection && version).then_some(key)
}

/// The `Sec-WebSocket-Accept` a server answers a key with (RFC 6455, 4.2.2).
pub fn accept_of(key: &str) -> String {
    let mut sha = sha1_smol::Sha1::from(key);
    sha.update(ACCEPT_GUID.as_bytes());
    base64(&sha.digest().bytes())
}

fn contains_ignoring_case(text: &str, word: &str) -> bool {
    text.to_ascii_lowercase().contains(word)
}

fn base64(bytes: &[u8]) -> String {
    const LETTERS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut text = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let word = (u32::from(chunk[0]) << 16)
            | (u32::from(chunk.get(1).copied().unwrap_or(0)) << 8)
            | u32::from(chunk.get(2).copied().unwrap_or(0));
        for at in 0..4 {
            if at <= chunk.len() {
                text.push(char::from(LETTERS[(word >> (18 - 6 * at)) as usize & 63]));
            } else {
                text.push('=');
            }
        }
    }
    text
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|e| e.into_inner())
}

/// What is left of a deadline, or a timeout once it has passed.
fn left(deadline: Instant) -> io::Result<Duration> {
    let left = deadline.saturating_duration_since(Instant::now());
    if left.is_zero() {
        Err(io::Error::new(
            io::ErrorKind::TimedOut,
            "handshake timed out",
        ))
    } else {
        Ok(left)
    }
}

/// A handshake's head, up to its blank line, read a byte at a time so that nothing after it is
/// taken; none when it is longer than `REQUEST_BYTES` or the stream ends first.
fn read_head(
    deadline: Instant,
    mut read: impl FnMut(&mut [u8], Duration) -> io::Result<usize>,
) -> io::Result<Option<String>> {
    let mut head = Vec::with_capacity(256);
    while head.len() < REQUEST_BYTES {
        let mut byte = [0u8];
        if read(&mut byte, left(deadline)?)? == 0 {
            return Ok(None);
        }
        head.push(byte[0]);
        if head.ends_with(b"\r\n\r\n") {
            return Ok(Some(String::from_utf8_lossy(&head).into_owned()));
        }
    }
    Ok(None)
}

fn accept_all(
    listener: &TcpListener,
    stop: &AtomicBool,
    shared: &Arc<Shared>,
    epoch: u32,
    limits: Limits,
) {
    while !stop.load(Ordering::Acquire) {
        match listener.accept() {
            Ok((socket, _)) => {
                if shared.open.load(Ordering::Acquire) >= limits.max_connections {
                    // Past the cap: closed at once, its client's handshake failing.
                    let _ = socket.shutdown(Shutdown::Both);
                    continue;
                }
                let counted = Counted::new(shared.clone());
                let _ = thread::Builder::new()
                    .name("shoal_net peer".into())
                    .spawn(move || serve(socket, &counted.0, epoch, limits));
            }
            Err(_) => thread::sleep(ACCEPT_NAP),
        }
    }
}

/// One of a listener's open connections, counted until its thread ends (or never starts).
struct Counted(Arc<Shared>);

impl Counted {
    fn new(shared: Arc<Shared>) -> Counted {
        shared.open.fetch_add(1, Ordering::AcqRel);
        Counted(shared)
    }
}

impl Drop for Counted {
    fn drop(&mut self) {
        self.0.open.fetch_sub(1, Ordering::AcqRel);
    }
}

/// Takes a client through its handshake within the timeout, then keeps its connection; one
/// that does not finish it in time, or asks for anything but a WebSocket, is let go unopened.
fn serve(mut socket: TcpStream, shared: &Arc<Shared>, epoch: u32, limits: Limits) {
    let deadline = Instant::now() + limits.handshake_timeout;
    if shake_client(&mut socket, deadline).is_err() || socket.set_read_timeout(None).is_err() {
        return;
    }
    let peer = shared.next_peer.fetch_add(1, Ordering::AcqRel) + 1;
    keep(shared, peer, epoch, socket, None, Role::Server, limits);
}

fn shake_client(socket: &mut TcpStream, deadline: Instant) -> io::Result<()> {
    socket.set_nonblocking(false)?;
    socket.set_nodelay(true)?;
    let request = read_head(deadline, |byte, left| {
        socket.set_read_timeout(Some(left))?;
        socket.read(byte)
    })?;
    socket.set_write_timeout(Some(left(deadline)?))?;
    let Some(key) = request.as_deref().and_then(key_of) else {
        socket.write_all(
            b"HTTP/1.1 400 Bad Request\r\nConnection: close\r\nContent-Length: 0\r\n\r\n",
        )?;
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "not a WebSocket request",
        ));
    };
    let answer = format!(
        "HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Accept: {}\r\n\r\n",
        accept_of(&key)
    );
    socket.write_all(answer.as_bytes())?;
    socket.set_write_timeout(None)
}

/// A `ws://` or `wss://` URL, taken apart.
#[derive(Clone, Debug, PartialEq, Eq)]
struct WsUrl {
    secure: bool,
    /// Without an IPv6 address's brackets.
    host: String,
    port: u16,
    /// Its path and query, `/` at least.
    path: String,
    /// The host and port as written, for the `Host` header.
    authority: String,
}

impl WsUrl {
    fn parse(url: &str) -> Option<WsUrl> {
        let (scheme, rest) = url.split_once("://")?;
        let secure = match scheme.to_ascii_lowercase().as_str() {
            "ws" => false,
            "wss" => true,
            _ => return None,
        };
        let rest = rest.split('#').next().unwrap_or_default();
        let split = rest.find(['/', '?']).unwrap_or(rest.len());
        let (authority, path) = rest.split_at(split);
        let path = match path.chars().next() {
            None => "/".to_owned(),
            Some('?') => format!("/{path}"),
            Some(_) => path.to_owned(),
        };
        if authority.contains('@') || authority.chars().any(char::is_whitespace) {
            return None;
        }
        let (host, port) = if let Some(bracketed) = authority.strip_prefix('[') {
            let (host, after) = bracketed.split_once(']')?;
            host.parse::<std::net::Ipv6Addr>().ok()?;
            (host, after.strip_prefix(':'))
        } else {
            match authority.rsplit_once(':') {
                Some((host, port)) => (host, Some(port)),
                None => (authority, None),
            }
        };
        if host.is_empty() {
            return None;
        }
        let port = match port {
            Some(port) => port.parse().ok()?,
            None if secure => 443,
            None => 80,
        };
        Some(WsUrl {
            secure,
            host: host.to_owned(),
            port,
            path,
            authority: authority.to_owned(),
        })
    }
}

fn connect(url: &WsUrl, shared: &Arc<Shared>, epoch: u32, limits: Limits) {
    match open(url, limits.handshake_timeout) {
        Ok((socket, tls)) => keep(
            shared,
            SERVER_PEER,
            epoch,
            socket,
            tls,
            Role::Client,
            limits,
        ),
        Err(_) => {
            let _ = shared.heard.send(Heard::Failed { epoch });
        }
    }
}

/// A client's connection made, through TLS and the WebSocket handshake, within the timeout.
fn open(url: &WsUrl, timeout: Duration) -> io::Result<(TcpStream, Option<ClientConnection>)> {
    let deadline = Instant::now() + timeout;
    let mut socket = None;
    let mut fault = io::Error::new(io::ErrorKind::NotFound, "no address for the host");
    for address in (url.host.as_str(), url.port).to_socket_addrs()? {
        match TcpStream::connect_timeout(&address, left(deadline)?) {
            Ok(made) => {
                socket = Some(made);
                break;
            }
            Err(error) => fault = error,
        }
    }
    let mut socket = socket.ok_or(fault)?;
    socket.set_nodelay(true)?;
    let key = base64(&random_key()?);
    let request = format!(
        "GET {} HTTP/1.1\r\nHost: {}\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Key: {key}\r\nSec-WebSocket-Version: 13\r\n\r\n",
        url.path, url.authority
    );
    let mut tls = None;
    let answer = if url.secure {
        let name = ServerName::try_from(url.host.clone()).map_err(io::Error::other)?;
        let mut session = ClientConnection::new(tls_config()?, name).map_err(io::Error::other)?;
        while session.is_handshaking() {
            timeouts(&socket, deadline)?;
            session.complete_io(&mut socket)?;
        }
        timeouts(&socket, deadline)?;
        let mut stream = rustls::Stream::new(&mut session, &mut socket);
        stream.write_all(request.as_bytes())?;
        stream.flush()?;
        let answer = read_head(deadline, |byte, left| {
            socket.set_read_timeout(Some(left))?;
            rustls::Stream::new(&mut session, &mut socket).read(byte)
        })?;
        tls = Some(session);
        answer
    } else {
        timeouts(&socket, deadline)?;
        socket.write_all(request.as_bytes())?;
        read_head(deadline, |byte, left| {
            socket.set_read_timeout(Some(left))?;
            socket.read(byte)
        })?
    };
    if !answer
        .as_deref()
        .is_some_and(|answer| accepts(answer, &key))
    {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "the server refused the WebSocket",
        ));
    }
    socket.set_read_timeout(None)?;
    socket.set_write_timeout(None)?;
    Ok((socket, tls))
}

fn timeouts(socket: &TcpStream, deadline: Instant) -> io::Result<()> {
    socket.set_read_timeout(Some(left(deadline)?))?;
    socket.set_write_timeout(Some(left(deadline)?))
}

/// Whether a server's answer takes the request whose key it was.
fn accepts(answer: &str, key: &str) -> bool {
    let mut lines = answer.split("\r\n");
    let status = lines.next().unwrap_or_default();
    if !status.starts_with("HTTP/1.1 101") {
        return false;
    }
    let expected = accept_of(key);
    lines
        .filter_map(|line| line.split_once(':'))
        .any(|(name, value)| {
            name.trim().eq_ignore_ascii_case("Sec-WebSocket-Accept") && value.trim() == expected
        })
}

fn random_key() -> io::Result<[u8; 16]> {
    let mut key = [0u8; 16];
    getrandom::fill(&mut key).map_err(|_| io::Error::other("no randomness for a handshake key"))?;
    Ok(key)
}

/// A client's TLS: graviola's, checked against the system's own roots, loaded once.
fn tls_config() -> io::Result<Arc<ClientConfig>> {
    static CONFIG: OnceLock<Result<Arc<ClientConfig>, String>> = OnceLock::new();
    CONFIG
        .get_or_init(|| {
            let mut roots = RootCertStore::empty();
            roots.add_parsable_certificates(rustls_native_certs::load_native_certs().certs);
            if roots.is_empty() {
                return Err("no root certificates on this system".to_owned());
            }
            let provider = Arc::new(rustls_graviola::default_provider());
            let config = ClientConfig::builder_with_provider(provider)
                .with_safe_default_protocol_versions()
                .map_err(|error| error.to_string())?
                .with_root_certificates(roots)
                .with_no_client_auth();
            Ok(Arc::new(config))
        })
        .clone()
        .map_err(io::Error::other)
}

/// A connection made: told opened, then written to by a thread of its own and read from by
/// this one until it closes.
fn keep(
    shared: &Arc<Shared>,
    peer: i32,
    epoch: u32,
    socket: TcpStream,
    tls: Option<ClientConnection>,
    role: Role,
    limits: Limits,
) {
    let fail = || {
        if role == Role::Client {
            let _ = shared.heard.send(Heard::Failed { epoch });
        }
    };
    let (Ok(handle), Ok(reading)) = (socket.try_clone(), socket.try_clone()) else {
        return fail();
    };
    let (out, outgoing) = mpsc::channel();
    let (reader, writer): (Box<dyn Read + Send>, Box<dyn Write + Send>) = match tls {
        None => (Box::new(reading), Box::new(socket)),
        Some(session) => {
            let session = Arc::new(Mutex::new(session));
            let reader = TlsRead {
                socket: reading,
                session: session.clone(),
                wake: out.clone(),
                chunk: vec![0; READ_CHUNK],
                at: 0,
                len: 0,
            };
            (Box::new(reader), Box::new(TlsWrite { socket, session }))
        }
    };
    let link = Arc::new(Link {
        peer,
        epoch,
        serial: shared.next_serial.fetch_add(1, Ordering::AcqRel),
        socket: handle,
        out: out.clone(),
        held: AtomicUsize::new(0),
        queued: AtomicUsize::new(0),
        closing: AtomicBool::new(false),
        flow: Mutex::new(Flow {
            unread: 0,
            gone: false,
        }),
        stir: Condvar::new(),
    });
    let writing = {
        let (link, shared) = (link.clone(), shared.clone());
        thread::Builder::new()
            .name("shoal_net send".into())
            .spawn(move || send_all(&link, &shared, writer, &outgoing, role))
    };
    if writing.is_err() {
        return fail();
    }
    lock(&shared.links).insert(link.serial, link.clone());
    let _ = shared.heard.send(Heard::Opened(link.clone()));
    hear_all(&link, shared, reader, out, role, limits);
}

fn hear_all(
    link: &Arc<Link>,
    shared: &Shared,
    reader: Box<dyn Read + Send>,
    replies: Sender<Out>,
    role: Role,
    limits: Limits,
) {
    let config = WebSocketConfig::default()
        .read_buffer_size(READ_CHUNK)
        .write_buffer_size(0)
        .max_message_size(Some(limits.inbound_bytes))
        .max_frame_size(Some(limits.inbound_bytes));
    let mut context = WebSocketContext::new(role, Some(config));
    let mut side = ReadSide { reader, replies };
    while link.readable(limits.inbound_bytes) {
        match context.read(&mut side) {
            Ok(Message::Binary(bytes)) => {
                let bytes = Vec::from(bytes);
                lock(&link.flow).unread += bytes.len();
                let _ = shared.heard.send(Heard::Came(link.clone(), bytes));
            }
            Ok(Message::Close(_)) => {
                // The other end closed first: answered, as the protocol asks.
                let _ = context.flush(&mut side);
                return finish(link, shared, None);
            }
            Ok(_) => {}
            Err(tungstenite::Error::Capacity(_)) => {
                return finish(link, shared, Some(CloseCode::Size))
            }
            Err(_) => break,
        }
    }
    shared.gone(link);
}

/// The reading side done: what is queued goes out (a close with it), then the link is let go.
fn finish(link: &Arc<Link>, shared: &Shared, code: Option<CloseCode>) {
    let _ = link.out.send(Out::Finish(code));
    link.await_gone(CLOSE_TIMEOUT);
    shared.gone(link);
}

fn send_all(
    link: &Arc<Link>,
    shared: &Shared,
    writer: Box<dyn Write + Send>,
    outgoing: &Receiver<Out>,
    role: Role,
) {
    let config = WebSocketConfig::default()
        .read_buffer_size(64)
        .write_buffer_size(0);
    let mut context = WebSocketContext::new(role, Some(config));
    let mut side = WriteSide(writer);
    // Set once the close has gone from this end: the other end's answer is waited for so long.
    let mut deadline: Option<Instant> = None;
    loop {
        let next = match deadline {
            None => outgoing.recv().ok(),
            Some(deadline) => outgoing
                .recv_timeout(deadline.saturating_duration_since(Instant::now()))
                .ok(),
        };
        let Some(next) = next else { break };
        let sent = match next {
            Out::Packet(bytes) => {
                let length = bytes.len();
                let sent = deadline.is_some()
                    || context
                        .write(&mut side, Message::binary(bytes))
                        .and_then(|()| context.flush(&mut side))
                        .is_ok();
                link.held.fetch_sub(length, Ordering::AcqRel);
                link.queued.fetch_sub(1, Ordering::AcqRel);
                sent
            }
            Out::Raw(bytes) => {
                deadline.is_some()
                    || side
                        .0
                        .write_all(&bytes)
                        .and_then(|()| side.0.flush())
                        .is_ok()
            }
            Out::Flush => side.0.flush().is_ok(),
            Out::Hang => {
                if deadline.is_none() {
                    // What was sent has gone, and the close goes after it; letting the socket go
                    // before the answer could reset it under what the other end has not read.
                    let _ = context.close(&mut side, Some(close_frame(CloseCode::Normal)));
                    deadline = Some(Instant::now() + CLOSE_TIMEOUT);
                }
                true
            }
            Out::Finish(code) => {
                if let (Some(code), None) = (code, deadline) {
                    let _ = context.close(&mut side, Some(close_frame(code)));
                }
                let _ = side.0.flush();
                break;
            }
            Out::Stop => break,
        };
        if !sent {
            break;
        }
    }
    shared.gone(link);
}

fn close_frame(code: CloseCode) -> CloseFrame {
    CloseFrame {
        code,
        reason: "".into(),
    }
}

/// The reading context's stream: its replies are handed to the writer, framed.
struct ReadSide {
    reader: Box<dyn Read + Send>,
    replies: Sender<Out>,
}

impl Read for ReadSide {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        self.reader.read(buf)
    }
}

impl Write for ReadSide {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        if !buf.is_empty() {
            let _ = self.replies.send(Out::Raw(buf.to_vec()));
        }
        Ok(buf.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

/// The writing context's stream: it never reads.
struct WriteSide(Box<dyn Write + Send>);

impl Read for WriteSide {
    fn read(&mut self, _: &mut [u8]) -> io::Result<usize> {
        Ok(0)
    }
}

impl Write for WriteSide {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.0.write(buf)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.0.flush()
    }
}

/// A TLS session's way in: the socket is read without the session held, so the writer is
/// never kept waiting on what the other end has not sent.
struct TlsRead {
    socket: TcpStream,
    session: Arc<Mutex<ClientConnection>>,
    /// The writer, woken when the session has something of its own to send.
    wake: Sender<Out>,
    chunk: Vec<u8>,
    at: usize,
    len: usize,
}

impl Read for TlsRead {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        loop {
            {
                let mut session = lock(&self.session);
                match session.reader().read(buf) {
                    Err(error) if error.kind() == io::ErrorKind::WouldBlock => {}
                    done => return done,
                }
                if self.at < self.len {
                    let mut rest = &self.chunk[self.at..self.len];
                    self.at += session.read_tls(&mut rest)?;
                    session
                        .process_new_packets()
                        .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))?;
                    if session.wants_write() {
                        let _ = self.wake.send(Out::Flush);
                    }
                    continue;
                }
            }
            let read = self.socket.read(&mut self.chunk)?;
            if read == 0 {
                return Ok(0);
            }
            (self.at, self.len) = (0, read);
        }
    }
}

/// A TLS session's way out: written by the writer's thread alone.
struct TlsWrite {
    socket: TcpStream,
    session: Arc<Mutex<ClientConnection>>,
}

impl TlsWrite {
    /// What the session has to send, taken out of it.
    fn sealed(session: &mut ClientConnection) -> io::Result<Vec<u8>> {
        let mut sealed = Vec::new();
        while session.wants_write() {
            session.write_tls(&mut sealed)?;
        }
        Ok(sealed)
    }
}

impl Write for TlsWrite {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        let mut rest = buf;
        while !rest.is_empty() {
            let (taken, sealed) = {
                let mut session = lock(&self.session);
                let taken = session.writer().write(rest)?;
                (taken, TlsWrite::sealed(&mut session)?)
            };
            if taken == 0 && sealed.is_empty() {
                return Err(io::ErrorKind::WriteZero.into());
            }
            self.socket.write_all(&sealed)?;
            rest = &rest[taken..];
        }
        Ok(buf.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        let sealed = TlsWrite::sealed(&mut lock(&self.session))?;
        self.socket.write_all(&sealed)?;
        self.socket.flush()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn urls_are_taken_apart() {
        let url = WsUrl::parse("wss://ship.vantage-ledger.com/ws").unwrap();
        assert!(url.secure);
        assert_eq!(
            (url.host.as_str(), url.port, url.path.as_str()),
            ("ship.vantage-ledger.com", 443, "/ws")
        );
        let url = WsUrl::parse("ws://127.0.0.1:47923").unwrap();
        assert_eq!(
            (url.host.as_str(), url.port, url.path.as_str()),
            ("127.0.0.1", 47923, "/")
        );
        assert_eq!(url.authority, "127.0.0.1:47923");
        let url = WsUrl::parse("WS://[::1]:9?room=ABCD").unwrap();
        assert_eq!(
            (url.host.as_str(), url.port, url.path.as_str()),
            ("::1", 9, "/?room=ABCD")
        );
        for refused in [
            "http://127.0.0.1:1",
            "ws://",
            "ws://host:port",
            "ws://a@b",
            "127.0.0.1",
            "ws://[nope]",
        ] {
            assert_eq!(WsUrl::parse(refused), None, "{refused}");
        }
    }

    #[test]
    fn base64_pads_as_the_standard_does() {
        assert_eq!(base64(b""), "");
        assert_eq!(base64(b"f"), "Zg==");
        assert_eq!(base64(b"fo"), "Zm8=");
        assert_eq!(base64(b"foo"), "Zm9v");
        assert_eq!(base64(b"foobar"), "Zm9vYmFy");
    }

    #[test]
    fn an_answer_is_held_to_its_key() {
        let key = "dGhlIHNhbXBsZSBub25jZQ==";
        let answer = "HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nsec-websocket-accept: s3pPLMBiTxaQ9kYGzzhZRbK+xOo=\r\n\r\n";
        assert!(accepts(answer, key));
        assert!(!accepts(answer, "c29tZXRoaW5nIGVsc2U="));
        assert!(!accepts(&answer.replace("101", "200"), key));
    }

    #[test]
    fn server_limits_follow_the_rules() {
        let limits = Limits::server(256, 120, 65536, Duration::from_secs(3), 10, 128);
        assert_eq!(limits.max_connections, 128);
        assert_eq!(
            Limits::default().max_connections,
            usize::MAX,
            "a client's, no cap"
        );
        assert_eq!(limits.inbound_bytes, 30720);
        assert_eq!(limits.outbound_bytes, 131072);
        assert_eq!(limits.queued_packets, 13107);
    }
}
