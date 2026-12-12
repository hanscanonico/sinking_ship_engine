//! RoomsTests (from the Godot test_rooms.gd): four-letter codes, unique, read in any case and
//! drawn apart from the match seeds; the host starts the match and bots take the empty seats
//! (D10); a player who goes leaves their seat to a bot; a full room refuses a join.

// A match sinks at the pace the server says, and has bonuses as it says, its players' too; and a
// finished match is let go, its room waiting for its host again. Over loopbacks, as RoomClients
// a menu would drive.

use crate::common::{self, scenario_of};
use crate::room_fixtures::{flat_rules, with, Made, RoomFixtures, LETTERS_SEED, SEED, SERVER_PEER};
use net::shared_source::held;
use net::{ClientState, Draws, Refusal, Room, RoomCodec, RoomPhase, SeededDraws, Transport};
use shoal_net::NoWire;
use sim::input_frame::InputFrame;
use sim::input_source::{IdleSource, InputSource};
use sim::sim_rng::SimRng;
use sim::snapshot_field::field;
use sim::ticks::Ticks;
use sim::vec2i::Vec2i;
use std::collections::BTreeSet;
use std::sync::Arc;

/// Long enough for every bot to have walked or shoved, the countdown behind them.
const ACTING_BEATS: i32 = 8 * Ticks::RATE;

/// Draws that cannot draw.
struct Failing;

impl Draws for Failing {
    fn below(&mut self, _count: i32) -> i32 {
        -1
    }

    fn u32(&mut self) -> i64 {
        -1
    }
}

/// Draws whose first seed cannot be drawn, and every one after it can.
struct FailingOnce(bool);

impl Draws for FailingOnce {
    fn u32(&mut self) -> i64 {
        if self.0 {
            return 1701;
        }

        self.0 = true;
        -1
    }
}

/// The C# base class: nothing but zeros.
struct Zeros;

impl Draws for Zeros {}

/// A walk to starboard on every tick.
pub struct Walking;

impl InputSource for Walking {
    fn next_frame(&mut self, tick: i32) -> Option<InputFrame> {
        Some(InputFrame::new(
            0,
            tick,
            Vec2i::new(0, InputFrame::AXIS_MAX),
            0,
            0,
        ))
    }
}

/// A seat's last input in a room's match.
pub fn last_input(room: &Room, seat: usize) -> Vec<i32> {
    let host = room.host.as_ref().expect("a match on");
    let seats = common::seats(&host.runner.snapshot);
    field(&seats[seat], "last_input").as_ints().to_vec()
}

/// A seat's place in a room's match.
fn pos_z(room: &Room, seat: usize) -> f64 {
    let host = room.host.as_ref().expect("a match on");
    common::pos(&common::seats(&host.runner.snapshot)[seat]).z
}

/// Whether a seat of a room's match pressed or moved on the tick just stepped.
fn acted(room: &Room, seat: usize) -> bool {
    let last = last_input(room, seat);
    last[0] != 0 || last[1] != 0 || last[3] != 0
}

/// The seats of a room's match that act at least once over so many beats.
fn acting(fixture: &mut RoomFixtures, code: &str, beats: i32) -> BTreeSet<usize> {
    let mut acting = BTreeSet::new();
    for _ in 0..beats {
        fixture.beat(1);
        let room = fixture.server.room_of(code).expect("the room");
        let seats = room
            .host
            .as_ref()
            .expect("a match on")
            .runner
            .sim
            .config
            .seats;
        for seat in 0..seats as usize {
            if acted(room, seat) {
                acting.insert(seat);
            }
        }
    }

    acting
}

fn seat_count(room: &Room) -> i32 {
    room.host
        .as_ref()
        .expect("a match on")
        .runner
        .sim
        .config
        .seats
}

