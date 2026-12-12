//! One room of a server (SH12; the Unity port's `Room`): its code, the players in it (the first
//! of them its host) and, once the host starts it, one match: a `MatchHost` whose seats are the
//! players', in the order they joined, and bots' after them (D10).

// A member who watches takes no seat: the match is sent to them, and nothing of theirs reaches
// it. A player who goes mid-match leaves their seat to a bot that has watched it all along
// (`ClientSeat`); the match never waits for anyone. Once it is over the room waits again.

// The room keeps what it measures (each tick's time, and in its wire what it sent each player)
// for the server's log. A tick's time is read from the clock the server is given (Godot reads
// the engine's Time.get_ticks_usec): the sim reads none of its own.

use crate::client_seat::ClientSeat;
use crate::match_host::MatchHost;
use crate::net_rules::NetRules;
use crate::room_roster::{Player, RoomRoster};
use crate::seat_buffer::SeatBuffer;
use crate::server_rules::ServerRules;
use crate::shared_source::{held, SharedSource};
use crate::shared_transport::SharedTransport;
use crate::timeline_stream::TimelineStream;
use crate::wire_codec::WireCodec;
use indexmap::IndexMap;
use shoal_net::Transport;
use sim::input_source::{IdleSource, InputSource};
use sim::match_config::MatchConfig;
use sim::match_runner::MatchRunner;
use sim::match_sim::MatchSim;
use sim::match_transcript::MatchTranscript;
use sim::sim_event::SimEvent;
use std::collections::BTreeSet;
use std::sync::{Arc, Mutex};

/// A clock in microseconds, the server's and its rooms' (C#'s `Func<long>`).
pub type Microseconds = Arc<dyn Fn() -> i64 + Send + Sync>;

