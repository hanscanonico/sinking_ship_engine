//! A wire between a host and its peers (the Unity port's `Transport`, ADR 0118): packets out
//! to a peer, packets in from any, maybe late, out of order or lost; connections that open and
//! close, the other end maybe hostile. The game's lying loopback is `net::LoopbackTransport`.

#![warn(missing_docs)]

mod web_socket;

pub use web_socket::{
    accept_of, key_of, Limits, WebSocketTransport, WireError, CLOSE_TIMEOUT, DEFAULT_BUFFER_BYTES,
    DEFAULT_HANDSHAKE_TIMEOUT, DEFAULT_QUEUED_PACKETS, REQUEST_BYTES, SERVER_PEER,
};

/// A packet that has arrived: who sent it, and its bytes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Packet {
    /// The peer it came from.
    pub peer: i32,
    /// Its payload.
    pub bytes: Vec<u8>,
}

impl Packet {
    /// A packet from a peer.
    pub fn new(peer: i32, bytes: Vec<u8>) -> Packet {
        Packet { peer, bytes }
    }
}

/// One end of a wire. The defaults are the C# base class's: a wire to nowhere, on which nothing
/// arrives, opens or closes.
pub trait Transport {
    /// Sends bytes to a peer.
    fn send(&mut self, peer: i32, bytes: &[u8]) {
        let _ = (peer, bytes);
    }

    /// Every packet that has arrived since the last call, in the order it arrived.
    fn receive(&mut self) -> Vec<Packet> {
        Vec::new()
    }

    /// Whether every packet arrives, in order, the moment it is sent, as between a host and a
    /// client in one process with nothing in between: a client then needs neither a lead nor
    /// an interpolation delay.
    fn instant(&self) -> bool {
        false
    }

    /// The peers whose connection has opened since the last call.
    fn opened(&mut self) -> Vec<i32> {
        Vec::new()
    }

    /// The peers whose connection has closed since the last call, whichever end closed it; a
    /// connection that never opened is reported closed too.
    fn closed(&mut self) -> Vec<i32> {
        Vec::new()
    }

    /// Ends the connection to a peer; it is reported closed.
    fn close(&mut self, peer: i32) {
        let _ = peer;
    }

    /// The bytes sent to a peer that have not yet left this end: what a peer that has stopped
    /// reading leaves behind.
    fn backlog(&self, peer: i32) -> usize {
        let _ = peer;
        0
    }
}

/// The C# base class itself: a wire to nowhere.
#[derive(Clone, Copy, Debug, Default)]
pub struct NoWire;

impl Transport for NoWire {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_wire_to_nowhere_hears_nothing() {
        let mut wire = NoWire;
        wire.send(1, b"hello");
        assert!(wire.receive().is_empty());
        assert!(wire.opened().is_empty());
        assert!(wire.closed().is_empty());
        assert!(!wire.instant());
        assert_eq!(wire.backlog(1), 0);
    }
}