#[test]
fn room_codes_are_unique_and_case_insensitive() {
    let mut fixture = RoomFixtures::new();
    let mut codes = Vec::new();
    for index in 0..10 {
        let creator = fixture.connect_client(&format!("Creator {index}"));
        fixture.beat(1);
        fixture.client(creator).create_room();
        fixture.beat(1);
        let code = fixture.code_of(creator);
        assert_eq!(
            RoomCodec::normalize_code(&code),
            code,
            "{code} is four code letters"
        );
        assert!(!codes.contains(&code), "{code} is no other room's");
        codes.push(code);
    }

    // Drawn again from the same point, the letters meet the first code, taken.
    *held(&fixture.letters) = SeededDraws::new(SimRng::new(LETTERS_SEED));
    let again = fixture.connect_client("Again");
    fixture.beat(1);
    fixture.client(again).create_room();
    fixture.beat(1);
    assert!(
        !codes.contains(&fixture.code_of(again)),
        "a code drawn twice is drawn again"
    );
    assert_eq!(fixture.server.room_count(), 11);
    let first = codes[0].clone();
    let capitalized = format!("{}{}", &first[..1], first[1..].to_lowercase());
    for typed in [first.to_lowercase(), format!(" {capitalized} ")] {
        let joiner = fixture.connect_client("Joiner");
        fixture.beat(1);
        fixture.client(joiner).join_room(&typed);
        fixture.beat(1);
        assert_eq!(
            fixture.client(joiner).state,
            ClientState::Room,
            "{typed} finds the room"
        );
        assert_eq!(fixture.code_of(joiner), first);
    }

    assert_eq!(fixture.server.room_of(&first).unwrap().members.len(), 3);
}

/// The codes of three rooms made and started one after another, and their matches' seeds, on a
/// server drawing seeds from one seed and letters from another.
fn codes_and_seeds(seeds_seed: i64, letters_seed: i64) -> (Vec<String>, Vec<i64>) {
    let rules = with(|rules| rules.starts_per_second = 3);
    let mut fixture = RoomFixtures::of(Some(rules), Some(flat_rules(None)));
    *held(&fixture.seeds) = SeededDraws::new(SimRng::new(seeds_seed));
    *held(&fixture.letters) = SeededDraws::new(SimRng::new(letters_seed));
    let mut codes = Vec::new();
    let mut seeds = Vec::new();
    for _ in 0..3 {
        let creator = fixture.room_of(1)[0];
        fixture.client(creator).start_match();
        fixture.beat(1);
        codes.push(fixture.code_of(creator));
        let room = fixture.room(creator);
        seeds.push(room.host.as_ref().unwrap().runner.sim.config.match_seed);
    }

    (codes, seeds)
}

/// A player is shown every match's seed (BEGIN): were codes drawn from the same generator, a few
/// seeds seen would tell every code to come. Codes follow the letters alone; seeds, the seeds.
#[test]
fn room_codes_follow_their_own_draws_alone() {
    let told = codes_and_seeds(SEED, LETTERS_SEED);
    let other_letters = codes_and_seeds(SEED, LETTERS_SEED + 1);
    let other_seeds = codes_and_seeds(SEED + 1, LETTERS_SEED);
    assert_eq!(
        other_letters.1, told.1,
        "the same seed stream, the same match seeds"
    );
    assert_ne!(other_letters.0, told.0, "and other letters, other codes");
    assert_eq!(other_seeds.0, told.0, "the same letters, the same codes");
    assert_ne!(other_seeds.1, told.1, "whatever the match seeds");
    for code in &told.0 {
        assert_eq!(
            &RoomCodec::normalize_code(code),
            code,
            "{code} is four code letters"
        );
    }
}

/// Draws that always come up the same: the second room's code is never free, and the server
/// gives it up rather than drawing forever.
#[test]
fn a_code_never_free_is_given_up() {
    let mut fixture = RoomFixtures::made(Made {
        codes: Some(Box::new(Zeros)),
        ..Made::default()
    });
    let first = fixture.connect_client("First");
    let second = fixture.connect_client("Second");
    let mark = fixture.mark(second);
    fixture.beat(1);
    fixture.client(first).create_room();
    fixture.beat(1);
    fixture.client(second).create_room();
    fixture.beat(1);
    assert_eq!(fixture.server.room_count(), 1);
    assert_eq!(
        fixture.refusals(second, mark),
        vec![Refusal::Busy as i32],
        "told to try later"
    );
    assert_eq!(fixture.client(second).state, ClientState::Lobby);
    assert!(fixture.logged("no free room code"));
}

/// Draws that cannot draw (secure draws without their bytes) make no room at all.
#[test]
fn no_room_without_a_code_drawn() {
    let mut fixture = RoomFixtures::made(Made {
        codes: Some(Box::new(Failing)),
        ..Made::default()
    });
    let creator = fixture.connect_client("Creator");
    let mark = fixture.mark(creator);
    fixture.beat(1);
    fixture.client(creator).create_room();
    fixture.beat(1);
    assert_eq!(fixture.server.room_count(), 0);
    assert_eq!(fixture.refusals(creator, mark), vec![Refusal::Busy as i32]);
    assert_eq!(fixture.client(creator).state, ClientState::Lobby);
}

