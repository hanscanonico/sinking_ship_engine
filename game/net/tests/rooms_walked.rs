//! A server asked at random by players who come and go: what it holds and what they know agree.

use crate::common::scenario_of;
use crate::room_fixtures::{flat_rules, with, Player, RoomFixtures};
use net::{ClientState, RoomPhase, ServerRules};
use sim::match_choices::MatchChoices;
use sim::sim_rng::SimRng;
use std::collections::{BTreeMap, BTreeSet};

const PLAYERS: usize = 6;

struct Walk {
    fixture: RoomFixtures,
    rng: SimRng,
    here: Vec<Player>,
    /// Every room there has been.
    codes: BTreeSet<String>,
    told: Vec<String>,
    seen: BTreeMap<String, i32>,
}

impl Walk {
    fn new(seed: i64) -> Walk {
        let rules = with(|rules: &mut ServerRules| {
            rules.max_rooms = 3;
            rules.room_attempts = 10_000;
            rules.starts_per_second = 100;
            rules.start_cooldown = 0.0;
            rules.quick_wait = 0.5;
            rules.finished_linger = 0.3;
            rules.quick_ships.clear();
        });
        let sunk = scenario_of(&[[0.0, 0.0, 0.0, 0.0], [1.0, 10.0, 0.0, 0.0]]);
        let mut fixture = RoomFixtures::of(Some(rules), Some(flat_rules(Some(sunk))));
        let here = (0..PLAYERS)
            .map(|at| fixture.connect_client(&format!("Player {at}")))
            .collect();
        fixture.beat(1);
        Walk {
            fixture,
            rng: SimRng::new(seed),
            here,
            codes: BTreeSet::new(),
            told: Vec::new(),
            seen: BTreeMap::new(),
        }
    }

    fn roll(&mut self, count: usize) -> usize {
        self.rng.randi_range(0, count as i32 - 1) as usize
    }

    fn step(&mut self) {
        let at = self.roll(PLAYERS);
        let player = self.here[at];
        let ask = self.roll(14);
        self.told.push(format!("player {at} asks {ask}"));
        match ask {
            0 => self.fixture.client(player).create_room(),
            1 => self.fixture.client(player).quick_game(),
            2..=4 => {
                let codes: Vec<String> = self.codes.iter().rev().take(4).cloned().collect();
                let code = match self.roll(codes.len() + 1) {
                    past if past == codes.len() => "ZZZZ".to_string(),
                    known => codes[known].clone(),
                };
                self.fixture.client(player).join_room(&code);
            }
            5..=7 => self.fixture.client(player).start_match(),
            8 => {
                let on = self.roll(2) == 0;
                self.fixture.client(player).watch(on);
            }
            9 => {
                let mut choices = MatchChoices::new();
                choices.seats = self.roll(5) as i32;
                self.fixture.client(player).choose(&choices, "night");
            }
            10 => self.fixture.client(player).leave_room(),
            11 => {
                self.fixture.cut(player);
                self.here[at] = self.fixture.connect_client(&format!("Player {at}"));
                self.fixture.beat(1);
            }
            _ => {}
        }
        // Loaded, a match goes on; not, it waits for them.
        if self.roll(3) > 0 {
            let here = self.here.clone();
            self.fixture.load(&here);
        }
        let beats = [1, 1, 1, 2, 2, 90][self.roll(6)];
        self.fixture.beat(beats);
        self.agrees();
    }

    fn agrees(&mut self) {
        let told = self.told[self.told.len().saturating_sub(20)..].join("\n  ");
        let wrong = self.fixture.said.iter().find(|line| {
            line.contains("panicked") || line.contains("bake failed") || line.contains("silent")
        });
        assert!(wrong.is_none(), "{wrong:?}:\n  {told}");

        let mut rooms: BTreeMap<String, BTreeSet<i32>> = BTreeMap::new();
        for player in self.here.clone() {
            let peer = self.fixture.peer_of(player);
            let client = self.fixture.client(player);
            assert_ne!(client.state, ClientState::Closed, "{told}");
            let Some(roster) = client.roster.clone() else {
                assert_eq!(client.state, ClientState::Lobby, "{told}");
                continue;
            };
            let hosts = roster.players.iter().filter(|each| each.host).count();
            assert_eq!(hosts, 1, "one host in {roster:?}:\n  {told}");
            self.codes.insert(roster.code.clone());
            rooms.entry(roster.code.clone()).or_default().insert(peer);
            let room = self.fixture.server.room_of(&roster.code);
            let room = room.unwrap_or_else(|| panic!("no room {}:\n  {told}", roster.code));
            assert_eq!(
                roster.you_host(),
                room.host_peer() == peer,
                "who hosts {}:\n  {told}",
                room.code
            );
            let playing = matches!(room.phase, RoomPhase::Playing | RoomPhase::Finished);
            assert_eq!(roster.playing, playing, "{:?}:\n  {told}", room.phase);
            *self
                .seen
                .entry(format!("{:?}, quick {}", room.phase, room.quick))
                .or_default() += 1;
        }

        assert_eq!(
            self.fixture.server.room_count() as usize,
            rooms.len(),
            "a room nobody knows:\n  {told}"
        );
        for (code, known) in &rooms {
            let room = self.fixture.server.room_of(code).expect("asked above");
            let held: BTreeSet<i32> = room.present().iter().map(|member| member.peer).collect();
            assert_eq!(&held, known, "who is in {code}:\n  {told}");
            assert!(room.players() <= room.choices.seats, "{told}");
        }
        assert_eq!(
            self.fixture.server.connection_count() as usize,
            PLAYERS,
            "{told}"
        );
    }
}

#[test]
fn the_server_and_its_players_agree_whatever_is_asked() {
    let mut seen: BTreeMap<String, i32> = BTreeMap::new();
    for seed in 0..10 {
        let mut walk = Walk::new(seed);
        for _ in 0..400 {
            walk.step();
        }
        for player in walk.here.clone() {
            walk.fixture.cut(player);
        }
        walk.fixture.beat(2);
        let server = &walk.fixture.server;
        let left = (
            server.room_count(),
            server.connection_count(),
            server.bake_count(),
        );
        assert_eq!(left, (0, 0, 0), "nothing held once all are gone");
        for (phase, count) in walk.seen {
            *seen.entry(phase).or_default() += count;
        }
    }
    assert_eq!(seen.len(), 6, "waiting, playing and finished: {seen:?}");
}
