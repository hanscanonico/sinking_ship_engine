//! A player's side of a server's rooms (SH12; the Unity port's `RoomClient`), engine-free.

use crate::match_client::MatchClient;
use crate::net_rules::NetRules;
use crate::remote_match::RemoteMatch;
use crate::room::{default_bake, Bake, Baking};
use crate::room_choices::RoomChoices;
use crate::room_codec::{Message, Refusal, RoomCodec};
use crate::room_roster::RoomRoster;
use crate::room_server::RoomServer;
use crate::shared_source::held;
use crate::shared_transport::SharedTransport;
use crate::wire_codec::{Kind, Mismatch, WireCodec};
use shoal_net::{Packet, Transport};
use sim::input_source::InputSource;
use sim::match_choices::MatchChoices;
use sim::match_config::MatchConfig;
use sim::match_rules::MatchRules;
use std::sync::{Arc, Mutex};

#[derive(Clone)]
pub enum ClientEvent {
    Welcomed,
    /// A `Refusal` that keeps the connection; one that ends it comes as `Closed`.
    Refused(i32),
    RosterChanged(Option<RoomRoster>),
    /// `seat` is -1 when this client only watches.
    Began {
        config: Arc<MatchConfig>,
        seat: i32,
    },
    /// A `Refusal`, or -1 when the connection was lost or never made.
    Closed(i32),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClientState {
    Connecting,
    Lobby,
    Room,
    Playing,
    Closed,
}

pub struct RoomClient {
    pub state: ClientState,
    pub roster: Option<RoomRoster>,
    pub close_reason: i32,
    wire: Arc<Mutex<dyn Transport + Send>>,
    codec: RoomCodec,
    match_rules: Arc<MatchRules>,
    net: NetRules,
    name: String,
    server: i32,
    /// Sinking bake steps a `poll`: `WHOLE_BAKE` for tests and headless players; a scene spreads.
    pub bake_per_poll: i64,
    config: Option<Arc<MatchConfig>>,
    awaiting: Option<MatchConfig>,
    threaded: Option<Baking>,
    on_thread: bool,
    bake: Bake,
    seat: i32,
    share: Option<Arc<Mutex<SharedTransport>>>,
    /// The digest BEGIN gave the match's timeline, "" for none.
    digest: String,
    /// What the room sent before the server read the leave is no longer this client's.
    left: bool,
    /// The code of the room joined, until its first roster comes; "" when none is awaited.
    joining_code: String,
    /// Each ship and scenario read once, for every match's config.
    over: MatchChoices,
    played: RoomChoices,
    events: Vec<ClientEvent>,
}

impl RoomClient {
    /// More bake steps than any sinking takes (`MatchConfig::sinking` bakes as many).
    pub const WHOLE_BAKE: i64 = 1 << 62;

    /// The wire is shared: the caller keeps its own clone to poll a socket.
    pub fn new(
        wire: Arc<Mutex<dyn Transport + Send>>,
        match_rules: Arc<MatchRules>,
        net_rules: NetRules,
        display_name: &str,
    ) -> Result<RoomClient, String> {
        let codec = RoomCodec::new(&RoomServer::data_hash(&match_rules, &net_rules)?);
        Ok(RoomClient {
            state: ClientState::Connecting,
            roster: None,
            close_reason: -1,
            bake_per_poll: Self::WHOLE_BAKE,
            wire,
            codec,
            match_rules,
            net: net_rules,
            name: display_name.to_string(),
            server: -1,
            config: None,
            awaiting: None,
            threaded: None,
            on_thread: false,
            bake: default_bake(),
            seat: -1,
            share: None,
            digest: String::new(),
            left: false,
            joining_code: String::new(),
            over: MatchChoices::new(),
            played: RoomChoices::default(),
            events: Vec::new(),
        })
    }

    /// C#'s events: a queue the caller drains, in the order they happened.
    pub fn take_events(&mut self) -> Vec<ClientEvent> {
        std::mem::take(&mut self.events)
    }

    pub fn config(&self) -> Option<&Arc<MatchConfig>> {
        self.config.as_ref()
    }

    /// Holds the time of day every member draws the match in.
    pub fn played(&self) -> &RoomChoices {
        &self.played
    }

    /// `None` while the sinking bakes on a thread (see `is_baking`).
    pub fn baking(&self) -> Option<&MatchConfig> {
        self.awaiting.as_ref()
    }

    pub fn is_baking(&self) -> bool {
        self.awaiting.is_some() || self.threaded.is_some()
    }