/// Nor a match without a seed drawn: its START is refused, and the room waits on.
#[test]
fn no_match_without_a_seed_drawn() {
    let mut fixture = RoomFixtures::made(Made {
        served: Some(flat_rules(None)),
        match_seeds: Some(Box::new(Failing)),
        ..Made::default()
    });
    let host = fixture.room_of(1)[0];
    let mark = fixture.mark(host);
    fixture.client(host).start_match();
    fixture.beat(1);
    assert_eq!(fixture.refusals(host, mark), vec![Refusal::Busy as i32]);
    assert_eq!(fixture.room(host).phase, RoomPhase::Waiting);
    assert_eq!(fixture.client(host).state, ClientState::Room);
}

/// A START whose seed could not be drawn built nothing, so it costs the host none of its
/// start_cooldown: the next START, once a seed comes, begins the match.
#[test]
fn a_seed_not_drawn_costs_no_cooldown() {
    let mut fixture = RoomFixtures::made(Made {
        rules: Some(with(|rules| rules.start_cooldown = 5.0)),
        served: Some(flat_rules(None)),
        match_seeds: Some(Box::new(FailingOnce(false))),
        ..Made::default()
    });
    let host = fixture.room_of(1)[0];
    let mark = fixture.mark(host);
    fixture.client(host).start_match();
    fixture.beat(1);
    assert_eq!(
        fixture.refusals(host, mark),
        vec![Refusal::Busy as i32],
        "no seed the first time"
    );
    fixture.client(host).start_match();
    fixture.beat(1);
    assert_eq!(
        fixture.refusals(host, mark).len(),
        1,
        "the second START is not held to the cooldown"
    );
    assert_eq!(fixture.client(host).state, ClientState::Playing);
}

#[test]
fn empty_seats_are_filled_by_bots() {
    let mut fixture = RoomFixtures::new();
    let players = fixture.room_of(2);
    let marks: Vec<usize> = players.iter().map(|player| fixture.mark(*player)).collect();
    fixture.client(players[0]).start_match();
    fixture.beat(1);
    let seats: Vec<i32> = players
        .iter()
        .zip(&marks)
        .flat_map(|(player, mark)| fixture.begun(*player, *mark))
        .map(|(_, seat)| seat)
        .collect();
    assert_eq!(
        seats,
        vec![0, 1],
        "the players take the first seats, in order"
    );
    let code = fixture.code_of(players[0]);
    let room = fixture.room(players[0]);
    let count = seat_count(room);
    assert_eq!(
        count, fixture.match_rules.seats,
        "the match has all its seats"
    );
    let room = fixture.room(players[0]);
    for seat in 0..count {
        assert_eq!(room.is_bot(seat), seat >= 2, "seat {seat}");
    }

    // The players, loaded, send nothing more: only the bots move.
    fixture.load(&players);
    let acting = acting(&mut fixture, &code, ACTING_BEATS);
    for seat in 0..count as usize {
        assert_eq!(
            acting.contains(&seat),
            seat >= 2,
            "seat {seat} acts only if a bot holds it"
        );
    }
}

#[test]
fn disconnect_hands_the_seat_to_a_bot() {
    let mut fixture = RoomFixtures::new();
    let players = fixture.room_of(2);
    fixture.client(players[0]).start_match();
    fixture.beat(1);
    fixture.load(&players);
    fixture.beat(Ticks::RATE);
    let code = fixture.code_of(players[0]);
    let gone_peer = fixture.peer_of(players[1]);
    let sent = |fixture: &mut RoomFixtures| {
        let room = fixture.server.room_of(&code).unwrap();
        held(&room.wire).sent_packets[&gone_peer]
    };
    let sent_before = sent(&mut fixture);
    fixture.cut(players[1]);
    fixture.beat(1);
    let room = fixture.server.room_of(&code).unwrap();
    assert!(room.is_bot(1), "the seat is a bot's");
    assert!(!room.is_bot(0));
    let roster = fixture.client(players[0]).roster.clone().unwrap();
    assert!(roster.players[1].bot, "the others are told");
    assert!(fixture.logged("left · seat 1 to a bot"));
    let acting = acting(&mut fixture, &code, ACTING_BEATS);
    assert!(acting.contains(&1), "the bot plays the seat");
    assert!(!acting.contains(&0), "the player still here sent nothing");
    assert_eq!(
        sent(&mut fixture),
        sent_before,
        "nothing more is sent to it"
    );
    let room = fixture.server.room_of(&code).unwrap();
    assert_eq!(room.phase, RoomPhase::Playing, "the match plays on");
}

