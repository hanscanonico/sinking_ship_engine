//! The room protocol's packets (SH12), from the Unity port's UntrustedPeersTests (its codec's
//! cases: forged and impossible packets are nothing; the rest are `untrusted_peers`) and our own
//! round trips, in the codec of the default match's `RoomServer::data_hash`.

use net::room_codec::Message;
use net::room_roster::Player;
use net::wire_codec::Kind;
use net::{Refusal, RoomChoices, RoomCodec, RoomRoster, RoomServer, WireCodec};
use sim::sim_rng::SimRng;
use std::sync::Arc;

fn default_codec() -> RoomCodec {
    let rules = Arc::new(crate::room_fixtures::default_rules());
    RoomCodec::new(
        &RoomServer::data_hash(&rules, &crate::room_fixtures::net()).expect("readable data"),
    )
}

fn one_player() -> RoomRoster {
    RoomRoster {
        code: "ABCD".to_string(),
        you: 0,
        players: vec![Player::new("Ada", true, false, false)],
        ..RoomRoster::default()
    }
}

/// A room's choices: the barque's, of so many seats, at a pace, bonuses on or off.
fn chosen(seats: i32, fast: bool, bonuses: bool) -> RoomChoices {
    RoomChoices {
        ship: "barque".to_string(),
        scenario: "barque_coast".to_string(),
        bot_tier: "hard".to_string(),
        seats,
        fast,
        bonuses,
        crowd: false,
        time: "dusk".to_string(),
    }
}

/// A match hash as BEGIN carries it: its first `HASH_BYTES`, hex.
const HASH: &str = "0123456789abcdef";

/// The place of a BEGIN's byte of flags (fast, bonuses, crowd): before its hash and digest.
fn flags_of(begin: &[u8]) -> usize {
    begin.len() - RoomCodec::DIGEST_BYTES - WireCodec::HASH_BYTES - 1
}

fn decoded(codec: &RoomCodec, bytes: &[u8]) -> Message {
    codec.decode(bytes).expect("a message")
}

/// Seeded noise behind a header of this protocol and match, of every kind: each is a message
/// or nothing, and nothing panics.
#[test]
fn random_packets_never_break_the_codecs() {
    let mut codec = default_codec();
    let mut noise = SimRng::new(0);
    noise.set_seed(1701);
    let mut read = 0;
    for _ in 0..3000 {
        let kind = Kind::from_i32(noise.randi_range(0, WireCodec::KIND_COUNT - 1)).unwrap();
        let mut packet = codec.encode_bare(kind);
        let extra = noise.randi_range(0, 40);
        for _ in 0..extra {
            packet.push(noise.randi_range(0, 255) as u8);
        }

        if codec.decode(&packet).is_some() {
            read += 1;
        }

        codec.wire.decode_inputs(&packet, 0);
        codec.wire.decode_snapshot(&packet);
    }

    assert!(read > 0, "some noise happens to read");
}

