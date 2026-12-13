//! The authority (D11; the Unity port's `MatchHost`), stepping a `MatchRunner` as offline.

use crate::net_rules::NetRules;
use crate::seat_buffer::SeatBuffer;
use crate::shared_source::held;
use crate::wire_codec::WireCodec;
use indexmap::IndexMap;
use shoal_net::Transport;
use sim::match_runner::MatchRunner;
use sim::sim_event::SimEvent;
use sim::snapshot_field::{SnapValue, Snapshot};
use std::sync::{Arc, Mutex};

pub struct MatchHost {
    pub runner: MatchRunner,
    wire: Box<dyn Transport + Send>,
    rules: NetRules,
    codec: WireCodec,
    /// In the order admitted: the order snapshots go out in.
    peers: Vec<i32>,
    /// `None` for a peer that watches.
    clients: IndexMap<i32, Option<Arc<Mutex<SeatBuffer>>>>,
    /// The events of the ticks the next snapshot repeats.
    recent: Vec<SimEvent>,
}

impl MatchHost {
    /// With no codec, the match's own (a tool may pass one for its `match_hash`).
    pub fn new(
        match_runner: MatchRunner,
        wire: Box<dyn Transport + Send>,
        net_rules: NetRules,
        codec: Option<WireCodec>,
    ) -> MatchHost {
        let codec = codec.unwrap_or_else(|| {
            WireCodec::new(&WireCodec::match_hash(&match_runner.sim.config, &net_rules))
        });
        MatchHost {
            runner: match_runner,
            wire,
            rules: net_rules,
            codec,
            peers: Vec::new(),
            clients: IndexMap::new(),
            recent: Vec::new(),
        }
    }

    /// `buffer` is the one the runner reads that seat's frames from; none to watch.
    pub fn admit(&mut self, peer: i32, buffer: Option<Arc<Mutex<SeatBuffer>>>) {
        if !self.clients.contains_key(&peer) {
            self.peers.push(peer);
        }

        self.clients.insert(peer, buffer);
    }

    /// Its seat's source plays on: a `ClientSeat` hands it to a bot (SH12).
    pub fn release(&mut self, peer: i32) {
        if self.clients.shift_remove(&peer).is_some() {
            self.peers.retain(|each| *each != peer);
        }
    }

    pub fn is_over(&self) -> bool {
        self.runner.is_over()
    }

    pub fn tick(&self) -> i32 {
        self.runner.tick()
    }

    /// Snapshots go every `snapshot_interval` ticks and on the last step, repeating recent events.
    pub fn step(&mut self) -> Vec<SimEvent> {
        for packet in self.wire.receive() {
            if let Some(Some(buffer)) = self.clients.get(&packet.peer) {
                let mut buffer = held(buffer);
                let frames = self.codec.decode_inputs(&packet.bytes, buffer.seat);
                buffer.take(&frames, self.runner.tick(), &self.rules);
                // A packet overtaken by a later one says less: its client holds the later's.
                buffer.held = buffer.held.max(self.codec.held_of(&packet.bytes));
            }
        }

        let events = self.runner.step();
        self.recent.extend(events.iter().cloned());
        if self.runner.is_over() || self.runner.tick() % self.rules.snapshot_interval == 0 {
            self.send_snapshots();
        }

        events
    }

    fn send_snapshots(&mut self) {
        let since =
            self.runner.tick() - (self.rules.input_redundancy * self.rules.snapshot_interval);
        self.recent.retain(|event| event.tick >= since);
        let events: Vec<Arc<Snapshot>> = self
            .recent
            .iter()
            .map(|event| Arc::new(event.to_dict()))
            .collect();
        let mut snapshot = Snapshot::clone(&self.runner.snapshot);
        snapshot.insert("events".into(), SnapValue::Records(Arc::new(events)));
        for peer in &self.peers {
            let bytes = match &self.clients[peer] {
                None => self.codec.encode_snapshot(&snapshot, -1, -1, 0),
                Some(buffer) => {
                    let buffer = held(buffer);
                    self.codec.encode_snapshot_from(
                        &snapshot,
                        buffer.applied,
                        buffer.heard,
                        buffer.early,
                        buffer.held,
                    )
                }
            };
            self.wire.send(*peer, &bytes);
        }
    }
}
