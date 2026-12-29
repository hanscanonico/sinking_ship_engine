use std::time::Duration;
use std::{fmt, io};

/// Who the server is to a client.
pub const SERVER_PEER: i32 = 1;

/// The Godot engine's default, which the game keeps.
pub const DEFAULT_BUFFER_BYTES: usize = 65535;
pub const DEFAULT_QUEUED_PACKETS: usize = 4096;
pub const DEFAULT_HANDSHAKE_TIMEOUT: Duration = Duration::from_secs(3);

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Limits {
    /// Unread bytes past which a peer is read no further; a larger message ends its connection.
    pub inbound_bytes: usize,
    /// A packet that would put more in a peer's way out is not sent.
    pub outbound_bytes: usize,
    pub queued_packets: usize,
    pub handshake_timeout: Duration,
    /// Those still shaking hands count; one more is closed as accepted, no thread started.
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
    /// As the C# `Listen`: a second's packets unread at most, a way out of twice the backlog.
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

#[derive(Debug)]
pub enum WireError {
    NotAnAddress(String),
    NotAWebSocketUrl(String),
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