#[test]
fn full_room_refuses_a_join() {
    let mut fixture = RoomFixtures::of(Some(with(|rules| rules.players_per_room = 2)), None);
    let players = fixture.room_of(2);
    let late = fixture.connect_client("Late");
    let mark = fixture.mark(late);
    fixture.beat(1);
    let code = fixture.code_of(players[0]);
    fixture.client(late).join_room(&code);
    fixture.beat(1);
    assert_eq!(fixture.refusals(late, mark), vec![Refusal::RoomFull as i32]);
    assert_eq!(
        fixture.client(late).state,
        ClientState::Lobby,
        "still connected, in no room"
    );
    assert_eq!(fixture.room(players[0]).members.len(), 2);
    assert_eq!(
        fixture
            .client(players[0])
            .roster
            .as_ref()
            .unwrap()
            .players
            .len(),
        2
    );
}

#[test]
fn a_name_taken_in_the_room_gets_a_number() {
    let mut fixture = RoomFixtures::new();
    let host = fixture.connect_client("Bea");
    let twin = fixture.connect_client("bea");
    let third = fixture.connect_client("Bea");
    fixture.beat(1);
    fixture.client(host).create_room();
    fixture.beat(1);
    let code = fixture.code_of(host);
    fixture.client(twin).join_room(&code);
    fixture.beat(1);
    fixture.client(third).join_room(&code);
    fixture.beat(1);
    let roster = fixture.client(host).roster.clone().unwrap();
    let names: Vec<&str> = roster
        .players
        .iter()
        .map(|player| player.name.as_str())
        .collect();
    assert_eq!(
        names,
        vec!["Bea", "bea 2", "Bea 3"],
        "each name the room's own"
    );
    let told = fixture.client(third).roster.clone().unwrap();
    assert_eq!(
        told.players[told.you as usize].name, "Bea 3",
        "and told to its player"
    );
}

#[test]
fn a_numbered_name_fits_the_longest_name() {
    let mut room = Room::new("ABCD", Box::new(NoWire), 0, None);
    room.add(1, "Sixteen letters!", 0);
    assert_eq!(room.free_name("Sixteen letters!", 16), "Sixteen letter 2");
    assert_eq!(room.free_name("Cal", 16), "Cal", "a free name stays itself");
}

/// A roster the server sent before it read the leave is the room's last word to a member gone:
/// the client that left stays out, and a BEGIN on its way plays nothing for it.
#[test]
fn a_room_left_stays_left() {
    let mut fixture = RoomFixtures::new();
    let players = fixture.room_of(2);
    let late = fixture.connect_client("Late");
    fixture.beat(1);
    let code = fixture.code_of(players[0]);
    fixture.client(late).join_room(&code);
    fixture.client(players[1]).leave_room();
    fixture.beat(3);
    assert_eq!(
        fixture.room(players[0]).members.len(),
        2,
        "the server has the leaver out"
    );
    assert_eq!(
        fixture.client(players[1]).state,
        ClientState::Lobby,
        "the leaver stays in the lobby"
    );
    assert!(fixture.client(players[1]).roster.is_none(), "in no room");
}

#[test]
fn a_match_begun_after_leaving_is_not_played() {
    let mut fixture = RoomFixtures::of(None, Some(flat_rules(None)));
    let players = fixture.room_of(2);
    let mark = fixture.mark(players[1]);
    fixture.client(players[0]).start_match();
    fixture.client(players[1]).leave_room();
    fixture.beat(3);
    assert_eq!(
        fixture.room(players[0]).phase,
        RoomPhase::Playing,
        "the match began"
    );
    assert_eq!(
        fixture.client(players[1]).state,
        ClientState::Lobby,
        "a BEGIN on its way takes it nowhere"
    );
    assert!(fixture.client(players[1]).roster.is_none(), "nor a roster");
    assert!(
        fixture.begun(players[1], mark).is_empty(),
        "and it begins no match"
    );
}

/// A roster of the room left that comes after a join elsewhere is not the room joined.
#[test]
fn a_join_takes_only_its_own_room() {
    let mut fixture = RoomFixtures::new();
    let first = fixture.room_of(2);
    let second = fixture.room_of(1);
    let late = fixture.connect_client("Late");
    fixture.beat(1);
    let first_code = fixture.code_of(first[0]);
    let second_code = fixture.code_of(second[0]);
    fixture.client(late).join_room(&first_code);
    fixture.client(first[1]).leave_room();
    fixture
        .client(first[1])
        .join_room(&second_code.to_lowercase());
    fixture.beat(3);
    assert_eq!(fixture.client(first[1]).state, ClientState::Room);
    assert_eq!(
        fixture.code_of(first[1]),
        second_code,
        "in the room it joined"
    );
    assert_eq!(
        fixture
            .client(first[1])
            .roster
            .as_ref()
            .unwrap()
            .players
            .len(),
        2
    );
}

