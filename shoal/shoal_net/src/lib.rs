//! A wire between a host and its peers (the Unity port's `Transport`, ADR 0118): packets out
//! to a peer, packets in from any, maybe late, out of order or lost; connections that open and
//! close, the other end maybe hostile. The game's lying loopback is `net::LoopbackTransport`.

#![warn(missing_docs)]

mod web_socket;

pub use web_socket::{
    accept_of, key_of, Limits, WebSocketTransport, WireError, CLOSE_TIMEOUT, DEFAULT_BUFFER_BYTES,
    DEFAULT_HANDSHAKE_TIMEOUT, DEFAULT_QUEUED_PACKETS, REQUEST_BYTES, SERVER_PEER,
};

use std::sync::{Arc, Mutex, MutexGuard};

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

/// A wire boxed as any of them: what a host holds when it does not care which.
impl<T: Transport + ?Sized> Transport for Box<T> {
    fn send(&mut self, peer: i32, bytes: &[u8]) {
        (**self).send(peer, bytes);
    }

    fn receive(&mut self) -> Vec<Packet> {
        (**self).receive()
    }

    fn instant(&self) -> bool {
        (**self).instant()
    }

    fn opened(&mut self) -> Vec<i32> {
        (**self).opened()
    }

    fn closed(&mut self) -> Vec<i32> {
        (**self).closed()
    }

    fn close(&mut self, peer: i32) {
        (**self).close(peer);
    }

    fn backlog(&self, peer: i32) -> usize {
        (**self).backlog(peer)
    }
}

/// One wire several hold, as C# shares a `Transport` by reference: a server's, read by its
/// owner and sent through by each room's match, or a test's end it watches as the host uses it.
impl<T: Transport + ?Sized> Transport for Arc<Mutex<T>> {
    fn send(&mut self, peer: i32, bytes: &[u8]) {
        held(self).send(peer, bytes);
    }

    fn receive(&mut self) -> Vec<Packet> {
        held(self).receive()
    }

    fn instant(&self) -> bool {
        held(self).instant()
    }

    fn opened(&mut self) -> Vec<i32> {
        held(self).opened()
    }

    fn closed(&mut self) -> Vec<i32> {
        held(self).closed()
    }

    fn close(&mut self, peer: i32) {
        held(self).close(peer);
    }

    fn backlog(&self, peer: i32) -> usize {
        held(self).backlog(peer)
    }
}

/// A shared wire, locked; one a panicking holder left is still a wire.
fn held<T: ?Sized>(wire: &Mutex<T>) -> MutexGuard<'_, T> {
    wire.lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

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

    /// A wire that keeps what it is sent.
    #[derive(Default)]
    struct Keeping(Vec<Packet>);

    impl Transport for Keeping {
        fn send(&mut self, peer: i32, bytes: &[u8]) {
            self.0.push(Packet::new(peer, bytes.to_vec()));
        }

        fn receive(&mut self) -> Vec<Packet> {
            std::mem::take(&mut self.0)
        }
    }

    #[test]
    fn a_shared_wire_is_one_wire() {
        let wire: Arc<Mutex<dyn Transport + Send>> = Arc::new(Mutex::new(Keeping::default()));
        let mut one: Box<dyn Transport + Send> = Box::new(Arc::clone(&wire));
        let mut other = Arc::clone(&wire);
        one.send(3, b"hi");
        assert_eq!(other.receive(), vec![Packet::new(3, b"hi".to_vec())]);
        assert!(one.receive().is_empty());
    }
}
