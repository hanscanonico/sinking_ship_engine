//! A player's side of a server's rooms (SH12; the Unity port's `RoomClient`), engine-free, so
//! the menu, a headless autoplayer and the tests drive the same one. It says HELLO with the
//! display name as the connection opens; then, on the caller's word, it asks the server things.

// It creates a room, joins one by its code, asks for a quick game, starts the match as its host,
// watches rather than plays, or leaves. What the server says comes back as events and in `state`
// and `roster`; `poll` reads the wire: call it every frame, a match on or not.

// As a match begins, `Began` gives its config (of the choices BEGIN carried, made as the offline
// menu makes them and held to BEGIN's match hash) and this client's seat, and `play` the
// `RemoteMatch` a scene steps, the server's snapshots routed to it from here.

// Part from the reference (ADR 0118): a match the physics sinks begins once this end has baked
// her sinking itself, as the offline game does, and its timeline's digest is BEGIN's. C# plays
// the server's timeline, sent a page at a time; here none is sent.

// The bake runs `bake_per_poll` steps a `poll` (all by default, `Began` in BEGIN's place), or
// with `bake_on_thread` on a thread of its own (`room::Baking`), `poll` only looking in. Another
// digest is TIMELINE, as is a bake that panicked: the match refused, the game none the worse.

// A packet of another protocol version or another match's data is the server's refusal, and
// closes the client with VERSION or DATA; so is any refusal before the server's WELCOME.

// C#'s events are a queue the caller drains (`take_events`), in the order they happened.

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
    /// The bake steps each `poll` runs of the sinking of a match BEGIN announced (its BEGIN's
    /// as many): `WHOLE_BAKE` by default, a test's or a headless player's; a scene spreads them.
    pub bake_per_poll: i64,
    /// The match begun, for `play`; and the one BEGIN announced, while its sinking bakes here,
    /// or on a thread of its own (`threaded`).
    config: Option<Arc<MatchConfig>>,
    awaiting: Option<MatchConfig>,
    threaded: Option<Baking>,
    on_thread: bool,
    bake: Bake,
    seat: i32,
    /// The playing match's share of the wire; `None` while none is played.
    share: Option<Arc<Mutex<SharedTransport>>>,
    /// The digest BEGIN gave the match's timeline, "" for none.
    digest: String,
    /// Whether this client left its room and has asked for no other since: what the room sent
    /// before the server read the leave is no longer this client's.
    left: bool,
    /// The code of the room joined, until its first roster comes; "" when none is awaited.
    joining_code: String,
    /// What every match's config is made over: each ship and scenario read once.
    over: MatchChoices,
    /// The choices BEGIN last carried.
    played: RoomChoices,
    events: Vec<ClientEvent>,
}

impl RoomClient {
    /// More bake steps than any sinking takes (`MatchConfig::sinking` bakes as many).
    pub const WHOLE_BAKE: i64 = 1 << 62;

    /// A client over a wire (shared: the caller keeps its own clone to poll a socket) of a match
    /// rules' matches, played to the net rules (the data the server must have too), known by a
    /// display name. Why not, where its data does not read (`RoomServer::data_hash`).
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

    /// What the server said since the last call, in order (C#'s events).
    pub fn take_events(&mut self) -> Vec<ClientEvent> {
        std::mem::take(&mut self.events)
    }

    /// The match begun, as `Began` gave it; `None` before one has.
    pub fn config(&self) -> Option<&Arc<MatchConfig>> {
        self.config.as_ref()
    }

    /// The choices of the match BEGIN last announced: among them the time of day every member
    /// draws it in. A room's own before any.
    pub fn played(&self) -> &RoomChoices {
        &self.played
    }

    /// The match BEGIN announced while its sinking bakes `bake_per_poll` steps a poll, for a
    /// scene to show how far (`MatchConfig::bake_steps`); `None` when none is baking so, and
    /// while one bakes on a thread, whose rule that thread holds (`is_baking`).
    pub fn baking(&self) -> Option<&MatchConfig> {
        self.awaiting.as_ref()
    }

    /// Whether the sinking of a match BEGIN announced is baking, here or on its thread.
    pub fn is_baking(&self) -> bool {
        self.awaiting.is_some() || self.threaded.is_some()
    }

    /// Bakes each match's sinking on a thread of its own from its BEGIN on when on, `poll`
    /// never waiting for it; else `bake_per_poll` steps a poll (the default: a test's beats).
    pub fn bake_on_thread(&mut self, on: bool) {
        self.on_thread = on;
    }

    /// Has a bake on its thread run this instead of building the match's schedule: a test's,
    /// to make one panic.
    pub fn bake_by(&mut self, bake: Bake) {
        self.bake = bake;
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

    /// Asks for the room's match to be played as a player's choices say (their ship, scenario,
    /// seats, bot tier, pace and bonuses), drawn in a time of day by its code (`TIMES`): the
    /// host's alone, in a private room that waits.
    pub fn choose(&mut self, choices: &MatchChoices, time_of_day: &str) {
        let asked = RoomChoices {
            time: time_of_day.to_string(),
            ..RoomChoices::of(choices)
        };
        let bytes = self.codec.encode_choices(&asked);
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
        self.awaiting = None;
        self.threaded = None;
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
    /// (answered at once) and the playing match's snapshots, handed on to it; then bakes on.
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
                // Her bake panicked on its thread: this match is refused, the game goes on.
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

    /// Takes up the match BEGIN announces, when it is one this client's data can play, its hash
    /// BEGIN's; one it cannot is refused (DATA) and the connection let go, so the server waits
    /// on no load that will never come.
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

        // Made here and held nowhere else.
        let Ok(mut config) = Arc::try_unwrap(made) else {
            self.on_refused(Refusal::Data as i32);
            return;
        };
        let seats = config.seats;

        // No seat is a bot here: the server plays its bots (D11). Counted so, the client's match
        // has none of their shapes built ahead (ShapeWarmer) that nothing here claims.
        config.humans = seats;
        self.seat = message.seat;
        self.state = ClientState::Playing;
        self.digest.clone_from(&message.text);
        self.played = choices;
        self.config = None;
        if self.on_thread {
            let config = Arc::new(config);
            match Baking::begin("client", &config, &self.bake) {
                Ok(baking) => {
                    self.threaded = Some(baking);
                    return;
                }
                // No thread to be had: baked here, a poll's steps at a time.
                Err(_) => {
                    self.awaiting = Arc::try_unwrap(config).ok();
                }
            }
        } else {
            self.awaiting = Some(config);
        }
        self.bake(self.bake_per_poll);
    }

    /// Bakes the announced match's sinking on by up to so many steps; once it is baked, `Began`
    /// when its timeline's digest is BEGIN's (none for a match the physics does not sink), else
    /// TIMELINE refused and the connection let go.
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

    /// A match's sinking baked: `Began` when its timeline's digest is BEGIN's, else TIMELINE.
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
