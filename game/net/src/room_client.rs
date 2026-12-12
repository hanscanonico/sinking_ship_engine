//! A player's side of a server's rooms (SH12; the Unity port's `RoomClient`), engine-free, so
//! the menu, a headless autoplayer and the tests drive the same one. It says HELLO with the
//! display name as the connection opens; then, on the caller's word, it asks the server things.

// It creates a room, joins one by its code, asks for a quick game, starts the match as its host,
// watches rather than plays, or leaves. What the server says comes back as events and in `state`
// and `roster`; `poll` reads the wire: call it every frame, a match on or not.

// As a match begins, `Began` gives its config (at the pace and with the bonuses BEGIN said, the
// server's, never this end's own) and this client's seat, and `play` the `RemoteMatch` a scene
// steps, the server's snapshots routed to it from here.

// A match the physics sinks begins only once the server's timeline has come as far as its first
// page, its header checked against BEGIN's digest and each page against its header's claim: this
// end plays the server's sinking and never bakes one (D11). One that does not check is refused.

// A timeline refused, or whose hit this end cannot draw again, is TIMELINE and the connection let
// go. A packet of another protocol version or another match's data is the server's refusal, and
// closes the client with VERSION or DATA; so is any refusal before the server's WELCOME.

// C#'s events are a queue the caller drains (`take_events`), in the order they happened.

// Part from the reference: the sim's timeline is shared as an `Arc` and grows no more once a
// match holds it, so `Began` goes out at the end of the `poll` that brought the first page, its
// place among the events kept, its config holding every page that came in that poll.

// Pages after that are still checked (a bad one refused as in C#) and kept in `timeline`, but
// reach no match: a match whose sinking outruns what came by its start sees no more of it.

use crate::match_client::MatchClient;
use crate::net_rules::NetRules;
use crate::remote_match::RemoteMatch;
use crate::room_codec::{Message, Refusal, RoomCodec};
use crate::room_roster::RoomRoster;
use crate::room_server::RoomServer;
use crate::shared_source::held;
use crate::shared_transport::SharedTransport;
use crate::wire_codec::{Kind, Mismatch};
use shoal_net::{Packet, Transport};
use sim::input_source::InputSource;
use sim::match_config::MatchConfig;
use sim::match_rules::MatchRules;
use sim::sinking::sink_timeline::SinkTimeline;
use std::sync::{Arc, Mutex};

/// What the server said, in the order it came.
#[derive(Clone)]
pub enum ClientEvent {
    /// The server took the HELLO: rooms may be created and joined.
    Welcomed,
    /// The server refused what was asked (a `Refusal`) and the client stays where it was; one
    /// that ends the connection comes as `Closed` instead.
    Refused(i32),
    /// The room changed, or was left or closed: `None` then.
    RosterChanged(Option<RoomRoster>),
    /// The room's match began: its config, and this client's seat (-1 when it only watches).
    Began { config: Arc<MatchConfig>, seat: i32 },
    /// The connection is over: a `Refusal`, or -1 when it was lost or never made.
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
    /// The room this client is in, as last sent; `None` in none.
    pub roster: Option<RoomRoster>,
    /// Why the connection is over, as `Closed` said.
    pub close_reason: i32,
    wire: Arc<Mutex<dyn Transport + Send>>,
    codec: RoomCodec,
    match_rules: Arc<MatchRules>,
    net: NetRules,
    name: String,
    server: i32,
    /// The match begun, for `play`; and the one BEGIN announced, until its timeline has come.
    config: Option<Arc<MatchConfig>>,
    awaiting: Option<MatchConfig>,
    seat: i32,
    /// The playing match's share of the wire; `None` while none is played.
    share: Option<Arc<Mutex<SharedTransport>>>,
    /// The digest BEGIN gave the match's timeline, "" for none; the timeline as far as it has
    /// come, and its sections; and whether `Began` has gone out.
    digest: String,
    timeline: Option<SinkTimeline>,
    sections: i64,
    begun: bool,
    /// Where `Began` goes among the events, the first page in, and the sections then.
    began_at: Option<(usize, i64)>,
    /// Whether this client left its room and has asked for no other since: what the room sent
    /// before the server read the leave is no longer this client's.
    left: bool,
    /// The code of the room joined, until its first roster comes; "" when none is awaited.
    joining_code: String,
    events: Vec<ClientEvent>,
}

impl RoomClient {
    /// A client over a wire (shared: the caller keeps its own clone to poll a socket) of a match
    /// rules' matches, played to the net rules (the data the server must have too), known by a
    /// display name.
    pub fn new(
        wire: Arc<Mutex<dyn Transport + Send>>,
        match_rules: Arc<MatchRules>,
        net_rules: NetRules,
        display_name: &str,
    ) -> RoomClient {
        let codec = RoomCodec::new(&RoomServer::data_hash(&match_rules, &net_rules));
        RoomClient {
            state: ClientState::Connecting,
            roster: None,
            close_reason: -1,
            wire,
            codec,
            match_rules,
            net: net_rules,
            name: display_name.to_string(),
            server: -1,
            config: None,
            awaiting: None,
            seat: -1,
            share: None,
            digest: String::new(),
            timeline: None,
            sections: 0,
            begun: false,
            began_at: None,
            left: false,
            joining_code: String::new(),
            events: Vec::new(),
        }
    }

    /// What the server said since the last call, in order (C#'s events).
    pub fn take_events(&mut self) -> Vec<ClientEvent> {
        std::mem::take(&mut self.events)
    }

    /// The match begun, as `Began` gave it; `None` before one has.
    pub fn config(&self) -> Option<&Arc<MatchConfig>> {
        self.config.as_ref()
    }

    /// The playing match's sinking as far as it has come, every page checked; `None` for none.
    pub fn timeline(&self) -> Option<&SinkTimeline> {
        self.timeline.as_ref()
    }