/// A roster past its players or of a code no room has, a BEGIN past its seats, of none, of a
/// flag there is none of or of a crowd, are nothing (the client's side is RoomClient's).
#[test]
fn a_client_reads_impossible_server_packets_as_nothing() {
    let codec = default_codec();
    let mut roster = one_player();
    assert!(
        codec.decode(&codec.encode_roster(&roster)).is_some(),
        "a roster as a server sends it"
    );
    assert!(
        codec
            .decode(&codec.encode_begin(1, 7, &chosen(8, false, true), HASH, ""))
            .is_some(),
        "and a BEGIN"
    );
    let digest = "ab".repeat(32);
    for fast in [true, false] {
        for bonuses in [true, false] {
            let choices = chosen(8, fast, bonuses);
            let begin = decoded(
                &codec,
                &codec.encode_begin(1701, 7, &choices, HASH, &digest),
            );
            assert_eq!(
                (
                    begin.value,
                    begin.seats,
                    begin.seat,
                    begin.choices,
                    begin.hash.as_str(),
                    begin.text
                ),
                (1701, 8, 7, Some(choices), HASH, digest.clone()),
                "a BEGIN's choices, hash and digest come through"
            );
        }
    }

    roster.you = 1;
    let past_you = codec.encode_roster(&roster);
    roster.you = 0;
    roster.code = "AB1D".to_string();
    let bad_code = codec.encode_roster(&roster);
    let past_seats = codec.encode_begin(1, 8, &chosen(8, false, true), HASH, "");
    let no_seats = codec.encode_begin(1, -1, &chosen(0, false, true), HASH, "");
    let mut no_flag = codec.encode_begin(1, 0, &chosen(8, false, true), HASH, "");
    let at = flags_of(&no_flag);
    no_flag[at] |= 8;
    let mut crowd = chosen(8, false, true);
    crowd.crowd = true;
    let crowded = codec.encode_begin(1, 0, &crowd, HASH, "");
    roster.choices = crowd;
    let crowded_roster = codec.encode_roster(&roster);
    for bytes in [
        past_you,
        bad_code,
        past_seats,
        no_seats,
        no_flag,
        crowded,
        crowded_roster,
    ] {
        assert_eq!(codec.decode(&bytes), None);
    }
}

/// Watching on the wire (#611): WATCH carries the sender's word, a roster marks who watches,
/// and a BEGIN gives a watcher no seat; a WATCH saying neither is nothing.
#[test]
fn watching_round_trips() {
    let codec = default_codec();
    for on in [true, false] {
        let watch = decoded(&codec, &codec.encode_watch(on));
        assert_eq!((watch.kind, watch.value), (Kind::Watch, i64::from(on)));
    }

    let mut neither = codec.encode_watch(true);
    *neither.last_mut().unwrap() = 2;
    assert_eq!(codec.decode(&neither), None, "a WATCH neither on nor off");
    let mut roster = one_player();
    roster.you = 1;
    roster.players.push(Player::new("Bea", false, false, true));
    let read = decoded(&codec, &codec.encode_roster(&roster))
        .roster
        .unwrap();
    assert_eq!(
        [read.players[0].watching, read.players[1].watching],
        [false, true]
    );
    assert!(read.you_watch());
    assert_eq!(read.seated().len(), 1, "the watcher is no seat");
    let begin = decoded(
        &codec,
        &codec.encode_begin(1701, -1, &chosen(8, false, true), HASH, ""),
    );
    assert_eq!(
        (begin.value, begin.seats, begin.seat),
        (1701, 8, -1),
        "a BEGIN with no seat"
    );
}

/// Quick games on the wire: QUICK carries nothing, and a roster says whether its room is a
/// quick game and how long it waits yet; a wait on a room that is none is nothing.
#[test]
fn a_quick_games_roster_comes_through() {
    let codec = default_codec();
    let quick = decoded(&codec, &codec.encode_bare(Kind::Quick));
    assert_eq!(quick.kind, Kind::Quick);
    let mut roster = one_player();
    roster.quick = true;
    roster.starts_in = 300;
    let read = decoded(&codec, &codec.encode_roster(&roster))
        .roster
        .unwrap();
    assert!(read.quick);
    assert_eq!(read.starts_in, 300);
    roster.quick = false;
    assert_eq!(
        codec.decode(&codec.encode_roster(&roster)),
        None,
        "a wait for no quick game"
    );
    roster.starts_in = 0;
    assert!(
        !decoded(&codec, &codec.encode_roster(&roster))
            .roster
            .unwrap()
            .quick
    );
}

