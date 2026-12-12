//! One end of an in-process wire that lies as `NetConditions` say (the Unity port's
//! `LoopbackTransport`): each packet it sends is lost, or comes latency ± jitter later by the
//! clock, rolled from this end's own seeded stream. Jitter can deliver packets out of order.

use crate::net_clock::NetClock;
use crate::net_conditions::NetConditions;
use indexmap::IndexMap;
use shoal_net::{Packet, Transport};
use sim::sim_math::SimMath;
use sim::sim_rng::SimRng;
use std::cmp::Ordering;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, Weak};

/// A packet on its way here: when it arrives, the order it was sent in, and itself.
#[derive(Clone, Debug)]
struct Flight {
    arrives_at: f64,
    order: i32,
    packet: Packet,
}

/// What another end reaches of this one (C# writes into the other object's fields): its
/// links, the packets on their way to it, and the connections opened and closed to it.
#[derive(Debug, Default)]
struct End {
    /// Peer id → the end it reaches by that id; weak, as two linked ends hold each other.
    links: IndexMap<i32, Weak<Mutex<End>>>,
    /// Packets on their way here, unsorted.
    in_flight: Vec<Flight>,
    queued: i32,
    opened: Vec<i32>,
    closed: Vec<i32>,
}

/// One end; a test that overrides a C# subclass's `Send` or `Backlog` wraps one.
pub struct LoopbackTransport {
    /// Who this end is to the ends it is linked to.
    pub peer: i32,
    clock: NetClock,
    conditions: NetConditions,
    rng: SimRng,
    end: Arc<Mutex<End>>,
}

fn held(end: &Mutex<End>) -> MutexGuard<'_, End> {
    end.lock().unwrap_or_else(PoisonError::into_inner)
}

impl LoopbackTransport {
    pub fn new(
        peer_id: i32,
        clock: NetClock,
        conditions: NetConditions,
        stream: SimRng,
    ) -> LoopbackTransport {
        LoopbackTransport {
            peer: peer_id,
            clock,
            conditions,
            rng: stream,
            end: Arc::new(Mutex::new(End::default())),
        }
    }

    /// Joins two ends, each reaching the other by its peer id.
    pub fn link(a: &LoopbackTransport, b: &LoopbackTransport) {
        {
            let mut here = held(&a.end);
            here.links.insert(b.peer, Arc::downgrade(&b.end));
            here.opened.push(b.peer);
        }
        let mut there = held(&b.end);
        there.links.insert(a.peer, Arc::downgrade(&a.end));
        there.opened.push(a.peer);
    }

    /// Parts two ends, each told the other has gone. What is already on its way still
    /// arrives, as a closing socket delivers what was sent before it closed.
    pub fn unlink(a: &LoopbackTransport, b: &LoopbackTransport) {
        Self::parted(a.peer, &a.end, b.peer, &b.end);
    }

    fn parted(a_peer: i32, a_end: &Mutex<End>, b_peer: i32, b_end: &Mutex<End>) {
        {
            let mut here = held(a_end);
            if !here.links.contains_key(&b_peer) {
                return;
            }

            here.links.shift_remove(&b_peer);
            here.closed.push(b_peer);
        }
        let mut there = held(b_end);
        there.links.shift_remove(&a_peer);
        there.closed.push(a_peer);
    }

    /// Sooner first, and of two as soon the one sent first: a total order, each sent once.
    fn arrives_first(a: &Flight, b: &Flight) -> Ordering {
        if a.arrives_at != b.arrives_at {
            return if a.arrives_at < b.arrives_at {
                Ordering::Less
            } else {
                Ordering::Greater
            };
        }

        a.order.cmp(&b.order)
    }
}

impl Transport for LoopbackTransport {
    fn send(&mut self, to_peer: i32, bytes: &[u8]) {
        let Some(other) = held(&self.end).links.get(&to_peer).cloned() else {
            return;
        };
        if self.conditions.loss > 0.0 && self.rng.randf() < self.conditions.loss {
            return;
        }

        let mut delay = self.conditions.latency;
        if self.conditions.jitter > 0.0 {
            delay += self
                .rng
                .randf_range(-self.conditions.jitter, self.conditions.jitter);
        }

        // C# holds the other end alive; here an end dropped hears nothing more.
        let Some(other) = other.upgrade() else {
            return;
        };
        let mut there = held(&other);
        there.queued += 1;
        let order = there.queued;
        there.in_flight.push(Flight {
            arrives_at: self.clock.now() + SimMath::max(delay, 0.0),
            order,
            packet: Packet::new(self.peer, bytes.to_vec()),
        });
    }

    fn instant(&self) -> bool {
        self.conditions.latency == 0.0
            && self.conditions.jitter == 0.0
            && self.conditions.loss == 0.0
    }

    fn opened(&mut self) -> Vec<i32> {
        std::mem::take(&mut held(&self.end).opened)
    }

    fn closed(&mut self) -> Vec<i32> {
        std::mem::take(&mut held(&self.end).closed)
    }

    fn close(&mut self, to_peer: i32) {
        let Some(other) = held(&self.end).links.get(&to_peer).cloned() else {
            return;
        };
        match other.upgrade() {
            Some(other) => Self::parted(self.peer, &self.end, to_peer, &other),
            None => Self::parted(self.peer, &self.end, to_peer, &Mutex::new(End::default())),
        }
    }

    fn receive(&mut self) -> Vec<Packet> {
        let now = self.clock.now();
        let mut end = held(&self.end);
        let (mut due, waiting): (Vec<Flight>, Vec<Flight>) = std::mem::take(&mut end.in_flight)
            .into_iter()
            .partition(|flight| flight.arrives_at <= now);
        end.in_flight = waiting;
        drop(end);
        due.sort_by(Self::arrives_first);
        due.into_iter().map(|flight| flight.packet).collect()
    }
}
