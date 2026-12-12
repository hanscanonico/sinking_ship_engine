//! A match served and played in one process (SH11; the Unity port's `LoopbackMatch`): a
//! `MatchHost` and one `MatchClient` joined by a `LoopbackTransport` that lies as `NetConditions`
//! say. With no lie it is the offline game: over the honest wire the view is the host's snapshot.

use crate::loopback_transport::LoopbackTransport;
use crate::match_client::MatchClient;
use crate::match_host::MatchHost;
use crate::net_clock::NetClock;
use crate::net_conditions::NetConditions;
use crate::net_rules::NetRules;
use crate::played_match::PlayedMatch;
use crate::seat_buffer::SeatBuffer;
use crate::shared_source::SharedSource;
use crate::wire_codec::WireCodec;
use sim::input_source::{IdleSource, InputSource};
use sim::match_config::MatchConfig;
use sim::match_runner::MatchRunner;
use sim::match_sim::MatchSim;
use sim::seed_streams::SeedStreams;
use sim::sim_event::SimEvent;
use sim::snapshot_field::Snapshot;
use sim::ticks::Ticks;
use std::sync::Arc;

/// Each `step` is one beat of the match's 30 Hz, the wire's clock moved on with it.
pub struct LoopbackMatch {
    pub client: MatchClient,
    pub host: MatchHost,
    pub clock: NetClock,
}

impl LoopbackMatch {
    pub const HOST_PEER: i32 = 0;
    pub const CLIENT_PEER: i32 = 1;

    /// A config's match, the client playing a seat with a source — watching when it is -1 — and
    /// the host the sources, one per seat by id (the client's `None`); from the first tick or a
    /// snapshot (`MatchJump`). Both speak a codec when given, else the match's.
    #[expect(
        clippy::too_many_arguments,
        reason = "the C# constructor's arguments, in its order"
    )]
    pub fn new(
        config: &Arc<MatchConfig>,
        net_rules: &NetRules,
        conditions: NetConditions,
        seat: i32,
        source: Option<Box<dyn InputSource>>,
        sources: Vec<Option<Box<dyn InputSource>>>,
        from: Option<&Snapshot>,
        codec: Option<WireCodec>,
    ) -> LoopbackMatch {
        let clock = NetClock::new();
        let host_end = Self::end(Self::HOST_PEER, config, conditions, &clock);
        let client_end = Self::end(Self::CLIENT_PEER, config, conditions, &clock);
        LoopbackTransport::link(&host_end, &client_end);
        let mut served: Vec<Box<dyn InputSource>> = sources
            .into_iter()
            .map(|each| each.unwrap_or_else(|| Box::new(IdleSource)))
            .collect();
        let mut buffer = None;
        if seat >= 0 {
            let (shared, door) = SharedSource::of(SeatBuffer::new(seat));
            served[seat as usize] = Box::new(door);
            buffer = Some(shared);
        }

        let sim = match from {
            Some(from) if !from.is_empty() => MatchSim::from_snapshot(from, config),
            _ => MatchSim::create(config),
        };
        let spoken =
            codec.unwrap_or_else(|| WireCodec::new(&WireCodec::match_hash(config, net_rules)));
        let mut host = MatchHost::new(
            MatchRunner::new(sim, served),
            Box::new(host_end),
            net_rules.clone(),
            Some(spoken.clone()),
        );
        host.admit(Self::CLIENT_PEER, buffer);
        let client = MatchClient::new(
            config,
            net_rules.clone(),
            Box::new(client_end),
            Self::HOST_PEER,
            seat,
            source,
            from,
            Some(spoken),
        );
        LoopbackMatch {
            client,
            host,
            clock,
        }
    }

    fn end(
        peer: i32,
        config: &MatchConfig,
        conditions: NetConditions,
        clock: &NetClock,
    ) -> LoopbackTransport {
        let stream = SeedStreams::derive(config.match_seed, &format!("wire {peer}"));
        LoopbackTransport::new(peer, clock.clone(), conditions, stream)
    }
}

impl PlayedMatch for LoopbackMatch {
    fn client(&self) -> &MatchClient {
        &self.client
    }

    fn client_mut(&mut self) -> &mut MatchClient {
        &mut self.client
    }

    /// One beat: the client samples and sends, the host takes it in and steps, the client takes
    /// in what came back. Returns the events the client's view reached.
    fn step(&mut self) -> Vec<SimEvent> {
        self.clock.advance(Ticks::SECONDS_PER_TICK);
        self.client.sample();
        self.host.step();
        self.client.step()
    }
}
