//! A wire between a host and its peers, maybe hostile (Unity's `Transport`, ADR 0118).

mod limits;
#[cfg(not(target_family = "wasm"))]
mod web_socket;
#[cfg(target_family = "wasm")]
mod web_socket_page;

pub use limits::{
    Limits, WireError, DEFAULT_BUFFER_BYTES, DEFAULT_HANDSHAKE_TIMEOUT, DEFAULT_QUEUED_PACKETS,
    SERVER_PEER,
};
#[cfg(not(target_family = "wasm"))]
pub use web_socket::{accept_of, key_of, WebSocketTransport, CLOSE_TIMEOUT, REQUEST_BYTES};
#[cfg(target_family = "wasm")]
pub use web_socket_page::WebSocketTransport;

use std::sync::{Arc, Mutex, MutexGuard};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Packet {
    pub peer: i32,
    pub bytes: Vec<u8>,
}

impl Packet {
    pub fn new(peer: i32, bytes: Vec<u8>) -> Packet {
        Packet { peer, bytes }
    }
}

/// The defaults are the C# base class's: a wire to nowhere.
pub trait Transport {
    fn send(&mut self, peer: i32, bytes: &[u8]) {
        let _ = (peer, bytes);
    }

    /// Since the last call, in the order they arrived.
    fn receive(&mut self) -> Vec<Packet> {
        Vec::new()
    }

    /// Every packet arrives in order at once (one process): a client needs no lead nor delay.
    fn instant(&self) -> bool {
        false
    }

    /// Since the last call.
    fn opened(&mut self) -> Vec<i32> {
        Vec::new()
    }

    /// Since the last call, whichever end closed; one that never opened is reported too.
    fn closed(&mut self) -> Vec<i32> {
        Vec::new()
    }

    /// The peer is reported closed.
    fn close(&mut self, peer: i32) {
        let _ = peer;
    }

    /// Bytes not yet left this end: what a peer that stopped reading leaves behind.
    fn backlog(&self, peer: i32) -> usize {
        let _ = peer;
        0
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct NoWire;

impl Transport for NoWire {}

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

/// One wire several hold, as C# shares a `Transport` by reference (a server's, by each room).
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

/// One a panicking holder left is still a wire.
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