/// A join the server refuses leaves the client where it was: still its room's member.
#[test]
fn a_join_refused_keeps_the_room() {
    let mut fixture = RoomFixtures::of(None, Some(flat_rules(None)));
    let first = fixture.room_of(2);
    let second = fixture.room_of(1);
    let mark = fixture.mark(first[1]);
    let code = fixture.code_of(second[0]);
    fixture.client(first[1]).join_room(&code);
    fixture.beat(1);
    assert_eq!(
        fixture.refusals(first[1], mark),
        vec![Refusal::InRoom as i32]
    );
    fixture.client(first[0]).start_match();
    fixture.beat(1);
    assert_eq!(
        fixture.client(first[1]).state,
        ClientState::Playing,
        "its room's match begins for it"
    );
}

#[test]
fn only_the_host_starts() {
    let mut fixture = RoomFixtures::new();
    let players = fixture.room_of(2);
    let mark = fixture.mark(players[1]);
    fixture.client(players[1]).start_match();
    fixture.beat(1);
    assert_eq!(
        fixture.refusals(players[1], mark),
        vec![Refusal::NotHost as i32]
    );
    assert_eq!(fixture.room(players[0]).phase, RoomPhase::Waiting);
    let roster = fixture.client(players[0]).roster.clone().unwrap();
    assert!(roster.players[0].host, "the creator hosts");
}

#[test]
fn a_joined_match_cannot_be_joined() {
    let mut fixture = RoomFixtures::new();
    let players = fixture.room_of(1);
    fixture.client(players[0]).start_match();
    fixture.beat(1);
    let late = fixture.connect_client("Late");
    let mark = fixture.mark(late);
    fixture.beat(1);
    let code = fixture.code_of(players[0]);
    fixture.client(late).join_room(&code);
    fixture.beat(1);
    assert_eq!(fixture.refusals(late, mark), vec![Refusal::Playing as i32]);
}

/// The match reaches the client as the scene would play it: its own seat moves on its frames,
/// through the room's share of the wire.
#[test]
fn a_client_plays_its_seat_through_the_room() {
    let mut fixture = RoomFixtures::of(None, Some(flat_rules(None)));
    let players = fixture.room_of(1);
    fixture.client(players[0]).start_match();
    fixture.beat(1);
    assert_eq!(
        fixture.client(players[0]).state,
        ClientState::Playing,
        "the match began"
    );
    let mut played = fixture.client(players[0]).play(Some(Box::new(Walking)));
    let start = pos_z(fixture.room(players[0]), 0);
    for _ in 0..2 * Ticks::RATE {
        net::PlayedMatch::step(&mut played);
        fixture.beat(1);
    }

    let room = fixture.room(players[0]);
    assert_eq!(
        last_input(room, 0)[1],
        InputFrame::AXIS_MAX,
        "the host applies its frames"
    );
    let there = pos_z(room, 0);
    assert!(there - start > 1.0, "and moves the seat to starboard");
    let seen = common::pos(&common::seats(played.client.view())[0]).z;
    assert!((seen - there).abs() <= 0.5, "the client sees it there");
}

/// The sim's own (#312): a client plays no bot, the server playing its bots (D11), so its match
/// counts every seat as played, and nothing is built ahead for bots it never runs (ShapeWarmer).
#[test]
fn a_clients_match_counts_every_seat_played() {
    let mut fixture = RoomFixtures::of(
        Some(with(|rules| rules.fast = true)),
        Some(flat_rules(None)),
    );
    let player = fixture.room_of(1)[0];
    let mark = fixture.mark(player);
    fixture.client(player).start_match();
    fixture.beat(1);
    let begun = fixture.begun(player, mark);
    assert_eq!(begun.len(), 1, "the match began");
    assert_eq!(begun[0].0.humans, begun[0].0.seats, "no bot played here");
    let served = fixture
        .room(player)
        .host
        .as_ref()
        .unwrap()
        .runner
        .sim
        .config
        .data_hash();
    assert_eq!(
        begun[0].0.data_hash(),
        served,
        "one match: its data hash the server's"
    );
}

