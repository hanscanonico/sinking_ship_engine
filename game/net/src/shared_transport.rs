//! One user's share of a `Transport` several share (SH12; the Unity port's `SharedTransport`):
//! a room's match on the server, or the match beside its room on a client. The owner reads the
//! wire and hands in this share's packets; what the share sends goes straight out, counted.

use indexmap::IndexMap;
use shoal_net::{Packet, Transport};

/// Shared as C# shares it: the owner and the match each hold an `Arc<Mutex<SharedTransport>>`
/// (a `Transport` itself, `shoal_net`), and the wire through it is one such too.
pub struct SharedTransport {
    /// Peer id → the bytes this share has sent it.
    pub sent_bytes: IndexMap<i32, i64>,
    /// Peer id → the packets this share has sent it.
    pub sent_packets: IndexMap<i32, i32>,
    through: Box<dyn Transport + Send>,
    arrived: Vec<Packet>,
}

impl SharedTransport {
    /// A share of a wire; `through` is usually a clone of the owner's `Arc<Mutex<…>>`.
    pub fn new(through: Box<dyn Transport + Send>) -> SharedTransport {
        SharedTransport {
            sent_bytes: IndexMap::new(),
            sent_packets: IndexMap::new(),
            through,
            arrived: Vec::new(),
        }
    }

    /// Hands this share a packet, as if it had come to it alone.
    pub fn deliver(&mut self, packet: Packet) {
        self.arrived.push(packet);
    }
}

impl Transport for SharedTransport {
    fn send(&mut self, peer: i32, bytes: &[u8]) {
        *self.sent_bytes.entry(peer).or_insert(0) += bytes.len() as i64;
        *self.sent_packets.entry(peer).or_insert(0) += 1;
        self.through.send(peer, bytes);
    }

    fn receive(&mut self) -> Vec<Packet> {
        std::mem::take(&mut self.arrived)
    }

    fn instant(&self) -> bool {
        self.through.instant()
    }
}

#[cfg(test)]
mod tests {
    use super::SharedTransport;
    use crate::{LoopbackTransport, NetClock, NetConditions};
    use shoal_net::{Packet, Transport};
    use sim::seed_streams::SeedStreams;
    use std::sync::{Arc, Mutex};

    #[test]
    fn a_share_counts_what_it_sends_and_hears_what_it_is_handed() {
        let clock = NetClock::new();
        let honest = NetConditions::default();
        let server =
            LoopbackTransport::new(0, clock.clone(), honest, SeedStreams::derive_seat(1, 0));
        let mut client = LoopbackTransport::new(5, clock, honest, SeedStreams::derive_seat(1, 5));
        LoopbackTransport::link(&server, &client);
        let wire = Arc::new(Mutex::new(server));
        let mut share = SharedTransport::new(Box::new(Arc::clone(&wire)));
        assert!(share.instant(), "as instant as the wire it shares");
        share.send(5, b"abc");
        share.send(5, b"de");
        assert_eq!(share.sent_bytes.get(&5), Some(&5));
        assert_eq!(share.sent_packets.get(&5), Some(&2));
        assert_eq!(client.receive().len(), 2, "straight out through the wire");
        client.send(0, b"hi");
        assert!(
            share.receive().is_empty(),
            "the owner reads the wire, not the share"
        );
        let arrived = wire.lock().unwrap().receive();
        assert_eq!(arrived, vec![Packet::new(5, b"hi".to_vec())]);
        share.deliver(arrived[0].clone());
        assert_eq!(share.receive(), arrived, "handed in by the owner");
    }
}