/// ShortUnknownAndServerOnlyPacketsAreTurnedAway's packets, as the codec reads them: one cut
/// short, one a byte too long, one of no kind and a JOIN of a byte past ASCII are nothing.
#[test]
fn short_long_kindless_and_unprintable_packets_are_nothing() {
    let codec = default_codec();
    let join = codec.encode_join("ABCD");
    let cut_short = join[..join.len() - 2].to_vec();
    let mut too_long = codec.encode_bare(Kind::Create);
    too_long.push(0);
    let mut no_kind = codec.encode_bare(Kind::Create);
    no_kind[1 + WireCodec::HASH_BYTES] = WireCodec::KIND_COUNT as u8;
    let mut not_ascii = join.clone();
    *not_ascii.last_mut().unwrap() = 0xC3;
    for (bytes, said) in [
        (cut_short, "cut short"),
        (too_long, "too long"),
        (no_kind, "of no kind"),
        (not_ascii, "not ASCII"),
        (codec.encode_hello("Ada\n"), "a name of a control character"),
        (Vec::new(), "empty"),
        (vec![WireCodec::PROTOCOL_VERSION as u8], "an opening alone"),
    ] {
        assert_eq!(codec.decode(&bytes), None, "{said}");
    }

    assert_eq!(decoded(&codec, &join).text, "ABCD", "the JOIN itself reads");
}

/// Ours: another version's or another match's packet is nothing to this codec.
#[test]
fn another_version_or_match_is_nothing() {
    let codec = default_codec();
    let hello = codec.encode_hello("Ada");
    assert_eq!(decoded(&codec, &hello).text, "Ada");
    let mut newer = hello.clone();
    newer[0] += 1;
    assert_eq!(codec.decode(&newer), None, "another protocol");
    let other = RoomCodec::new("fedcba9876543210");
    assert_eq!(other.decode(&hello), None, "another match's data");
}

/// Ours: every message the protocol has, through and back.
#[test]
fn every_message_round_trips() {
    let codec = default_codec();
    for kind in [
        Kind::Welcome,
        Kind::Create,
        Kind::Leave,
        Kind::Start,
        Kind::Quick,
    ] {
        assert_eq!(
            decoded(&codec, &codec.encode_bare(kind)),
            Message::new(kind)
        );
    }

    let hello = decoded(&codec, &codec.encode_hello("Mary-Jo O'Neil"));
    assert_eq!(
        (hello.kind, hello.text),
        (Kind::Hello, "Mary-Jo O'Neil".to_string())
    );
    let join = decoded(&codec, &codec.encode_join("wxyz"));
    assert_eq!(
        (join.kind, join.text),
        (Kind::Join, "wxyz".to_string()),
        "as typed"
    );
    for reason in 0..RoomCodec::REFUSAL_COUNT {
        let mut bytes = codec.encode_refused(Refusal::Busy);
        *bytes.last_mut().unwrap() = reason as u8;
        assert_eq!(decoded(&codec, &bytes).value, i64::from(reason));
    }

    let refused = decoded(&codec, &codec.encode_refused(Refusal::NoPlayers));
    assert_eq!((refused.kind, refused.value), (Kind::Refused, 17));
    let mut past = codec.encode_refused(Refusal::NoPlayers);
    *past.last_mut().unwrap() = RoomCodec::REFUSAL_COUNT as u8;
    assert_eq!(codec.decode(&past), None, "a refusal there is none of");
    for (kind, stamp, read) in [
        (Kind::Ping, 7, 7),
        (Kind::Pong, 0xFFFF_FFFF, 0xFFFF_FFFF),
        (Kind::Ping, 0x1_0000_0002, 2),
    ] {
        let message = decoded(&codec, &codec.encode_stamp(kind, stamp));
        assert_eq!(
            (message.kind, message.value),
            (kind, read),
            "a stamp wraps at 32 bits"
        );
    }

    let begin = decoded(
        &codec,
        &codec.encode_begin(-1, 3, &chosen(4, true, false), HASH, ""),
    );
    assert_eq!(
        (begin.value, begin.seats, begin.seat, begin.text),
        (0xFFFF_FFFF, 4, 3, String::new()),
        "no digest for a match with none"
    );
    // CHOICES carries every choice, a crowd too (the server refuses it, not the codec).
    let mut asked = chosen(3, true, false);
    asked.crowd = true;
    let choices = decoded(&codec, &codec.encode_choices(&asked));
    assert_eq!(
        (choices.kind, choices.choices),
        (Kind::Choices, Some(asked))
    );
    let unmade = RoomChoices::default();
    assert_eq!(
        decoded(&codec, &codec.encode_choices(&unmade)).choices,
        Some(unmade),
        "every choice unmade"
    );
    // The reference's TIMELINE, a section and its bytes behind its kind, is no message here.
    let mut timeline = codec.wire.header(Kind::Timeline);
    timeline.put_u32(5);
    timeline.put_u32(1);
    timeline.put_u8(7);
    assert_eq!(
        codec.decode(&timeline.into_data()),
        None,
        "TIMELINE is read as none"
    );
    let mut roster = one_player();
    roster.playing = true;
    roster.you = -1;
    roster.players.push(Player::new("Bot", false, true, false));
    roster.choices = chosen(5, false, false);
    assert_eq!(
        decoded(&codec, &codec.encode_roster(&roster)).roster,
        Some(roster),
        "nobody's roster, its bot, host and choices told"
    );
}