/// The server says the pace (paced as shipped, as a player's local match, or fast) and its
/// player builds the match from what BEGIN said: both ends play the one match.
#[test]
fn a_room_sinks_at_the_servers_pace() {
    let shipped = net::ServerRules::load_default(&common::data_root()).unwrap();
    assert!(!shipped.fast, "a server as shipped plays her paced clock");
    for fast in [true, false] {
        let mut fixture = RoomFixtures::of(
            Some(with(|rules| rules.fast = fast)),
            Some(flat_rules(None)),
        );
        let player = fixture.room_of(1)[0];
        let mark = fixture.mark(player);
        fixture.client(player).start_match();
        fixture.beat(1);
        let begun = fixture.begun(player, mark);
        assert_eq!(begun.len(), 1, "fast {fast}: the match began");
        let clock = if fast {
            fixture.match_rules.fast_clock
        } else {
            fixture.match_rules.sinking.as_ref().unwrap().clock
        };
        let served = Arc::clone(
            &fixture
                .room(player)
                .host
                .as_ref()
                .unwrap()
                .runner
                .sim
                .config,
        );
        assert_eq!(
            served.scenario.clock, clock,
            "fast {fast}: the server's pace"
        );
        assert_eq!(
            begun[0].0.scenario.clock, clock,
            "fast {fast}: the client's, as told"
        );
        assert_eq!(
            begun[0].0.data_hash(),
            served.data_hash(),
            "fast {fast}: one match"
        );
        let pace = if fast { "fast" } else { "paced" };
        assert!(fixture.logged(&format!("{pace} sinking")));
        let mut played = fixture.client(player).play(Some(Box::new(IdleSource)));
        for _ in 0..Ticks::RATE {
            net::PlayedMatch::step(&mut played);
            fixture.beat(1);
        }

        let tick = field(played.client.view(), "tick").as_i32();
        assert!(tick >= Ticks::RATE, "fast {fast}: and played");
    }
}

/// Whether two of a match's shares are the very one, or both none (C#'s `Is.SameAs`).
fn same<T>(one: &Option<Arc<T>>, other: &Option<Arc<T>>) -> bool {
    match (one, other) {
        (Some(one), Some(other)) => Arc::ptr_eq(one, other),
        (None, None) => true,
        _ => false,
    }
}

/// The server says whether its rooms have bonuses (#314), BEGIN carrying it beside the pace: its
/// player builds the match from what BEGIN said, never its own default, so both play one match.
#[test]
fn a_room_has_bonuses_as_the_server_says() {
    let shipped = net::ServerRules::load_default(&common::data_root()).unwrap();
    assert!(shipped.bonuses, "a server as shipped has bonuses");
    assert!(
        flat_rules(None).bonus_rules.is_some(),
        "and its match data bonus rules"
    );
    for bonuses in [true, false] {
        let rules = with(|rules| rules.bonuses = bonuses);
        let mut fixture = RoomFixtures::of(Some(rules), Some(flat_rules(None)));
        let player = fixture.room_of(1)[0];
        let mark = fixture.mark(player);
        fixture.client(player).start_match();
        fixture.beat(1);
        let what = format!("bonuses {}", if bonuses { "on" } else { "off" });
        let begun = fixture.begun(player, mark);
        assert_eq!(begun.len(), 1, "{what}: the match began");
        let rules = if bonuses {
            fixture.match_rules.bonus_rules.clone()
        } else {
            None
        };
        let served = Arc::clone(
            &fixture
                .room(player)
                .host
                .as_ref()
                .unwrap()
                .runner
                .sim
                .config,
        );
        assert!(
            same(&served.bonus_rules, &rules),
            "{what}: the server's match"
        );
        assert!(
            same(&begun[0].0.bonus_rules, &rules),
            "{what}: the client's, as told"
        );
        assert_eq!(
            begun[0].0.data_hash(),
            served.data_hash(),
            "{what}: one match"
        );
        assert!(fixture.logged(&format!("· {what} ·")), "{what}: logged");
    }
}

#[test]
fn the_last_player_leaving_closes_the_room() {
    let mut fixture = RoomFixtures::new();
    let players = fixture.room_of(2);
    let code = fixture.code_of(players[0]);
    fixture.client(players[0]).start_match();
    fixture.beat(1);
    fixture.client(players[0]).leave_room();
    fixture.beat(1);
    assert!(
        fixture.room(players[1]).is_bot(0),
        "the leaver's seat goes to a bot"
    );
    let roster = fixture.client(players[1]).roster.clone().unwrap();
    assert!(roster.players[1].host, "the host's part passes on");
    fixture.cut(players[1]);
    fixture.beat(1);
    assert!(
        fixture.server.room_of(&code).is_none(),
        "nobody is left to play for"
    );
    assert!(fixture.logged(&format!("room {code} closed: everyone left")));
}

