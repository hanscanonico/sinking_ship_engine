//! Unity's `Room` (SH12, D10): the match never waits for anyone; a bot takes a gone seat.

use crate::client_seat::ClientSeat;
use crate::match_host::MatchHost;
use crate::net_rules::NetRules;
use crate::room_choices::RoomChoices;
use crate::room_roster::{Player, RoomRoster};
use crate::seat_buffer::SeatBuffer;
use crate::server_rules::ServerRules;
use crate::shared_source::{held, SharedSource};
use crate::shared_transport::SharedTransport;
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
use std::thread::JoinHandle;

/// The server's injected clock (C#'s `Func<long>`; Godot's Time.get_ticks_usec): never the sim's.
pub type Microseconds = Arc<dyn Fn() -> i64 + Send + Sync>;

pub fn no_clock() -> Microseconds {
    Arc::new(|| 0)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RoomPhase {
    Waiting,
    /// Baking off the beat, so no other room waits on it; BEGIN not yet sent.
    Starting,
    Playing,
    Finished,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Member {
    pub peer: i32,
    pub name: String,
    /// -1 while the room waits, and for one who watches.
    pub seat: i32,
    /// GLOSSARY: Watch. Nothing of theirs reaches the match.
    pub watching: bool,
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

pub type Bake = Arc<dyn Fn(&MatchConfig) + Send + Sync>;

/// Building her schedule bakes her sinking.
pub fn default_bake() -> Bake {
    Arc::new(|config: &MatchConfig| {
        config.schedule();
    })
}

/// A room closed mid-bake hands it to its server, which counts it against max_bakes till done.
pub struct Baking {
    pub config: Arc<MatchConfig>,
    thread: Option<JoinHandle<()>>,
    /// False when it panicked.
    baked: Option<bool>,
}

impl Baking {
    pub fn begin(code: &str, config: &Arc<MatchConfig>, bake: &Bake) -> std::io::Result<Baking> {
        let (baked, bake) = (Arc::clone(config), Arc::clone(bake));
        let thread = std::thread::Builder::new()
            .name(format!("bake {code}"))
            .spawn(move || bake(&baked))?;
        Ok(Baking {
            config: Arc::clone(config),
            thread: Some(thread),
            baked: None,
        })
    }

    pub fn is_done(&self) -> bool {
        self.thread.as_ref().is_none_or(JoinHandle::is_finished)
    }

    /// False when it panicked (its room's alone).
    pub fn wait(&mut self) -> bool {
        if let Some(thread) = self.thread.take() {
            self.baked = Some(thread.join().is_ok());
        }

        self.baked.unwrap_or(false)
    }
}

pub struct Room {
    pub code: String,
    pub phase: RoomPhase,
    /// Starts on its own at `starts_at` or once full (`RoomServer`, QUICK).
    pub quick: bool,
    /// A server beat; -1 for any room not quick.
    pub starts_at: i32,
    /// Its host's, filled (`RoomOffer::check`), or a quick game's from the server's rotation.
    pub choices: RoomChoices,
    pub members: Vec<Member>,
    pub host: Option<MatchHost>,
    pub wire: Arc<Mutex<SharedTransport>>,
    pub transcript: Option<MatchTranscript>,
    pub baking: Option<Baking>,
    /// The server beat BEGIN went at.
    pub begun: i32,
    /// Every player has sent a frame, or load_timeout is over: the match steps.
    pub loaded: bool,
    /// The server beat the room last changed at: what idles it, or ends its linger.
    pub since: i32,
    /// Per tick: bots, sim and snapshots, for the server's log.
    pub step_usec: Vec<i64>,
    /// Its last match was of `ServerRules::heavy_ships`: counted while the room is not waiting.
    pub heavy: bool,
    seats: IndexMap<i32, Arc<Mutex<ClientSeat>>>,
    microseconds: Microseconds,
}

impl Room {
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
            choices: RoomChoices::default(),
            members: Vec::new(),
            host: None,
            wire: Arc::new(Mutex::new(SharedTransport::new(through))),
            transcript: None,
            baking: None,
            begun: -1,
            loaded: false,
            heavy: false,
            since: beat,
            step_usec: Vec::new(),
            seats: IndexMap::new(),
            microseconds: microseconds.unwrap_or_else(no_clock),
        }
    }

    pub fn present(&self) -> Vec<&Member> {
        self.members.iter().filter(|member| !member.gone).collect()
    }

    /// The first player still here; -1 with none.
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

    /// "Bea 2" if taken in any case: two players under one name would read as one.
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

    /// Mid-match, its seat goes to a bot that has watched it all along (`ClientSeat`).
    pub fn remove(&mut self, peer: i32, beat: i32) {
        let Some(index) = self.members.iter().position(|each| each.peer == peer) else {
            return;
        };
        self.since = beat;
        if matches!(self.phase, RoomPhase::Waiting | RoomPhase::Starting) {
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

    pub fn has_players(&self) -> bool {
        self.members.iter().any(|each| !each.watching)
    }

    pub fn players(&self) -> i32 {
        self.members.iter().filter(|each| !each.watching).count() as i32
    }

    /// Players seated in the order they joined, bots after; her timeline's digest for BEGIN.
    pub fn start(
        &mut self,
        config: &Arc<MatchConfig>,
        net_rules: &NetRules,
        bots: Vec<Box<dyn InputSource>>,
        beat: i32,
        codec: Option<WireCodec>,
    ) -> String {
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
        let digest = host
            .runner
            .sim
            .schedule
            .timeline()
            .map(|timeline| timeline.digest())
            .unwrap_or_default();
        self.transcript = Some(transcript);
        self.host = Some(host);
        self.phase = RoomPhase::Playing;
        self.since = beat;
        self.begun = beat;
        self.loaded = false;
        digest
    }

    pub fn is_bot(&self, seat: i32) -> bool {
        self.seats
            .get(&seat)
            .is_none_or(|played| held(played).handed_over)
    }

    /// Finished, it sends its last snapshot again.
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

    pub fn reopen(&mut self, beat: i32) {
        self.members.retain(|member| !member.gone);
        for player in &mut self.members {
            player.seat = -1;
        }

        self.host = None;
        self.baking = None;
        self.loaded = false;
        self.seats.clear();
        self.phase = RoomPhase::Waiting;
        self.since = beat;
    }

    /// A watcher who went is left out, having no seat to hand a bot.
    pub fn roster_for(&self, peer: i32) -> RoomRoster {
        let mut roster = RoomRoster {
            code: self.code.clone(),
            playing: matches!(self.phase, RoomPhase::Playing | RoomPhase::Finished),
            quick: self.quick,
            choices: self.choices.clone(),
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