/// Ours: CHOICES of a name longer than `RoomChoices::NAME_LENGTH`, unprintable, of a flag
/// there is none of, or cut short, is nothing.
#[test]
fn forged_choices_are_nothing() {
    let codec = default_codec();
    let mut long = chosen(4, false, true);
    long.ship = "s".repeat(RoomChoices::NAME_LENGTH + 1);
    let mut longest = long.clone();
    longest.ship.pop();
    assert!(codec.decode(&codec.encode_choices(&longest)).is_some());
    let mut bad_flag = codec.encode_choices(&chosen(4, false, true));
    *bad_flag.last_mut().unwrap() |= 8;
    let mut unprintable = chosen(4, false, true);
    unprintable.scenario = "barque\ncoast".to_string();
    let whole = codec.encode_choices(&chosen(4, false, true));
    for (bytes, said) in [
        (codec.encode_choices(&long), "a name too long"),
        (bad_flag, "a flag there is none of"),
        (codec.encode_choices(&unprintable), "a name unprintable"),
        (whole[..whole.len() - 1].to_vec(), "cut short"),
    ] {
        assert_eq!(codec.decode(&bytes), None, "{said}");
    }
}

/// Ours: REFUSAL_NAMES names each refusal; Version to Timeline end the connection.
#[test]
fn refusals_are_named_and_end_what_they_end() {
    assert_eq!(
        RoomCodec::REFUSAL_NAMES[Refusal::NotReading as usize],
        "NOT_READING"
    );
    assert_eq!(
        RoomCodec::REFUSAL_NAMES[Refusal::NoPlayers as usize],
        "NO_PLAYERS"
    );
    assert_eq!(
        RoomCodec::REFUSAL_NAMES[Refusal::Choices as usize],
        "CHOICES"
    );
    assert_eq!(
        RoomCodec::REFUSAL_NAMES.len(),
        RoomCodec::REFUSAL_COUNT as usize
    );
    assert!(!RoomCodec::ends_connection(Refusal::Choices as i64));
    assert!(RoomCodec::ends_connection(Refusal::Version as i64));
    assert!(RoomCodec::ends_connection(Refusal::Timeline as i64));
    assert!(!RoomCodec::ends_connection(Refusal::ServerFull as i64));
    assert!(!RoomCodec::ends_connection(Refusal::Busy as i64));
}

/// RoomCodesAreUniqueAndCaseInsensitive's typing, as the codec reads it: any case, trimmed.
#[test]
fn a_code_is_read_in_any_case() {
    for typed in ["abcd", " Abcd ", "ABCD", "\tabCD\n"] {
        assert_eq!(RoomCodec::normalize_code(typed), "ABCD", "{typed:?}");
    }

    for typed in ["", "ABC", "ABCDE", "AB1D", "ABIO", "AB D", "ABCé"] {
        assert_eq!(RoomCodec::normalize_code(typed), "", "{typed:?}");
    }
}
