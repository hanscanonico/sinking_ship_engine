//! What the server does for a peer or a room of its hall: sends, seats, starts, steps and reports.

use super::{Connection, Hall, RoomServer, ServerEvent, Stage};
use crate::room::{Baking, Room, RoomPhase};
use crate::room_choices::RoomChoices;
use crate::room_codec::Refusal;
use crate::server_rules::ServerRules;
use crate::shared_source::held;
use crate::wire_codec::{Kind, WireCodec};
use indexmap::IndexMap;
use sim::fleet::Fleet;
use sim::match_sim::MatchSim;
use sim::sim_text::SimText;
use sim::ticks::Ticks;
use std::sync::Arc;

impl Hall {
    /// Every caller has found it there first.
    pub(super) fn connection(&mut self, peer: i32) -> &mut Connection {
        self.connections
            .get_mut(&peer)
            .expect("a connection the server holds")
    }

    pub(super) fn room_in<'r>(
        &mut self,
        rooms: &'r mut IndexMap<String, Room>,
        peer: i32,
    ) -> Result<&'r mut Room, Refusal> {
        let code = self.connection(peer).room.as_ref();
        code.and_then(|code| rooms.get_mut(code))
            .ok_or(Refusal::NoRoom)
    }

    pub(super) fn send(&self, peer: i32, bytes: &[u8]) {
        held(&self.wire).send(peer, bytes);
    }

    pub(super) fn say(&mut self, line: String) {
        self.events.push(ServerEvent::Logged(line));
    }

    /// A private room's until its host makes others.
    pub(super) fn standard_choices(&self) -> RoomChoices {
        let standard = RoomChoices::standard(&self.rules);
        self.offer.check(&standard, 0).unwrap_or(standard)
    }

    /// The next of quick_ships; the match rules' own with none, or should the data not play her.
    pub(super) fn quick_choices(&mut self) -> RoomChoices {
        let ships = &self.rules.quick_ships;
        if ships.is_empty() {
            return self.standard_choices();
        }

        let quick = RoomChoices {
            ship: ships[self.rotation % ships.len()].clone(),
            ..RoomChoices::standard(&self.rules)
        };
        self.rotation = self.rotation.wrapping_add(1);
        match self.offer.check(&quick, 0) {
            Ok(checked) => checked,
            Err(why) => {
                self.say(format!("quick ship {} skipped: {why}", quick.ship));
                self.standard_choices()
            }
        }
    }

    /// The server full, told so; closed at once when as many are already waiting to be.
    pub(super) fn accept(&mut self, peer: i32) {
        let most = usize::try_from(self.rules.max_connections).unwrap_or(0);
        if self.connections.len() < most {
            self.connections
                .insert(peer, Connection::new(peer, self.beat));
            return;
        }

        let line = format!(
            "peer {peer} turned away: {} connections already",
            self.connections.len()
        );
        self.say(line);
        if self.full.len() < most {
            let refused = self.codec.encode_refused(Refusal::ServerFull);
            self.send(peer, &refused);
            self.full.insert(peer, self.beat);
        } else {
            held(&self.wire).close(peer);
        }
    }

    /// Its wait begun again when everyone in it watches or no seed is drawn.
    fn start_quick(&mut self, waiting: &mut Room) {
        let players_per_room = usize::try_from(self.rules.players_per_room).unwrap_or(0);
        if waiting.members.len() < players_per_room && self.beat < waiting.starts_at {
            return;
        }

        if waiting.has_players() && !self.may_build(None) {
            return;
        }

        if !waiting.has_players() || !self.begin_match(waiting, None) {
            self.wait_again(waiting);
            self.send_rosters(waiting);
        }
    }

    pub(super) fn wait_again(&self, room: &mut Room) {
        if room.quick {
            room.starts_at = self
                .beat
                .wrapping_add(ServerRules::beats(self.rules.quick_wait));
        }
    }

    pub(super) fn seated(connection: &Connection, rooms: &IndexMap<String, Room>) -> bool {
        let room = connection.room.as_ref().and_then(|code| rooms.get(code));
        room.and_then(|room| room.member_of(connection.peer))
            .is_some_and(|member| !member.watching && !member.gone)
    }

    /// Lets go the ended bakes of rooms closed mid-bake (waited for, on the beat).
    pub(super) fn reap(&mut self) {
        let on_beat = self.bake_on_beat;
        let before = self.orphans.len();
        self.orphans.retain_mut(|orphan| {
            if !on_beat && !orphan.is_done() {
                return true;
            }

            orphan.wait();
            false
        });
        self.bakes -= before - self.orphans.len();
    }

    /// `by` None for a quick game's; false, nothing built, with no seed drawn or no bake begun.
    pub(super) fn begin_match(&mut self, at: &mut Room, by: Option<i32>) -> bool {
        if at.players() > at.choices.seats {
            let line = format!(
                "room {}: {} players for {} seats",
                at.code,
                at.players(),
                at.choices.seats
            );
            self.say(line);
            return false;
        }

        let match_seed = self.seeds.u32();
        if match_seed < 0 {
            self.say(format!("room {}: no match seed drawn", at.code));
            return false;
        }

        let config = match self.offer.config(&at.choices, match_seed) {
            Ok(config) => config,
            Err(why) => {
                self.say(format!("room {}: no match: {why}", at.code));
                return false;
            }
        };
        let heavy = self.rules.heavy_ships.contains(&config.ship.resource_name);
        let most_heavy = usize::try_from(self.rules.max_heavy_rooms).unwrap_or(0);
        if heavy && self.heavy_rooms >= most_heavy {
            let line = format!(
                "room {}: {} heavy rooms on already",
                at.code, self.heavy_rooms
            );
            self.say(line);
            return false;
        }

        at.heavy = heavy;
        if config.choosing().is_none() {
            self.count_build(by);
            at.starts_at = -1;
            self.go(at, Room::warmed(&config));
            return true;
        }

        if self.bakes >= usize::try_from(self.rules.max_bakes).unwrap_or(0) {
            self.say(format!("room {}: {} bakes on already", at.code, self.bakes));
            return false;
        }

        match Baking::begin(&at.code, &config, &self.bake, true) {
            Ok(baking) => at.baking = Some(baking),
            Err(error) => {
                self.say(format!("room {}: no thread to bake on: {error}", at.code));
                return false;
            }
        }

        self.bakes += 1;
        self.count_build(by);
        at.starts_at = -1;
        at.phase = RoomPhase::Starting;
        at.since = self.beat;
        self.say(format!(
            "room {}: baking her sinking · seed {match_seed}",
            at.code
        ));
        true
    }

    /// True when the bake panicked: the room is to be closed.
    fn baked(&mut self, starting: &mut Room) -> bool {
        let on_beat = self.bake_on_beat;
        let Some(baking) = starting
            .baking
            .as_mut()
            .filter(|baking| on_beat || baking.is_done())
        else {
            return false;
        };
        let baked = baking.wait();
        let sim = baking.take_sim();
        starting.baking = None;
        self.bakes -= 1;
        if !baked {
            return true;
        }

        if starting.has_players() {
            self.go(starting, sim.expect("a server's bake warms her sim"));
            return false;
        }

        starting.reopen(self.beat);
        self.wait_again(starting);
        self.say(format!("room {}: nobody left to play", starting.code));
        self.send_rosters(starting);
        false
    }

    fn go(&mut self, at: &mut Room, sim: MatchSim) {
        let config = &Arc::clone(&sim.config);
        let (fast, bonuses) = (at.choices.fast, at.choices.bonuses);
        let profile = self
            .offer
            .profile(&config.bot_tier)
            .expect("the match's bot profile (RoomOffer::check)");
        // Each player bakes the sinking too, checked against this digest (ADR 0118).
        let digest = at.start(
            sim,
            profile,
            &self.net,
            self.beat,
            Some(self.codec.wire.clone()),
        );

        let match_hash = WireCodec::match_hash(config, &self.net);

        let mut players = Vec::new();
        let mut watchers = Vec::new();
        let load_timeout = ServerRules::beats(self.rules.load_timeout);
        for player in &at.members {
            // Its client's bake and build may outlast silence_timeout: held to load_timeout.
            let beat = self.beat;
            if let Some(member) = self.connections.get_mut(&player.peer) {
                member.heard = beat;
                member.loading = true;
                member.load_ends = beat.wrapping_add(load_timeout);
            }

            if player.watching {
                watchers.push(player.name.clone());
            } else {
                players.push(format!("{} seat {}", player.name, player.seat));
            }

            let begin = self.codec.encode_begin(
                config.match_seed,
                player.seat,
                &at.choices,
                &match_hash,
                &digest,
            );
            self.send(player.peer, &begin);
        }

        let pace = if fast { "fast" } else { "paced" };
        let bonuses = if bonuses { "on" } else { "off" };
        let bots_on = if (players.len() as i32) < config.seats {
            " · bots on the rest"
        } else {
            ""
        };
        let watching = if watchers.is_empty() {
            String::new()
        } else {
            format!(" · {} watching", watchers.join(", "))
        };
        let ship = Fleet::name_of(&config.ship);
        let scenario = if at.choices.scenario.is_empty() {
            String::new()
        } else {
            format!(" · {}", at.choices.scenario)
        };
        self.say(format!(
            "room {}: match begins · {ship}{scenario} · seed {} · {} seats · {pace} sinking · bonuses {bonuses} · {}{bots_on}{watching}",
            at.code,
            config.match_seed,
            config.seats,
            players.join(", ")
        ));
        self.send_rosters(at);
    }

    /// start_cooldown for the connection and starts_per_second on the server (alone for `None`).
    pub(super) fn may_build(&mut self, by: Option<i32>) -> bool {
        let cooldown = ServerRules::beats(self.rules.start_cooldown);
        let beat = self.beat;
        if let Some(connection) = by.and_then(|peer| self.connections.get(&peer)) {
            if connection.started >= 0 && beat.wrapping_sub(connection.started) < cooldown {
                return false;
            }
        }

        self.starts.at(beat) < self.rules.starts_per_second
    }

    /// Only once its seed is drawn, as a START refused before that built nothing.
    fn count_build(&mut self, by: Option<i32>) {
        let beat = self.beat;
        self.starts.add(beat);
        if let Some(connection) = by.and_then(|peer| self.connections.get_mut(&peer)) {
            connection.started = beat;
        }
    }

    /// True when its sinking's bake panicked, and it is to be closed.
    pub(super) fn step_room(&mut self, stepped: &mut Room) -> bool {
        // A quick game started here plays its first tick on this beat, as a START's does.
        if stepped.quick && stepped.phase == RoomPhase::Waiting {
            self.start_quick(stepped);
        }

        if stepped.phase == RoomPhase::Starting && self.baked(stepped) {
            return true;
        }

        match stepped.phase {
            RoomPhase::Playing => {
                if !self.loaded(stepped) {
                    return false;
                }

                stepped.step(self.beat);
                if stepped.phase == RoomPhase::Finished {
                    let tick = stepped.host.as_ref().expect("a match over").tick();
                    self.say(format!("room {}: match over at tick {tick}", stepped.code));
                    let text = stepped.transcript.as_ref().expect("its transcript").text();
                    for line in ServerRules::strip_edges(&text).split('\n') {
                        self.say(format!("room {} | {line}", stepped.code));
                    }

                    self.report(stepped, "match");
                }
            }
            RoomPhase::Finished => {
                stepped.step(self.beat);
                let linger = ServerRules::beats(self.rules.finished_linger);
                if self.beat.wrapping_sub(stepped.since) >= linger {
                    stepped.reopen(self.beat);
                    self.wait_again(stepped);
                    if stepped.quick {
                        stepped.choices = self.quick_choices();
                    }

                    self.say(format!("room {}: waiting for its host again", stepped.code));
                    self.send_rosters(stepped);
                    self.events
                        .push(ServerEvent::MatchFinished(stepped.code.clone()));
                }
            }
            RoomPhase::Waiting | RoomPhase::Starting => {}
        }

        false
    }

    /// Every player still there has sent a frame, or load_timeout is over since BEGIN.
    fn loaded(&self, playing: &mut Room) -> bool {
        if !playing.loaded {
            let load_timeout = ServerRules::beats(self.rules.load_timeout);
            let waited = self.beat.wrapping_sub(playing.begun) >= load_timeout;
            playing.loaded = waited
                || playing
                    .members
                    .iter()
                    .filter(|member| !member.gone && !member.watching)
                    .all(|member| {
                        self.connections
                            .get(&member.peer)
                            .is_none_or(|connection| !connection.loading)
                    });
        }

        playing.loaded
    }

    pub(super) fn ping(&mut self, peer: i32) {
        // The stamp travels as a u32: the count wraps with it, or no pong would match.
        self.pings = (self.pings + 1) & 0xFFFF_FFFF;
        let (stamp, beat, now) = (self.pings, self.beat, (self.microseconds)());
        let connection = self.connection(peer);
        connection.ping_stamp = stamp;
        connection.ping_beat = beat;
        connection.ping_usec = now;
        let ping = self.codec.encode_stamp(Kind::Ping, stamp);
        self.send(peer, &ping);
    }

    pub(super) fn pong(&mut self, peer: i32, stamp: i64) {
        let now = (self.microseconds)();
        let connection = self.connection(peer);
        if stamp != connection.ping_stamp {
            return;
        }

        connection.ping_stamp = -1;
        if connection.rtt_ms.len() >= RoomServer::RTT_SAMPLES {
            connection.rtt_ms.pop_front();
        }

        connection
            .rtt_ms
            .push_back((now - connection.ping_usec) as f64 / 1000.0);
    }

    /// Payload bytes, before what a WebSocket frame adds to each.
    pub(super) fn report(&mut self, reported: &Room, about: &str) {
        let ticks = reported.step_usec.len();
        if ticks == 0 {
            return;
        }

        let tick_ms: Vec<f64> = reported
            .step_usec
            .iter()
            .map(|usec| *usec as f64 / 1000.0)
            .collect();
        let head = format!("room {} {about}", reported.code);
        self.say(format!(
            "{head}: {ticks} ticks · tick ms {}",
            spread(tick_ms)
        ));
        let seconds = Ticks::to_seconds(ticks as i32);
        for player in &reported.members {
            let (sent, packets) = {
                let wire = held(&reported.wire);
                let sent = wire.sent_bytes.get(&player.peer).copied().unwrap_or(0);
                (
                    sent,
                    wire.sent_packets.get(&player.peer).copied().unwrap_or(0),
                )
            };
            let rtt = match self.connections.get(&player.peer) {
                Some(connection) if !connection.rtt_ms.is_empty() => {
                    spread(connection.rtt_ms.iter().copied())
                }
                _ => "none".to_string(),
            };
            let place = if player.seat < 0 {
                "watching".to_string()
            } else {
                format!("seat {}", player.seat)
            };
            let gone = if player.gone { " (gone, a bot's)" } else { "" };
            let size = SimText::fixed(sent as f64 / f64::from(packets.max(1)), 0);
            let rate = SimText::fixed(sent as f64 / seconds / 1000.0, 2);
            self.say(format!(
                "{head}: {} {place}{gone} · rtt ms {rtt} · {packets} snapshots of {size} B · {rate} kB/s",
                player.name
            ));
        }
    }

    pub(super) fn enter(&mut self, peer: i32, stage: Stage) {
        let beat = self.beat;
        let connection = self.connection(peer);
        connection.stage = stage;
        connection.since = beat;
        connection.heard = beat;
        connection.loading = false;
        connection.load_ends = -1;
    }

    pub(super) fn refuse(&mut self, peer: i32, reason: Refusal) {
        let refused = self.codec.encode_refused(reason);
        self.send(peer, &refused);
    }

    pub(super) fn send_rosters(&mut self, changed: &Room) {
        for player in changed.present() {
            let mut roster = changed.roster_for(player.peer);
            if changed.starts_at >= 0 && changed.phase == RoomPhase::Waiting {
                roster.starts_in = i64::from(changed.starts_at.wrapping_sub(self.beat).max(0));
            }

            let bytes = self.codec.encode_roster(&roster);
            self.send(player.peer, &bytes);
        }
    }
}

/// "ship steamer · 8 seats · paced · bonuses on · normal".
pub(super) fn described(choices: &RoomChoices) -> String {
    let scenario = if choices.scenario.is_empty() {
        String::new()
    } else {
        format!(" · {}", choices.scenario)
    };
    format!(
        "ship {}{scenario} · {} seats · {} · bonuses {} · {} bots · {}",
        choices.ship,
        choices.seats,
        if choices.fast { "fast" } else { "paced" },
        if choices.bonuses { "on" } else { "off" },
        choices.bot_tier,
        choices.time
    )
}

/// "mean m · p50 a · p95 b · max c".
pub(super) fn spread(values: impl IntoIterator<Item = f64>) -> String {
    let mut sorted: Vec<f64> = values.into_iter().collect();
    sorted.sort_by(f64::total_cmp);
    let total: f64 = sorted.iter().sum();
    let count = sorted.len();
    let at = |share: f64| sorted[((count as f64 * share) as usize).min(count - 1)];
    format!(
        "mean {} · p50 {} · p95 {} · max {}",
        SimText::fixed(total / count as f64, 2),
        SimText::fixed(at(0.5), 2),
        SimText::fixed(at(0.95), 2),
        SimText::fixed(sorted[count - 1], 2)
    )
}