    pub fn create_room(&mut self) {
        self.left = false;
        self.joining_code.clear();
        let bytes = self.codec.encode_bare(Kind::Create);
        self.send(&bytes);
    }

    /// Asks for a quick game: a room with every other player asking for one, whose match starts
    /// on its own.
    pub fn quick_game(&mut self) {
        self.left = false;
        self.joining_code.clear();
        let bytes = self.codec.encode_bare(Kind::Quick);
        self.send(&bytes);
    }

    /// Joins the room a code names, however it is cased.
    pub fn join_room(&mut self, code: &str) {
        self.left = false;
        self.joining_code = RoomCodec::normalize_code(code);
        let bytes = self.codec.encode_join(code);
        self.send(&bytes);
    }

    /// Starts the room's match: the host's alone to do.
    pub fn start_match(&mut self) {
        let bytes = self.codec.encode_bare(Kind::Start);
        self.send(&bytes);
    }

    /// Watches the room's matches without a seat when on, else plays them: while the room waits.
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
        self.state = ClientState::Lobby;
        self.roster = None;
        self.events.push(ClientEvent::RosterChanged(None));
    }

    /// Ends the connection.
    pub fn hang_up(&mut self) {
        if self.server >= 0 {
            held(&self.wire).close(self.server);
        }

        self.close(-1);
    }

    /// The match `Began` announced, played with a source's frames for this client's seat (or
    /// only watched, with no seat and no source): the `RemoteMatch` to step.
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

    /// Reads what has come: the connection opening or closing, the server's answers, its pings
    /// (answered at once) and the playing match's snapshots, handed on to it.
    pub fn poll(&mut self) {
        self.read_wire();
        self.begin_now();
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
            Kind::Timeline => {
                if !self.left && self.joining_code.is_empty() {
                    self.take_timeline(&message);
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

        // A join refused is a join no longer awaited.
        self.joining_code.clear();
        if reason == Refusal::RoomClosed as i32 {
            self.share = None;
            self.state = ClientState::Lobby;
            self.roster = None;
            self.events.push(ClientEvent::RosterChanged(None));
        }

        self.events.push(ClientEvent::Refused(reason));
    }

    /// Takes up the match BEGIN announces, when it is one this client's data can play; one it
    /// cannot is refused (DATA) and the connection let go, so the server waits on no load that
    /// will never come.
    fn begin(&mut self, message: &Message) {
        let seats = message.seats;
        let ship = self.match_rules.ship.as_ref().expect("the rules' ship");
        if seats < ship.min_seats || seats > ship.max_seats {
            self.on_refused(Refusal::Data as i32);
            return;
        }

        let mut config = RoomServer::config_for(
            &self.match_rules,
            message.value,
            message.fast,
            message.bonuses,
            seats,
        );

        // No seat is a bot here: the server plays its bots (D11). Counted so, the client's match
        // has none of their shapes built ahead (ShapeWarmer) that nothing here claims.
        config.humans = seats;
        self.seat = message.seat;
        self.state = ClientState::Playing;
        self.digest.clone_from(&message.text);
        self.timeline = None;
        self.sections = 0;
        self.began_at = None;
        self.begun = self.digest.is_empty();
        self.config = None;
        self.awaiting = None;
        if self.begun {
            let config = Arc::new(config);
            self.config = Some(Arc::clone(&config));
            self.events.push(ClientEvent::Began {
                config,
                seat: self.seat,
            });
        } else {
            self.awaiting = Some(config);
        }
    }

    /// Takes a section of the match's timeline: its header, checked against BEGIN's digest, or
    /// its next page, checked against the header's claim; the match begins once the first page
    /// is in and its hit drawn again here. Anything else is refused.
    fn take_timeline(&mut self, message: &Message) {
        if self.state != ClientState::Playing || self.digest.is_empty() {
            return;
        }

        match &mut self.timeline {
            None => {
                let header = &message.bytes;
                let opened =
                    if message.value == 0 && SinkTimeline::digest_claimed(header) == self.digest {
                        SinkTimeline::opened(header)
                    } else {
                        None
                    };
                let Some(opened) = opened else {
                    self.on_refused(Refusal::Timeline as i32);
                    return;
                };
                self.timeline = Some(opened);
            }
            Some(timeline) => {
                if message.value != self.sections || !timeline.add_page(&message.bytes) {
                    self.on_refused(Refusal::Timeline as i32);
                    return;
                }
            }
        }

        self.sections += 1;
        let timeline = self.timeline.as_ref().expect("a timeline taken");
        if self.begun || (timeline.count() == 0 && timeline.total() > 0) {
            return;
        }

        let config = self
            .awaiting
            .as_mut()
            .expect("a match awaiting its sinking");
        if !config.receive_sinking(&Arc::new(timeline.clone())) {
            self.on_refused(Refusal::Timeline as i32);
            return;
        }

        self.begun = true;
        self.began_at = Some((self.events.len(), self.sections));
    }

    /// `Began`, where the first page put it, its config holding every page that has come since.
    fn begin_now(&mut self) {
        let Some((at, sections)) = self.began_at.take() else {
            return;
        };
        let mut config = self.awaiting.take().expect("a match awaiting its sinking");
        if self.sections > sections {
            let timeline = Arc::new(self.timeline.clone().expect("a timeline taken"));
            assert!(
                config.receive_sinking(&timeline),
                "a hit drawn again is drawn again from more pages"
            );
        }

        let config = Arc::new(config);
        self.config = Some(Arc::clone(&config));
        let began = ClientEvent::Began {
            config,
            seat: self.seat,
        };
        self.events.insert(at, began);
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
        self.events.push(ClientEvent::Closed(reason));
    }
}
