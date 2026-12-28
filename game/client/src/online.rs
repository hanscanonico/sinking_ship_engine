//! A player's connection to a server, polled once a frame (Unity's OnlineSession, ADR 0120).

use std::sync::{Arc, Mutex};

use net::room_choices::RoomChoices;
use net::{ClientEvent, ClientState, NetRules, Refusal, RemoteMatch, RoomClient, RoomRoster};
use shell::online_link::{self, Ask, OnlineLink};
use shell::Language;
use shoal_net::{Transport, WebSocketTransport};
use sim::input_source::InputSource;
use sim::match_choices::MatchChoices;
use sim::match_config::MatchConfig;
use sim::match_rules::MatchRules;

/// A second BEGIN this soon after the last is the server's mistake (OnlineSession's MinBuildGapMs).
const MIN_BUILD_GAP_MS: i64 = 1000;

/// A drop this soon after a stall past silence_timeout is Away (OnlineSession's AwayGraceMs).
const AWAY_GRACE_MS: i64 = 3000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Note {
    /// By `net::Refusal`'s number.
    Refused(i32),
    NoConnection,
    Lost,
    /// The server let this game go after it stalled.
    Away,
}

impl Note {
    pub fn said(self, lang: &Language) -> String {
        match self {
            Note::Refused(reason) => online_link::refusal(lang, reason),
            Note::NoConnection => lang.t(online_link::NO_CONNECTION),
            Note::Lost => lang.t(online_link::LOST),
            Note::Away => lang.t(online_link::AWAY),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Phase {
    Connecting,
    Lobby,
    Room,
    Baking,
    /// Baked, waiting for `take_begun`, for this seat (-1: watched).
    Begun(i32),
    Playing,
    Ended {
        /// None when the player left.
        note: Option<Note>,
        /// The room dropped from while another player still holds it ("" for none).
        rejoin: String,
    },
}

#[derive(Clone, Debug, PartialEq)]
pub struct SessionShown {
    pub phase: Phase,
    pub roster: Option<RoomRoster>,
    /// Counts the rosters come.
    pub serial: u64,
    pub note: Option<Note>,
    /// When the roster came, on the session's clock in ms.
    pub heard_ms: i64,
    pub now_ms: i64,
    /// Back from the results of the match the room still shows as on.
    pub just_ended: bool,
}

impl SessionShown {
    pub fn ended(note: Note) -> SessionShown {
        SessionShown {
            phase: Phase::Ended {
                note: Some(note),
                rejoin: String::new(),
            },
            roster: None,
            serial: 0,
            note: None,
            heard_ms: 0,
            now_ms: 0,
            just_ended: false,
        }
    }
}

pub struct Begun {
    pub config: Arc<MatchConfig>,
    /// -1 for a match watched.
    pub seat: i32,
    pub players: Vec<String>,
    /// The host's choice (`net::room_choices::TIMES`), as every member draws it.
    pub time: String,
}

#[derive(Clone, Debug, PartialEq)]
pub enum SessionAsk {
    Start,
    Choose(RoomChoices),
    /// Watch without a seat, or play.
    Watch(bool),
    BackToRoom,
    Leave,
}

pub struct OnlineSession {
    client: RoomClient,
    /// None over a test's loopback (the test steps it).
    socket: Option<Arc<Mutex<WebSocketTransport>>>,
    link: OnlineLink,
    welcomed: bool,
    /// The server's silence_timeout; `stalled_ms` is a poll that long after the last.
    silence_ms: i64,
    polled_ms: Option<i64>,
    stalled_ms: Option<i64>,
    serial: u64,
    heard_ms: i64,
    now_ms: i64,
    note: Option<Note>,
    just_ended: bool,
    playing: bool,
    began_ms: Option<i64>,
    begun: Option<Begun>,
    ended: Option<(Option<Note>, String)>,
}

impl OnlineSession {
    /// The rules are the server's own data, `silence_timeout` in seconds.
    pub fn dial(
        link: OnlineLink,
        rules: Arc<MatchRules>,
        net: NetRules,
        silence_timeout: f64,
    ) -> Result<OnlineSession, String> {
        let socket = Arc::new(Mutex::new(WebSocketTransport::new()));
        let wire: Arc<Mutex<dyn Transport + Send>> = socket.clone();
        let mut session = OnlineSession::over(wire, link, rules, net, silence_timeout)?;
        session.client.bake_on_thread(true);
        let dialled = net::shared_source::held(&socket)
            .dial(&session.link.server_url, shoal_net::Limits::default());
        session.socket = Some(socket);
        if let Err(why) = dialled {
            log::warn!("online: could not dial {}: {why}", session.link.server_url);
            session.end(Some(Note::NoConnection), false);
        }
        Ok(session)
    }

    /// Over a wire already connected (a test's loopback); sinkings baked whole in its poll.
    pub fn over(
        wire: Arc<Mutex<dyn Transport + Send>>,
        link: OnlineLink,
        rules: Arc<MatchRules>,
        net: NetRules,
        silence_timeout: f64,
    ) -> Result<OnlineSession, String> {
        let client = RoomClient::new(wire, rules, net, &link.player_name)?;
        Ok(OnlineSession {
            client,
            socket: None,
            link,
            welcomed: false,
            silence_ms: (silence_timeout * 1000.0) as i64,
            polled_ms: None,
            stalled_ms: None,
            serial: 0,
            heard_ms: 0,
            now_ms: 0,
            note: None,
            just_ended: false,
            playing: false,
            began_ms: None,
            begun: None,
            ended: None,
        })
    }

    pub fn poll(&mut self, now_ms: i64) {
        self.now_ms = now_ms;
        if self.ended.is_some() {
            return;
        }
        // This game stalled (a load, a busy machine): the server may let it go for it.
        if self.welcomed
            && self
                .polled_ms
                .is_some_and(|at| now_ms - at >= self.silence_ms)
        {
            self.stalled_ms = Some(now_ms);
        }
        self.polled_ms = Some(now_ms);
        if let Some(socket) = &self.socket {
            net::shared_source::held(socket).poll();
        }
        self.client.poll();
        for event in self.client.take_events() {
            self.heard(event);
        }
    }

    fn heard(&mut self, event: ClientEvent) {
        match event {
            ClientEvent::Welcomed => {
                self.welcomed = true;
                match &self.link.ask {
                    Ask::Create => self.client.create_room(),
                    Ask::Quick => self.client.quick_game(),
                    Ask::Join(code) => {
                        let code = code.clone();
                        self.client.join_room(&code);
                    }
                }
            }
            ClientEvent::Refused(reason) => {
                if self.playing {
                    return;
                }
                if self.client.roster.is_some() {
                    self.note = Some(Note::Refused(reason));
                } else {
                    self.end(Some(Note::Refused(reason)), false);
                }
            }
            ClientEvent::RosterChanged(None) => {
                if self.ended.is_none() {
                    self.end(Some(Note::Refused(Refusal::RoomClosed as i32)), false);
                }
            }
            ClientEvent::RosterChanged(Some(roster)) => {
                self.serial += 1;
                self.heard_ms = self.now_ms;
                self.note = None;
                if !roster.playing {
                    self.just_ended = false;
                }
            }
            ClientEvent::Began { config, seat } => {
                let soon = self
                    .began_ms
                    .is_some_and(|at| self.now_ms - at < MIN_BUILD_GAP_MS);
                // Kept at the last match's results too: the flow goes on to it from there.
                if self.client.roster.is_none() || soon {
                    return;
                }
                self.began_ms = Some(self.now_ms);
                let roster = self.client.roster.as_ref();
                let players = roster
                    .map(|r| r.seated().iter().map(|p| p.name.clone()).collect())
                    .unwrap_or_default();
                self.just_ended = false;
                self.begun = Some(Begun {
                    config,
                    seat,
                    players,
                    time: self.client.played().time.clone(),
                });
            }
            ClientEvent::Closed(reason) => {
                // TIMEOUT is Away only after a stall here, else a refusal (OnlineSession.OnClosed).
                let dropped = reason < 0 || reason == Refusal::Timeout as i32;
                let away = self
                    .stalled_ms
                    .is_some_and(|at| self.now_ms - at < AWAY_GRACE_MS);
                let note = match reason {
                    _ if away && dropped => Note::Away,
                    -1 if self.welcomed => Note::Lost,
                    -1 => Note::NoConnection,
                    r => Note::Refused(r),
                };
                self.end(Some(note), dropped);
            }
        }
    }

    /// Offers the room back only where it `dropped` from one another player still holds.
    fn end(&mut self, note: Option<Note>, dropped: bool) {
        let rejoin = self
            .client
            .roster
            .as_ref()
            .filter(|roster| dropped && others_aboard(roster))
            .map(|roster| roster.code.clone())
            .unwrap_or_default();
        self.ended = Some((note, rejoin));
        self.begun = None;
        self.playing = false;
        if self.client.state != ClientState::Closed {
            self.client.hang_up();
        }
        if let Some(socket) = &self.socket {
            net::shared_source::held(socket).shut();
        }
    }

    pub fn ask(&mut self, ask: SessionAsk) {
        if self.ended.is_some() {
            return;
        }
        match ask {
            SessionAsk::Start => self.client.start_match(),
            SessionAsk::Choose(asked) => {
                let choices = asked.choices(&MatchChoices::new(), 0);
                self.client.choose(&choices, &asked.time);
            }
            SessionAsk::Watch(on) => self.client.watch(on),
            SessionAsk::BackToRoom => {
                self.playing = false;
                self.just_ended = true;
            }
            SessionAsk::Leave => {
                self.client.leave_room();
                self.end(None, false);
            }
        }
    }

    /// Play it at once: the server lets a seat go that sends nothing for its load_timeout.
    pub fn take_begun(&mut self) -> Option<Begun> {
        let begun = self.begun.take()?;
        self.playing = true;
        Some(begun)
    }

    /// `source` is none for a match watched.
    pub fn play(&mut self, source: Option<Box<dyn InputSource>>) -> RemoteMatch {
        self.client.play(source)
    }

    pub fn shown(&self) -> SessionShown {
        let phase = if let Some((note, rejoin)) = &self.ended {
            Phase::Ended {
                note: *note,
                rejoin: rejoin.clone(),
            }
        } else if let Some(begun) = &self.begun {
            Phase::Begun(begun.seat)
        } else if self.playing {
            Phase::Playing
        } else if self.client.is_baking() {
            Phase::Baking
        } else if self.client.roster.is_some() {
            Phase::Room
        } else if self.welcomed {
            Phase::Lobby
        } else {
            Phase::Connecting
        };
        SessionShown {
            phase,
            roster: self.client.roster.clone(),
            serial: self.serial,
            note: self.note,
            heard_ms: self.heard_ms,
            now_ms: self.now_ms,
            just_ended: self.just_ended,
        }
    }
}

impl Drop for OnlineSession {
    fn drop(&mut self) {
        if self.ended.is_none() {
            self.end(None, false);
        }
    }
}

/// Another human in the room: there is a room to go back to.
fn others_aboard(roster: &RoomRoster) -> bool {
    let you = usize::try_from(roster.you).ok();
    roster
        .players
        .iter()
        .enumerate()
        .any(|(at, player)| Some(at) != you && !player.bot)
}

#[cfg(test)]
mod tests {
    // Unity's OnlineSessionTests: loopbacks to an in-process `RoomServer`, on the flat deck.

    use super::*;
    use crate::match_loop::MatchLoop;
    use crate::match_order::{Control, Kind, Online, Order};
    use crate::match_start::{Hookup, MatchStart};
    use crate::wish::{LocalInputSource, Wish};
    use net::{
        LoopbackTransport, NetClock, NetConditions, RoomCodec, RoomServer, SeededDraws, ServerRules,
    };
    use shell::room_text;
    use sim::data::{DataFiles, ShipLoaders, SinkingLoaders};
    use sim::input_frame::InputFrame;
    use sim::prop_kinds::PropKinds;
    use sim::seed_streams::SeedStreams;
    use sim::sim_rng::SimRng;
    use sim::sink_keyframe::SinkKeyframe;
    use sim::sink_scenario::SinkScenario;
    use sim::ticks::Ticks;
    use sim::vec2i::Vec2i;

    const SERVER_PEER: i32 = 1;
    const SEED: i64 = 1701;

    fn root() -> String {
        bots::data_root()
    }

    /// As net's `flat_rules`: the sim's fixture sinking.
    fn flat_rules() -> MatchRules {
        let root = root();
        let mut flat = MatchRules::load(&root, MatchRules::DEFAULT_PATH)
            .expect("the match rules")
            .copy();
        flat.seats = 4;
        flat.countdown = 0.0;
        let kinds = Arc::new(PropKinds::load(&root).expect("the kinds"));
        let relative = "ships/flat_deck.json";
        let value = DataFiles::new(&root).file(relative).expect(relative);
        let mut layout = ShipLoaders::read_ship_layout(&value, relative, Some(&kinds))
            .unwrap_or_else(|e| panic!("{e}"));
        layout.resource_name = "flat_deck".into();
        flat.ship = Some(Arc::new(layout));
        let fixtures = format!("{}/../sim/tests/fixtures", env!("CARGO_MANIFEST_DIR"));
        let files = DataFiles::new(&fixtures);
        let file = "sinking/flat.json";
        let value = files.file(file).expect(file);
        let scenario = SinkingLoaders::read_sink_scenario(&value, file, Some(&files))
            .unwrap_or_else(|e| panic!("{e}"));
        flat.sinking = Some(Arc::new(scenario));
        flat
    }

    struct Fixture {
        clock: NetClock,
        server_end: Arc<Mutex<LoopbackTransport>>,
        server: RoomServer,
        rules: Arc<MatchRules>,
        net: NetRules,
        server_rules: ServerRules,
        ends: Vec<Arc<Mutex<LoopbackTransport>>>,
        ms: i64,
    }

    impl Fixture {
        fn new() -> Fixture {
            Fixture::of(flat_rules())
        }

        fn of(rules: MatchRules) -> Fixture {
            let root = root();
            let clock = NetClock::new();
            let end = LoopbackTransport::new(
                SERVER_PEER,
                clock.clone(),
                NetConditions::default(),
                SeedStreams::derive_seat(SEED, 0),
            );
            let server_end = Arc::new(Mutex::new(end));
            let rules = Arc::new(rules);
            let net = NetRules::load_default(&root).expect("the net rules");
            let server_rules = ServerRules::load_default(&root).expect("the server's rules");
            let wire: Arc<Mutex<dyn Transport + Send>> = server_end.clone();
            let mut server = RoomServer::new(
                wire,
                server_rules.copy(),
                net.clone(),
                Arc::clone(&rules),
                Box::new(SeededDraws::new(SimRng::new(SEED))),
                Box::new(SeededDraws::new(SimRng::new(SEED + 1))),
                None,
            )
            .expect("the server");
            server.bake_on_the_beat(true);
            Fixture {
                clock,
                server_end,
                server,
                rules,
                net,
                server_rules,
                ends: Vec::new(),
                ms: 0,
            }
        }

        fn connect(&mut self, name: &str, ask: Ask) -> OnlineSession {
            let peer = SERVER_PEER + 1 + self.ends.len() as i32;
            let end = LoopbackTransport::new(
                peer,
                self.clock.clone(),
                NetConditions::default(),
                SeedStreams::derive_seat(SEED, peer),
            );
            LoopbackTransport::link(&net::shared_source::held(&self.server_end), &end);
            let end = Arc::new(Mutex::new(end));
            self.ends.push(Arc::clone(&end));
            let lang = Language::english();
            let server = "ws://127.0.0.1:47923/ws";
            let link = OnlineLink::of(server, &ask, name, &self.server_rules, &lang);
            assert!(link.playable(), "{:?}", link.problems);
            let wire: Arc<Mutex<dyn Transport + Send>> = end;
            let silence = self.server_rules.silence_timeout;
            OnlineSession::over(
                wire,
                link,
                Arc::clone(&self.rules),
                self.net.clone(),
                silence,
            )
            .expect("the session")
        }

        fn beat(
            &mut self,
            count: i32,
            sessions: &mut [&mut OnlineSession],
            games: &mut [MatchLoop],
        ) {
            for _ in 0..count {
                self.clock.advance(Ticks::SECONDS_PER_TICK);
                self.ms += 33;
                for session in sessions.iter_mut() {
                    session.poll(self.ms);
                }
                self.server.step();
                self.server.take_events();
                for session in sessions.iter_mut() {
                    session.poll(self.ms);
                }
                for game in games.iter_mut() {
                    game.step();
                }
            }
        }

        /// As a process killed would be.
        fn cut(&mut self, at: usize) {
            let server = net::shared_source::held(&self.server_end);
            LoopbackTransport::unlink(&server, &net::shared_source::held(&self.ends[at]));
        }
    }

    fn room_of_two(fixture: &mut Fixture) -> (OnlineSession, OnlineSession) {
        let mut ada = fixture.connect("Ada", Ask::Create);
        fixture.beat(3, &mut [&mut ada], &mut []);
        let code = ada.shown().roster.expect("Ada's room").code;
        let mut bea = fixture.connect("Bea", Ask::Join(code));
        fixture.beat(3, &mut [&mut ada, &mut bea], &mut []);
        (ada, bea)
    }

    #[test]
    fn a_creator_and_a_joiner_share_a_room() {
        let mut fixture = Fixture::new();
        let (ada, bea) = room_of_two(&mut fixture);
        let (ada, bea) = (ada.shown(), bea.shown());
        assert_eq!(ada.phase, Phase::Room);
        assert_eq!(bea.phase, Phase::Room);
        let roster = ada.roster.expect("a roster");
        assert!(roster.you_host());
        assert_eq!(roster.players.len(), 2);
        assert_eq!(bea.roster.map(|r| r.code), Some(roster.code));
        assert_eq!(
            roster.choices.seats, 4,
            "the room's seats, filled by the server"
        );
    }

    #[test]
    fn a_refusal_ends_the_session_with_its_sentence() {
        let mut fixture = Fixture::new();
        let mut cy = fixture.connect("Cy", Ask::Join("ZZZZ".into()));
        fixture.beat(3, &mut [&mut cy], &mut []);
        let Phase::Ended { note, rejoin } = cy.shown().phase else {
            panic!("ended");
        };
        assert_eq!(note, Some(Note::Refused(Refusal::NoRoom as i32)));
        assert_eq!(rejoin, "");
        let said = note.expect("a note").said(&Language::english());
        assert_eq!(
            said,
            "No room has that code: check it with the room's host."
        );
    }

    #[test]
    fn leaving_says_nothing_and_empties_the_server() {
        let mut fixture = Fixture::new();
        let mut ada = fixture.connect("Ada", Ask::Create);
        fixture.beat(3, &mut [&mut ada], &mut []);
        assert_eq!(fixture.server.room_count(), 1);
        ada.ask(SessionAsk::Leave);
        fixture.beat(3, &mut [&mut ada], &mut []);
        assert_eq!(
            ada.shown().phase,
            Phase::Ended {
                note: None,
                rejoin: String::new()
            }
        );
        assert_eq!(fixture.server.room_count(), 0);
    }

    #[test]
    fn a_lost_connection_offers_its_room_back() {
        let mut fixture = Fixture::new();
        let (mut ada, mut bea) = room_of_two(&mut fixture);
        let code = ada.shown().roster.expect("a room").code;
        fixture.cut(1);
        fixture.beat(3, &mut [&mut ada, &mut bea], &mut []);
        assert_eq!(
            bea.shown().phase,
            Phase::Ended {
                note: Some(Note::Lost),
                rejoin: code
            },
            "Ada still holds the room"
        );
        assert_eq!(ada.shown().phase, Phase::Room, "Ada's room goes on");
    }

    #[test]
    fn a_drop_after_this_game_stalled_is_said_as_the_stall() {
        let mut fixture = Fixture::new();
        let (mut ada, mut bea) = room_of_two(&mut fixture);
        let code = ada.shown().roster.expect("a room").code;
        fixture.ms += (fixture.server_rules.silence_timeout * 1000.0) as i64 + 1;
        fixture.cut(1);
        fixture.beat(3, &mut [&mut ada, &mut bea], &mut []);
        assert_eq!(
            bea.shown().phase,
            Phase::Ended {
                note: Some(Note::Away),
                rejoin: code
            }
        );
        assert_eq!(
            Note::Refused(Refusal::Timeout as i32).said(&Language::english()),
            online_link::REFUSALS[Refusal::Timeout as usize],
            "a TIMEOUT with no stall here is its own refusal"
        );
    }

    #[test]
    fn the_hosts_choices_make_the_rooms_match() {
        let mut fixture = Fixture::new();
        let (mut ada, mut bea) = room_of_two(&mut fixture);
        let chosen = RoomChoices {
            seats: 3,
            bonuses: false,
            time: "night".into(),
            ..RoomChoices::default()
        };
        ada.ask(SessionAsk::Choose(chosen));
        fixture.beat(3, &mut [&mut ada, &mut bea], &mut []);
        let theirs = bea.shown().roster.expect("Bea's room").choices;
        assert_eq!(
            (theirs.seats, theirs.bonuses, theirs.time.as_str()),
            (3, false, "night")
        );
        assert_eq!(theirs.ship, "flat_deck", "filled by the server");

        let too_many = RoomChoices {
            seats: 999,
            ..theirs.clone()
        };
        ada.ask(SessionAsk::Choose(too_many));
        fixture.beat(3, &mut [&mut ada, &mut bea], &mut []);
        let shown = ada.shown();
        assert_eq!(shown.note, Some(Note::Refused(Refusal::Choices as i32)));
        assert_eq!(shown.phase, Phase::Room, "the room goes on");
        assert_eq!(shown.roster.map(|r| r.choices), Some(theirs));

        ada.ask(SessionAsk::Start);
        let mut begun = None;
        for _ in 0..60 {
            fixture.beat(1, &mut [&mut ada, &mut bea], &mut []);
            begun = begun.or_else(|| bea.take_begun());
            if begun.is_some() {
                break;
            }
        }
        let begun = begun.expect("Bea's match");
        assert_eq!(begun.time, "night");
        assert_eq!(begun.config.seats, 3);
        assert!(begun.config.bonus_rules.is_none(), "no bonuses");
    }

    /// The room's next match, one player back in the room and the other still at the results.
    #[test]
    fn the_next_match_is_handed_to_one_still_at_the_last_ones_results() {
        let keyframe = |at, sink| SinkKeyframe {
            at,
            sink,
            ..SinkKeyframe::default()
        };
        let mut rules = flat_rules();
        rules.sinking = Some(Arc::new(SinkScenario {
            keyframes: vec![keyframe(0.0, 0.0), keyframe(1.0, 10.0)],
            ..SinkScenario::default()
        }));
        let mut fixture = Fixture::of(rules);
        let hash = RoomServer::data_hash(&fixture.rules, &fixture.net).expect("readable data");
        let idle = InputFrame::new(0, 0, Vec2i::new(0, 0), 0, 0);
        let idle = RoomCodec::new(&hash).wire.encode_inputs(&[idle]);
        let (mut ada, mut bea) = room_of_two(&mut fixture);
        ada.ask(SessionAsk::Start);
        fixture.beat(2, &mut [&mut ada, &mut bea], &mut []);
        assert!(ada.take_begun().is_some() && bea.take_begun().is_some());
        for end in &fixture.ends {
            net::shared_source::held(end).send(SERVER_PEER, &idle);
        }
        let on = |session: &OnlineSession| session.shown().roster.is_some_and(|r| r.playing);
        let mut beats = 0;
        while on(&ada) {
            fixture.beat(1, &mut [&mut ada, &mut bea], &mut []);
            beats += 1;
            assert!(beats < 120 * Ticks::RATE, "the match ends");
        }

        ada.ask(SessionAsk::BackToRoom);
        fixture.beat(10 * Ticks::RATE, &mut [&mut ada, &mut bea], &mut []);
        assert_eq!(bea.shown().phase, Phase::Playing, "at the results");
        ada.ask(SessionAsk::Start);
        fixture.beat(2, &mut [&mut ada, &mut bea], &mut []);
        assert_eq!(ada.shown().phase, Phase::Begun(0));
        assert_eq!(bea.shown().phase, Phase::Begun(1));
        assert!(bea.take_begun().is_some());
    }

    #[test]
    fn the_hosts_start_hands_each_player_its_match_once_and_it_plays() {
        let mut fixture = Fixture::new();
        let (mut ada, mut bea) = room_of_two(&mut fixture);
        ada.ask(SessionAsk::Start);
        let mut begun = Vec::new();
        for _ in 0..60 {
            fixture.beat(1, &mut [&mut ada, &mut bea], &mut []);
            for (at, session) in [&mut ada, &mut bea].into_iter().enumerate() {
                if let Some(match_begun) = session.take_begun() {
                    begun.push((at, match_begun));
                }
            }
            if begun.len() == 2 {
                break;
            }
        }
        assert_eq!(begun.len(), 2, "each player's match, once");
        let english = Language::english();
        let mut games = Vec::new();
        for (at, match_begun) in begun {
            let session = if at == 0 { &mut ada } else { &mut bea };
            assert_eq!(match_begun.seat, at as i32);
            let names = room_text::seat_names(&english, 4, match_begun.seat, &match_begun.players);
            let expected = if at == 0 {
                ["You", "Bea", "Bot 2", "Bot 3"]
            } else {
                ["Ada", "You", "Bot 2", "Bot 3"]
            };
            assert_eq!(names, expected);
            assert_eq!(session.shown().phase, Phase::Playing);
            let wish = Arc::new(Mutex::new(Wish::default()));
            let keys = LocalInputSource::new(match_begun.seat, Arc::clone(&wish));
            let online = Online {
                played: session.play(Some(Box::new(keys))),
                wish,
                names,
                correction_time: 0.1,
            };
            let pool = Arc::new(shoal_jobs::JobPool::new(2));
            // A playtest's `--speed 3`, as the window hands it.
            let hookup = Hookup {
                speed: 3.0,
                ..Hookup::default()
            };
            let made = MatchStart::begin(Order::Online(Box::new(online)), &pool, false)
                .wait(hookup)
                .expect("the match made");
            assert_eq!(made.speed(), 1.0, "a server's match at its own pace");
            assert!(!made.eye_free(), "in its seat's eyes");
            let kind = made.game.kind();
            let (pause, pace) = (Control::Pause(true), Control::Pace(2.0));
            assert!(kind == Kind::Online && !kind.allows(&pause) && !kind.allows(&pace));
            games.push(made.game);
        }
        assert!(ada.take_begun().is_none(), "handed out once");
        let first = games[0].now.tick;
        fixture.beat(90, &mut [&mut ada, &mut bea], &mut games);
        for game in &mut games {
            assert!(game.now.tick > first + 30, "stepped: {}", game.now.tick);
            assert_eq!(game.now.seats.len(), 4);
            assert!(game.now.hud.is_some(), "the HUD, as offline");
            assert!(!game.now.ending.over);
            assert!(game.record().is_none(), "never recorded");
        }
        let (a, b) = (&games[0].now, &games[1].now);
        let gap = (a.tick - b.tick).abs();
        assert!(
            gap <= 2,
            "both see the one match: ticks {} and {}",
            a.tick,
            b.tick
        );
    }
}