/// The clock of a server given none: every time 0.
pub fn no_clock() -> Microseconds {
    Arc::new(|| 0)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RoomPhase {
    Waiting,
    Playing,
    Finished,
}

/// A player in the room.
#[derive(Clone, Debug, PartialEq)]
pub struct Member {
    pub peer: i32,
    pub name: String,
    /// The seat the match gives this player; -1 while the room waits, and for one who watches.
    pub seat: i32,
    /// Whether this member only watches the room's matches (GLOSSARY: Watch).
    pub watching: bool,
    /// Whether the client has gone mid-match, its seat a bot's.
    pub gone: bool,
}

impl Member {
    pub fn new(peer_id: i32, display_name: &str) -> Member {
        Member {
            peer: peer_id,
            name: display_name.to_string(),
            seat: -1,
            watching: false,
            gone: false,
        }
    }
}

pub struct Room {
    pub code: String,
    pub phase: RoomPhase,
    /// Whether the room is a quick game's (`RoomServer`, QUICK): it starts on its own at
    /// `starts_at`, or once it is full, and anyone asking for a quick game is put in.
    pub quick: bool,
    /// The server beat a waiting quick game starts at; -1 for any other room.
    pub starts_at: i32,
    pub members: Vec<Member>,
    /// The match while it plays and lingers; `None` while the room waits.
    pub host: Option<MatchHost>,
    /// The room's share of the server's transport: its players' inputs in, its snapshots out.
    pub wire: Arc<Mutex<SharedTransport>>,
    pub transcript: Option<MatchTranscript>,
    /// The match's sinking timeline on its way to the players (`TimelineStream`); `None` for a
    /// match with none.
    pub stream: Option<TimelineStream>,
    /// The server beat the room last changed at: what idles it, or ends its linger.
    pub since: i32,
    /// Microseconds each tick of the match took to step, bots, sim and snapshots.
    pub step_usec: Vec<i64>,
    /// Seat → the `ClientSeat` a player's frames come through.
    seats: IndexMap<i32, Arc<Mutex<ClientSeat>>>,
    microseconds: Microseconds,
}

impl Room {
    /// A room under a code over a share of a transport, made on a beat, its ticks timed by a
    /// clock in microseconds: with none, all zero.
    pub fn new(
        room_code: &str,
        through: Box<dyn Transport + Send>,
        beat: i32,
        microseconds: Option<Microseconds>,
    ) -> Room {
        Room {
            code: room_code.to_string(),
            phase: RoomPhase::Waiting,
            quick: false,
            starts_at: -1,
            members: Vec::new(),
            host: None,
            wire: Arc::new(Mutex::new(SharedTransport::new(through))),
            transcript: None,
            stream: None,
            since: beat,
            step_usec: Vec::new(),
            seats: IndexMap::new(),
            microseconds: microseconds.unwrap_or_else(no_clock),
        }
    }

    /// The players whose clients are still here, in seat order.
    pub fn present(&self) -> Vec<&Member> {
        self.members.iter().filter(|member| !member.gone).collect()
    }

    /// The peer that starts the match: the first player still here; -1 with none.
    pub fn host_peer(&self) -> i32 {
        self.members
            .iter()
            .find(|member| !member.gone)
            .map_or(-1, |member| member.peer)
    }

    pub fn member_of(&self, peer: i32) -> Option<&Member> {
        self.members.iter().find(|each| each.peer == peer)
    }

    pub fn member_of_mut(&mut self, peer: i32) -> Option<&mut Member> {
        self.members.iter_mut().find(|each| each.peer == peer)
    }

    pub fn add(&mut self, peer: i32, display_name: &str, beat: i32) {
        self.members.push(Member::new(peer, display_name));
        self.since = beat;
    }

    /// A wanted name as one no member of the room goes by, in any case: itself when it is
    /// free, else with the first number from 2 that frees it after it ("Bea 2"), cut to fit
    /// so many letters. Two players under one name would read as one in the room and the match.
    pub fn free_name(&self, wanted: &str, longest: i32) -> String {
        let taken: BTreeSet<String> = self
            .members
            .iter()
            .map(|each| each.name.to_lowercase())
            .collect();
        let mut given = wanted.to_string();
        let mut number = 2;
        let letters = wanted.chars().count() as i32;
        while taken.contains(&given.to_lowercase()) {
            let suffix = format!(" {number}");
            let keep = (longest - suffix.len() as i32).max(1).min(letters);
            let kept: String = wanted.chars().take(keep as usize).collect();
            given = ServerRules::strip_edges(&kept) + &suffix;
            number += 1;
        }

        given
    }

    /// Takes a peer out of the room: struck from the list while it waits, its seat handed to a
    /// bot while its match is on.
    pub fn remove(&mut self, peer: i32, beat: i32) {
        let Some(index) = self.members.iter().position(|each| each.peer == peer) else {
            return;
        };
        self.since = beat;
        if self.phase == RoomPhase::Waiting {
            self.members.remove(index);
            return;
        }

        self.members[index].gone = true;
        if let Some(host) = &mut self.host {
            host.release(peer);
        }

        if let Some(seat) = self.seats.get(&self.members[index].seat) {
            held(seat).hand_to_bot();
        }
    }

    /// Whether the room has a member who plays rather than watches: a match needs one.
    pub fn has_players(&self) -> bool {
        self.members.iter().any(|each| !each.watching)
    }

    /// Starts a config's match: a seat for each player who does not watch, in the order they
    /// joined, from the bots (one per seat, by id), the rest of them bots; each watcher sent the
    /// match without a seat. It speaks a codec, the room protocol's, or with none the match's.
    pub fn start(
        &mut self,
        config: &Arc<MatchConfig>,
        net_rules: &NetRules,
        bots: Vec<Box<dyn InputSource>>,
        beat: i32,
        codec: Option<WireCodec>,
    ) {
        let mut sources = bots;
        self.seats.clear();
        let mut index = 0;
        for player in &mut self.members {
            player.seat = -1;
            if player.watching {
                continue;
            }

            player.seat = index;
            let bot = std::mem::replace(&mut sources[index as usize], Box::new(IdleSource));
            let buffer = Arc::new(Mutex::new(SeatBuffer::new(index)));
            let (seat, door) = SharedSource::of(ClientSeat::new(buffer, bot));
            self.seats.insert(index, seat);
            sources[index as usize] = Box::new(door);
            index += 1;
        }

        let runner = MatchRunner::new(MatchSim::create(config), sources);
        let wire: Box<dyn Transport + Send> = Box::new(Arc::clone(&self.wire));
        let mut host = MatchHost::new(runner, wire, net_rules.clone(), codec);
        for player in &self.members {
            let buffer = self
                .seats
                .get(&player.seat)
                .map(|seat| Arc::clone(&held(seat).buffer));
            host.admit(player.peer, buffer);
        }

        {
            let mut wire = held(&self.wire);
            wire.sent_bytes.clear();
            wire.sent_packets.clear();
        }
        self.step_usec.clear();
        let mut transcript = MatchTranscript::new();
        transcript.hit(&host.runner.sim.schedule);
        transcript.bonuses(config);
        self.transcript = Some(transcript);
        self.host = Some(host);
        self.phase = RoomPhase::Playing;
        self.since = beat;
    }

    /// Whether a seat of the match on is played by a bot.
    pub fn is_bot(&self, seat: i32) -> bool {
        self.seats
            .get(&seat)
            .is_none_or(|played| held(played).handed_over)
    }

    /// One tick of the match, timed: it plays on, or (finished) sends its last snapshot again.
    /// Returns the tick's events.
    pub fn step(&mut self, beat: i32) -> Vec<SimEvent> {
        let started = (self.microseconds)();
        let host = self.host.as_mut().expect("a room's match to step");
        let events = host.step();
        if self.phase == RoomPhase::Playing {
            self.step_usec.push((self.microseconds)() - started);
            let transcript = self
                .transcript
                .as_mut()
                .expect("a playing match's transcript");
            transcript.add(&events);
            if host.is_over() {
                transcript.finish(&host.runner);
                self.phase = RoomPhase::Finished;
                self.since = beat;
            }
        }

        events
    }

    /// Back to waiting for the host, the players who went struck off.
    pub fn reopen(&mut self, beat: i32) {
        self.members.retain(|member| !member.gone);
        for player in &mut self.members {
            player.seat = -1;
        }

        self.host = None;
        self.stream = None;
        self.seats.clear();
        self.phase = RoomPhase::Waiting;
        self.since = beat;
    }

    /// The roster as a peer is shown it: a watcher who went is left out, having no seat to hand
    /// a bot.
    pub fn roster_for(&self, peer: i32) -> RoomRoster {
        let mut roster = RoomRoster {
            code: self.code.clone(),
            playing: self.phase != RoomPhase::Waiting,
            quick: self.quick,
            ..RoomRoster::default()
        };
        let hosting = self.host_peer();
        for player in &self.members {
            if player.gone && player.watching {
                continue;
            }

            if player.peer == peer {
                roster.you = roster.players.len() as i32;
            }

            roster.players.push(Player::new(
                &player.name,
                player.peer == hosting,
                player.gone,
                player.watching,
            ));
        }

        roster
    }
}