    pub fn bake_on_thread(&mut self, on: bool) {
        self.on_thread = on;
    }

    /// A test's, to make a bake on its thread panic.
    pub fn bake_by(&mut self, bake: Bake) {
        self.bake = bake;
    }

    pub fn create_room(&mut self) {
        self.left = false;
        self.joining_code.clear();
        let bytes = self.codec.encode_bare(Kind::Create);
        self.send(&bytes);
    }

    pub fn quick_game(&mut self) {
        self.left = false;
        self.joining_code.clear();
        let bytes = self.codec.encode_bare(Kind::Quick);
        self.send(&bytes);
    }

    pub fn join_room(&mut self, code: &str) {
        self.left = false;
        self.joining_code = RoomCodec::normalize_code(code);
        let bytes = self.codec.encode_join(code);
        self.send(&bytes);
    }

    /// The host's alone.
    pub fn start_match(&mut self) {
        let bytes = self.codec.encode_bare(Kind::Start);
        self.send(&bytes);
    }

    /// The host's alone, in a private room that waits; `time_of_day` is a `TIMES` code.
    pub fn choose(&mut self, choices: &MatchChoices, time_of_day: &str) {
        let asked = RoomChoices {
            time: time_of_day.to_string(),
            ..RoomChoices::of(choices)
        };
        let bytes = self.codec.encode_choices(&asked);
        self.send(&bytes);
    }

    /// Only while the room waits.
    pub fn watch(&mut self, on: bool) {
        let bytes = self.codec.encode_watch(on);
        self.send(&bytes);
    }

    pub fn leave_room(&mut self) {
        if self.state != ClientState::Room && self.state != ClientState::Playing {
            return;
        }

        let bytes = self.codec.encode_bare(Kind::Leave);
        self.send(&bytes);
        self.left = true;
        self.joining_code.clear();
        self.share = None;
        self.awaiting = None;
        self.threaded = None;
        self.state = ClientState::Lobby;
        self.roster = None;
        self.events.push(ClientEvent::RosterChanged(None));
    }

    pub fn hang_up(&mut self) {
        if self.server >= 0 {
            held(&self.wire).close(self.server);
        }

        self.close(-1);
    }

    /// No source when only watching.
    pub fn play(&mut self, source: Option<Box<dyn InputSource>>) -> RemoteMatch {
        let config = self.config.clone().expect("a match begun to play");
        let through: Box<dyn Transport + Send> = Box::new(Arc::clone(&self.wire));
        let share = Arc::new(Mutex::new(SharedTransport::new(through)));
        self.share = Some(Arc::clone(&share));
        RemoteMatch::new(MatchClient::new(
            &config,
            self.net.clone(),
            Box::new(share),
            self.server,
            self.seat,
            source,
            None,
            Some(self.codec.wire.clone()),
        ))
    }

    /// Call it every frame, a match on or not.
    pub fn poll(&mut self) {
        let baking = self.awaiting.is_some();
        self.read_wire();
        if baking {
            self.bake(self.bake_per_poll);
        }
        if self.threaded.as_ref().is_some_and(Baking::is_done) {
            let mut baking = self.threaded.take().expect("a bake on its thread");
            if baking.wait() {
                self.baked(baking.config);
            } else {
                self.on_refused(Refusal::Timeline as i32);
            }
        }
    }

    fn read_wire(&mut self) {
        if self.state == ClientState::Closed {
            return;
        }

        let opened = held(&self.wire).opened();
        for peer in opened {
            if self.server < 0 {
                self.server = peer;
                let hello = self.codec.encode_hello(&self.name);
                self.send(&hello);
            }
        }

        let closed = held(&self.wire).closed();
        if closed
            .iter()
            .any(|peer| *peer == self.server || self.server < 0)
        {
            self.close(-1);
            return;
        }

        let packets = held(&self.wire).receive();
        for packet in packets {
            if packet.peer != self.server {
                continue;
            }

            match self.codec.wire.mismatch_of(&packet.bytes) {
                Mismatch::Version => self.on_refused(Refusal::Version as i32),
                Mismatch::Data => self.on_refused(Refusal::Data as i32),
                Mismatch::None => self.read(packet),
                Mismatch::Malformed => {}
            }

            if self.state == ClientState::Closed {
                return;
            }
        }
    }