#[test]
fn an_idle_room_is_closed() {
    let mut fixture = RoomFixtures::of(Some(with(|rules| rules.idle_room_timeout = 1.0)), None);
    let players = fixture.room_of(1);
    let code = fixture.code_of(players[0]);
    let mark = fixture.mark(players[0]);
    fixture.beat(Ticks::RATE);
    assert!(fixture.server.room_of(&code).is_none());
    assert_eq!(
        fixture.refusals(players[0], mark),
        vec![Refusal::RoomClosed as i32]
    );
    let client = fixture.client(players[0]);
    assert_eq!(
        client.state,
        ClientState::Lobby,
        "back in no room, still connected"
    );
    assert!(client.roster.is_none());
}

/// A match on the flat deck sunk deep at once: every deck under and everyone swimming, the sea
/// settles it whatever the seed.
#[test]
fn a_finished_match_is_let_go() {
    let sunk = scenario_of(&[[0.0, 0.0, 0.0, 0.0], [1.0, 10.0, 0.0, 0.0]]);
    let rules = with(|rules| rules.finished_linger = 0.5);
    let mut fixture = RoomFixtures::of(Some(rules), Some(flat_rules(Some(sunk))));
    let players = fixture.room_of(1);
    let code = fixture.code_of(players[0]);
    fixture.client(players[0]).start_match();
    fixture.beat(1);
    fixture.load(&players);
    let mut beats = 0;
    while fixture.room(players[0]).phase == RoomPhase::Playing && beats < 120 * Ticks::RATE {
        fixture.beat(1);
        beats += 1;
    }

    assert_eq!(
        fixture.room(players[0]).phase,
        RoomPhase::Finished,
        "the match ended"
    );
    assert!(
        fixture.logged(&format!("room {code} | ")),
        "its transcript is logged"
    );
    assert!(fixture.logged("tick ms mean"), "with its tick time");
    fixture.beat(Ticks::RATE);
    assert_eq!(fixture.finished, vec![code.clone()], "and it is let go");
    let room = fixture.server.room_of(&code).unwrap();
    assert_eq!(
        room.phase,
        RoomPhase::Waiting,
        "the room waits for its host again"
    );
    assert!(room.host.is_none());
    let client = fixture.client(players[0]);
    assert!(
        !client.roster.as_ref().unwrap().playing,
        "the player is told"
    );
    assert_eq!(client.state, ClientState::Room);
}

/// A member who watches takes no seat (GLOSSARY: Watch): the players take the first seats in the
/// order they joined, bots behind them, and the watcher is told the match with no seat.
#[test]
fn a_watcher_takes_no_seat() {
    let mut fixture = RoomFixtures::new();
    let players = fixture.room_of(3);
    fixture.client(players[1]).watch(true);
    fixture.beat(1);
    let roster = fixture.client(players[0]).roster.clone().unwrap();
    assert!(roster.players[1].watching, "the room is told who watches");
    assert!(!roster.players[0].watching);
    let marks: Vec<usize> = players.iter().map(|player| fixture.mark(*player)).collect();
    fixture.client(players[0]).start_match();
    fixture.beat(1);
    let seats: Vec<i32> = players
        .iter()
        .zip(&marks)
        .flat_map(|(player, mark)| fixture.begun(*player, *mark))
        .map(|(_, seat)| seat)
        .collect();
    assert_eq!(
        seats,
        vec![0, -1, 1],
        "the watcher has none, the next player seat 1"
    );
    let room = fixture.room(players[0]);
    for seat in 0..seat_count(room) {
        assert_eq!(room.is_bot(seat), seat >= 2, "seat {seat}");
    }

    assert_eq!(
        fixture.client(players[1]).state,
        ClientState::Playing,
        "the watcher has the match"
    );
    assert!(
        fixture.logged("· Player 1 watching"),
        "the log says who watches"
    );
}

/// A watcher who goes mid-match had no seat to hand a bot: it leaves the roster at once, and
/// each of the others still finds itself in it.
#[test]
fn a_watcher_who_goes_leaves_the_roster() {
    let mut fixture = RoomFixtures::new();
    let players = fixture.room_of(3);
    fixture.client(players[1]).watch(true);
    fixture.beat(1);
    fixture.client(players[0]).start_match();
    fixture.beat(Ticks::RATE);
    fixture.cut(players[1]);
    fixture.beat(3);
    for index in [0, 2] {
        let roster = fixture.client(players[index]).roster.clone().unwrap();
        assert_eq!(
            roster.players.len(),
            2,
            "player {index} is told the watcher went"
        );
        for player in &roster.players {
            assert!(!player.watching, "player {index} sees nobody watching");
        }

        let you = &roster.players[roster.you as usize];
        assert_eq!(you.name, format!("Player {index}"), "player {index}");
    }
}