    fn read(&mut self, packet: Packet) {
        let Some(message) = self.codec.decode(&packet.bytes) else {
            return;
        };
        match message.kind {
            Kind::Welcome => {
                self.state = ClientState::Lobby;
                self.events.push(ClientEvent::Welcomed);
            }
            Kind::Refused => self.on_refused(message.value as i32),
            Kind::Roster => {
                let roster = message.roster.expect("a ROSTER's roster");
                if self.left || (!self.joining_code.is_empty() && roster.code != self.joining_code)
                {
                    return;
                }

                self.joining_code.clear();
                if !roster.playing {
                    self.share = None;
                    self.state = ClientState::Room;
                } else if self.state != ClientState::Playing {
                    self.state = ClientState::Room;
                }

                self.roster = Some(roster.clone());
                self.events.push(ClientEvent::RosterChanged(Some(roster)));
            }
            Kind::Begin => {
                if self.roster.is_some() && !self.left && self.joining_code.is_empty() {
                    self.begin(&message);
                }
            }
            Kind::Snapshot => {
                if let Some(share) = &self.share {
                    held(share).deliver(packet);
                }
            }
            Kind::Ping => {
                let pong = self.codec.encode_stamp(Kind::Pong, message.value);
                self.send(&pong);
            }
            _ => {}
        }
    }

    fn on_refused(&mut self, reason: i32) {
        if RoomCodec::ends_connection(i64::from(reason)) || self.state == ClientState::Connecting {
            held(&self.wire).close(self.server);
            self.close(reason);
            return;
        }

        self.joining_code.clear();
        if reason == Refusal::RoomClosed as i32 {
            self.share = None;
            self.state = ClientState::Lobby;
            self.roster = None;
            self.events.push(ClientEvent::RosterChanged(None));
        }

        self.events.push(ClientEvent::Refused(reason));
    }

    /// A match this data cannot play is refused (DATA), so the server waits on no load.
    fn begin(&mut self, message: &Message) {
        let choices = message.choices.clone().unwrap_or_default();
        let made = choices.config(&self.match_rules, &self.over, message.value);
        let Ok(made) = made else {
            self.on_refused(Refusal::Data as i32);
            return;
        };
        made.keep_data_hash();
        let hash = WireCodec::match_hash(&made, &self.net);
        if !hash.starts_with(&message.hash) || message.hash.len() != 2 * WireCodec::HASH_BYTES {
            self.on_refused(Refusal::Data as i32);
            return;
        }

        let Ok(mut config) = Arc::try_unwrap(made) else {
            self.on_refused(Refusal::Data as i32);
            return;
        };
        let seats = config.seats;

        // The server plays the bots (D11): no shapes built ahead for them here (ShapeWarmer).
        config.humans = seats;
        self.seat = message.seat;
        self.state = ClientState::Playing;
        self.digest.clone_from(&message.text);
        self.played = choices;
        self.config = None;
        if self.on_thread {
            let config = Arc::new(config);
            match Baking::begin("client", &config, &self.bake, false) {
                Ok(baking) => {
                    self.threaded = Some(baking);
                    return;
                }
                Err(_) => {
                    self.awaiting = Arc::try_unwrap(config).ok();
                }
            }
        } else {
            self.awaiting = Some(config);
        }
        self.bake(self.bake_per_poll);
    }

    /// Unlike C#, which plays the server's timeline, this end bakes her sinking (ADR 0118).
    fn bake(&mut self, steps: i64) {
        let Some(config) = self.awaiting.as_ref() else {
            return;
        };
        if !config.bake_some(steps) {
            return;
        }

        let config = Arc::new(self.awaiting.take().expect("a match baking"));
        self.baked(config);
    }

    fn baked(&mut self, config: Arc<MatchConfig>) {
        let baked = config
            .schedule()
            .timeline()
            .map(|timeline| timeline.digest())
            .unwrap_or_default();
        if baked != self.digest {
            self.on_refused(Refusal::Timeline as i32);
            return;
        }

        self.config = Some(Arc::clone(&config));
        self.events.push(ClientEvent::Began {
            config,
            seat: self.seat,
        });
    }

    fn send(&mut self, bytes: &[u8]) {
        if self.server >= 0 && self.state != ClientState::Closed {
            held(&self.wire).send(self.server, bytes);
        }
    }

    fn close(&mut self, reason: i32) {
        if self.state == ClientState::Closed {
            return;
        }

        self.state = ClientState::Closed;
        self.close_reason = reason;
        self.share = None;
        self.awaiting = None;
        self.threaded = None;
        self.events.push(ClientEvent::Closed(reason));
    }
}