/// A match needs a player: with everyone in the room watching, START is refused, and once the
/// match is on nobody changes whether they watch.
#[test]
fn only_watchers_cannot_start() {
    let mut fixture = RoomFixtures::new();
    let players = fixture.room_of(2);
    let mark = fixture.mark(players[0]);
    for player in &players {
        fixture.client(*player).watch(true);
    }

    fixture.beat(1);
    fixture.client(players[0]).start_match();
    fixture.beat(1);
    assert_eq!(
        fixture.refusals(players[0], mark),
        vec![Refusal::NoPlayers as i32]
    );
    assert_eq!(fixture.room(players[0]).phase, RoomPhase::Waiting);
    fixture.client(players[1]).watch(false);
    fixture.beat(1);
    fixture.client(players[0]).start_match();
    fixture.beat(1);
    assert_eq!(
        fixture.room(players[0]).phase,
        RoomPhase::Playing,
        "a player is enough"
    );
    fixture.client(players[0]).watch(false);
    fixture.beat(1);
    assert_eq!(
        fixture.refusals(players[0], mark),
        vec![Refusal::NoPlayers as i32, Refusal::Playing as i32]
    );
}

/// A watcher's client follows the match the player plays, and nothing it sends (frames claiming
/// the player's seat or the one it would have had) reaches a seat.
#[test]
fn a_watcher_sees_the_match_and_plays_no_seat() {
    let mut fixture = RoomFixtures::of(None, Some(flat_rules(None)));
    let players = fixture.room_of(2);
    fixture.client(players[1]).watch(true);
    fixture.beat(1);
    fixture.client(players[0]).start_match();
    fixture.beat(1);
    let mut played = fixture.client(players[0]).play(Some(Box::new(Walking)));
    let mut watched = fixture.client(players[1]).play(None);
    assert_eq!(watched.client.seat, -1, "the watcher's client has no seat");
    let wire = fixture.codec.wire.clone();
    let start = pos_z(fixture.room(players[0]), 0);
    let watcher_end = fixture.end_of(players[1]);
    for _ in 0..2 * Ticks::RATE {
        let tick = fixture.room(players[0]).host.as_ref().unwrap().tick();
        for seat in [0, 1] {
            let frame = InputFrame::new(seat, tick, Vec2i::new(InputFrame::AXIS_MAX, 0), 0, 0);
            held(&watcher_end).send(SERVER_PEER, &wire.encode_inputs(&[frame]));
        }

        net::PlayedMatch::step(&mut played);
        net::PlayedMatch::step(&mut watched);
        fixture.beat(1);
    }

    let room = fixture.room(players[0]);
    assert_eq!(
        last_input(room, 0)[0],
        0,
        "the watcher's frames moved nothing"
    );
    assert_eq!(
        last_input(room, 0)[1],
        InputFrame::AXIS_MAX,
        "the player's did"
    );
    let there = pos_z(room, 0);
    assert!(there - start > 1.0);
    let seen = common::pos(&common::seats(watched.client.view())[0]).z;
    assert!((seen - there).abs() <= 0.5, "the watcher sees it there");
    assert_eq!(fixture.server.connection_count(), 2, "nobody was cut off");
}

/// A room whose step panics is closed, its members told ROOM_CLOSED, and the server's other
/// matches play on.
#[test]
fn a_room_that_panics_is_closed_and_the_others_play_on() {
    let mut fixture = RoomFixtures::new();
    let broken = fixture.room_of(1)[0];
    let other = fixture.room_of(1)[0];
    for player in [broken, other] {
        fixture.client(player).start_match();
    }

    fixture.beat(1);
    fixture.load(&[broken, other]);
    fixture.beat(2);
    let code = fixture.code_of(broken);
    let tick = |fixture: &mut RoomFixtures| fixture.room(other).host.as_ref().unwrap().tick();
    let before = tick(&mut fixture);
    assert!(before > 0, "both matches step");

    let mark = fixture.mark(broken);
    fixture.room(broken).host = None;
    fixture.beat(2);
    assert!(
        fixture.server.room_of(&code).is_none(),
        "the broken room closed"
    );
    assert_eq!(
        fixture.refusals(broken, mark),
        vec![Refusal::RoomClosed as i32],
        "its player told"
    );
    assert!(fixture.logged(&format!("room {code} closed: it panicked stepping")));
    assert!(tick(&mut fixture) > before, "the other plays on");
    assert_eq!(fixture.room(other).phase, RoomPhase::Playing);
}
