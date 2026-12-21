//! WireCodecTests (from the Godot test_wire_codec.gd); pins are the C# codec's on our snapshots.

use crate::common;
use indexmap::IndexMap;
use net::{NetRules, WireCodec};
use sim::bonus_state::BonusState;
use sim::input_frame::InputFrame;
use sim::match_config::MatchConfig;
use sim::match_sim::MatchSim;
use sim::player_state::Cause;
use sim::sim_event::SimEvent;
use sim::sim_math::SimMath;
use sim::sim_rng::SimRng;
use sim::snapshot_field::{SnapValue, Snapshot};
use sim::vec2::Vec2;
use sim::vec2i::Vec2i;
use sim::vec3::Vec3;
use std::sync::Arc;

const SEED: i64 = 11;

/// What a Vector3's single precision may add to a quantum's rounding, at 50 m.
const VECTOR_ROUNDING: f64 = 4e-6;

/// Digests of `snapshot_bytes_and_what_they_make_are_pinned`'s snapshots and bytes.
const PINNED_PAYLOADS: &str = "c1b3718768fbc7a18bd2b60b3f234d85f824a493463db107be17d725267f0691";
const PINNED_MADE: &str = "52ffda862e0858db804e61977817edf9ccf6f5006be10a25a52650ca85111142";
const PINNED_BYTES: &str = "1100280d7f874ba65b20614bc917108c283df3419a344039de59b2f966c47740";

const PINNED_HASH: &str = "0123456789abcdef";

fn codec(config: &MatchConfig) -> WireCodec {
    WireCodec::new(&config.data_hash())
}

/// The steamer: crates, railings and every seat field there is.
fn config_on(root: &str) -> Arc<MatchConfig> {
    Arc::new(common::config(root, 3, 1, common::layout(root, "steamer")))
}

fn config() -> Arc<MatchConfig> {
    config_on(&common::data_root())
}

fn records(value: &SnapValue) -> &Arc<Vec<Arc<Snapshot>>> {
    value.as_records()
}

struct Scrambler {
    rng: SimRng,
}

impl Scrambler {
    fn new() -> Scrambler {
        Scrambler {
            rng: SimRng::new(SEED),
        }
    }

    /// An event of every shape, two bonuses aboard (#310), every number rolled anew by its type.
    fn scrambled(&mut self, config: &Arc<MatchConfig>) -> Snapshot {
        let mut snapshot = (*MatchSim::create(config).snapshot()).clone();
        let collapse = common::collapse(4.0, "bridge", 3.0);
        let events = vec![
            SimEvent::sinking(9, &collapse, true).to_dict(),
            SimEvent::seat_out(9, 1, 3, Cause::Cold, 2, 0).to_dict(),
            SimEvent::bonus_came(9, 0, 3).to_dict(),
        ];
        snapshot.insert("events".into(), Self::list(events));
        let bonuses = vec![
            BonusState::new(0, 0, 3).to_dict(),
            BonusState::new(2, 0, 11).to_dict(),
        ];
        snapshot.insert("bonuses".into(), Self::list(bonuses));
        assert!(
            !records(&snapshot["props"]).is_empty(),
            "the steamer carries crates"
        );
        assert!(
            !snapshot["railing_hp"].as_amounts().is_empty(),
            "and railings"
        );
        self.record(&snapshot)
    }

    fn list(records: Vec<Snapshot>) -> SnapValue {
        SnapValue::Records(Arc::new(records.into_iter().map(Arc::new).collect()))
    }

    fn record(&mut self, record: &Snapshot) -> Snapshot {
        let mut scrambled = Snapshot::new();
        for (key, value) in record {
            let value = self.value(value);
            scrambled.insert(key.clone(), value);
        }

        scrambled
    }

    fn double(&mut self) -> f64 {
        self.rng.randf_range(-50.0, 50.0)
    }

    fn value(&mut self, value: &SnapValue) -> SnapValue {
        match value {
            SnapValue::Bool(_) => SnapValue::Bool(self.rng.randf() < 0.5),
            SnapValue::Int(_) => SnapValue::Int(self.rng.randi() as i32),
            SnapValue::Long(_) => {
                // Any 64-bit number, the rng's state and the match seed among them.
                let high = i64::from(self.rng.randi());
                let low = i64::from(self.rng.randi());
                SnapValue::Long((high << 32) | low)
            }
            SnapValue::Double(_) => SnapValue::Double(self.double()),
            SnapValue::Vec3(_) => {
                let x = self.double();
                let y = self.double();
                let z = self.double();
                SnapValue::Vec3(Vec3::new(x, y, z))
            }
            SnapValue::Name(_) => SnapValue::Name(format!("deck_{}", self.rng.randi_range(0, 99))),
            SnapValue::Amounts(amounts) => {
                let scrambled = amounts.iter().map(|_| self.double()).collect();
                SnapValue::Amounts(Arc::new(scrambled))
            }
            SnapValue::Ints(ints) => {
                let scrambled = ints.iter().map(|_| self.rng.randi() as i32).collect();
                SnapValue::Ints(Arc::new(scrambled))
            }
            SnapValue::Records(records) => {
                let scrambled = records
                    .iter()
                    .map(|record| Arc::new(self.record(record)))
                    .collect();
                SnapValue::Records(Arc::new(scrambled))
            }
        }
    }
}

/// Every key sent, however deep, received within half its quantum; names what is not.
pub fn within_quantum(sent: &Snapshot, received: &Snapshot, section: &str, path: &str) {
    for (key, value) in sent {
        let at = format!("{path}.{key}");
        let back = received
            .get(key)
            .unwrap_or_else(|| panic!("{at} lost on the wire"));
        let quantum = WireCodec::quantum(section, key);
        assert!(quantum >= 0.0, "{at} is in the codec's tables");
        let nested = ["seats", "props", "bonuses", "events"].contains(&key.as_str());
        match value {
            SnapValue::Records(records) if nested => {
                let backs = back.as_records();
                assert_eq!(backs.len(), records.len(), "{at}");
                for (index, (record, back)) in records.iter().zip(backs.iter()).enumerate() {
                    within_quantum(record, back, key, &format!("{at}[{index}]"));
                }
            }
            SnapValue::Double(_) | SnapValue::Vec3(_) | SnapValue::Amounts(_) => {
                let off = farthest(value, back);
                assert!(
                    off <= (quantum * 0.5) + VECTOR_ROUNDING,
                    "{at} off by {off}"
                );
            }
            _ => assert_eq!(back, value, "{at}"),
        }
    }

    assert_eq!(
        received.len(),
        sent.len(),
        "{path} carries what was sent and nothing else"
    );
}

pub fn farthest(sent: &SnapValue, received: &SnapValue) -> f64 {
    match sent {
        SnapValue::Vec3(vector) => {
            let off = *vector - received.as_vec3();
            off.x.abs().max(off.y.abs().max(off.z.abs()))
        }
        SnapValue::Amounts(amounts) => {
            let back = received.as_amounts();
            if back.len() != amounts.len() {
                return f64::INFINITY;
            }

            amounts
                .iter()
                .zip(back.iter())
                .fold(0.0, |most: f64, (one, other)| most.max((one - other).abs()))
        }
        _ => (sent.as_f64() - received.as_f64()).abs(),
    }
}

#[test]
fn snapshot_round_trip_within_quantum() {
    assert_eq!(WireCodec::quantum("seats", "pos"), 0.001, "1 mm");
    assert_eq!(WireCodec::quantum("seats", "vel"), 0.01, "1 cm/s");
    let degree = WireCodec::quantum("seats", "facing") - SimMath::deg_to_rad(0.01);
    assert!(degree.abs() < 1e-12, "0.01°");
    assert_eq!(WireCodec::quantum("props", "pos"), 0.001, "a crate's 1 mm");
    let config = config();
    let mut codec = codec(&config);
    let mut scrambler = Scrambler::new();
    for _ in 0..5 {
        let sent = scrambler.scrambled(&config);
        let bytes = codec.encode_snapshot(&sent, 41, 44, 2);
        let packet = codec.decode_snapshot(&bytes).expect("the snapshot decodes");
        let ack = [packet.ack, packet.heard, packet.early];
        assert_eq!(ack, [41, 44, 2], "the client's ack");
        within_quantum(&sent, &packet.snapshot, "snapshot", "snapshot");
    }

    // A match carried on the wire continues as the sim would from where it is.
    let mut sim = MatchSim::create(&config);
    let bytes = codec.encode_snapshot(&sim.snapshot(), -1, -1, 0);
    let carried = codec.decode_snapshot(&bytes).unwrap();
    let resumed = MatchSim::from_snapshot(&carried.snapshot, &config);
    assert_eq!(resumed.state.tick, sim.state.tick);
    assert_eq!(
        resumed.state.rng.state(),
        sim.state.rng.state(),
        "the match stream exactly"
    );
}

/// A faster walk must put and make exactly these (#563); on the reference's frozen fleet.
#[test]
fn snapshot_bytes_and_what_they_make_are_pinned() {
    let config = config_on(&common::reference_root());
    let mut sender = codec(&config);
    let mut taker = codec(&config);
    let mut wire = WireCodec::new(PINNED_HASH);
    let mut lines = String::new();
    let mut payloads = String::new();
    let mut made = String::new();
    let mut scrambler = Scrambler::new();
    let mut sent = scrambler.scrambled(&config);
    for round in 0..3 {
        if round == 1 {
            let mut props: Vec<Arc<Snapshot>> = records(&sent["props"]).to_vec();
            props[0] = Arc::new(scrambler.record(&props[0]));
            sent.insert("props".into(), SnapValue::Records(Arc::new(props)));
        }

        let bytes = sender.encode_snapshot(&sent, 41 + round, 44, 2);
        lines.push_str(&WireCodec::hex_encode(&wire.encode_snapshot(
            &sent,
            41 + round,
            44,
            2,
        )));
        lines.push('\n');
        for number in sender.snapshot_numbers(&bytes).unwrap() {
            payloads.push_str(&format!("{number},"));
        }

        let packet = taker.decode_snapshot(&bytes).unwrap();
        made.push_str(&format!(
            "{},{},{},",
            packet.ack, packet.heard, packet.early
        ));
        made.push_str(&common::told(&packet.snapshot));
        made.push('\n');
    }

    let payloads_hash = WireCodec::sha256_text(&payloads);
    let made_hash = WireCodec::sha256_text(&made);
    assert_eq!(payloads_hash, PINNED_PAYLOADS, "the numbers put");
    assert_eq!(made_hash, PINNED_MADE, "the snapshots made of them");
    let bytes_hash = WireCodec::sha256_text(&lines);
    assert_eq!(bytes_hash, PINNED_BYTES, "the bytes they travel as");
}

/// Ours: as the C# codec puts them, but for the version (16) and the held snapshot (ADR 0130).
#[test]
fn the_bytes_are_the_reference_codecs() {
    let codec = WireCodec::new(PINNED_HASH);
    let frames = [
        InputFrame::new(0, 5, Vec2i::new(3, -4), 1, 900),
        InputFrame::new(0, 6, Vec2i::new(-200, 127), 255 + 16, -1),
        InputFrame::new(0, 7, Vec2i::new(0, -127), 9, 65535),
    ];
    let inputs = codec.encode_inputs(&frames);
    let expected = "100123456789abcdef000e010303fc840301817fffff0f0081ffff09";
    assert_eq!(WireCodec::hex_encode(&inputs), expected);
    let far = [InputFrame::new(0, i32::MAX, Vec2i::new(1, 1), 0, 0)];
    let far_bytes = WireCodec::hex_encode(&codec.encode_inputs(&far));
    assert_eq!(far_bytes, "100123456789abcdef00feffffff0f01010101000000");
    let none = WireCodec::hex_encode(&codec.encode_inputs(&[]));
    assert_eq!(none, "100123456789abcdef00000100");
    let decoded = codec.decode_inputs(&inputs, 3);
    let back: Vec<_> = decoded
        .iter()
        .map(|frame| {
            (
                frame.seat,
                frame.tick,
                frame.move_,
                frame.look_yaw,
                frame.buttons,
            )
        })
        .collect();
    let clamped = vec![
        (3, 5, Vec2i::new(3, -4), 900, 1),
        (3, 6, Vec2i::new(-127, 127), 65535, 15),
        (3, 7, Vec2i::new(0, -127), 65535, 9),
    ];
    assert_eq!(back, clamped, "as sent, clamped to the wire's ranges");

    let mut writer = net::wire_codec::Writer::new();
    let numbers = [
        0,
        1,
        -1,
        63,
        -64,
        64,
        300,
        -300,
        i64::MAX,
        i64::MIN,
        i64::from(i32::MIN),
    ];
    for number in numbers {
        writer.put_int(number);
    }
    let varints = "0002017e7f8001d804d704feffffffffffffffff01ffffffffffffffffff01ffffffff0f";
    assert_eq!(WireCodec::hex_encode(&writer.data()), varints);
    let data = writer.data();
    let mut reader = net::wire_codec::Reader::new(&data);
    let read: Vec<i64> = numbers.iter().map(|_| reader.integer()).collect();
    assert_eq!(read, numbers);
    assert!(reader.finished());

    let short = WireCodec::new("abc")
        .header(net::wire_codec::Kind::Ping)
        .data();
    assert_eq!(
        WireCodec::hex_encode(&short),
        "1000000000000000000b",
        "a hash it cannot read is zeros"
    );
    let long = WireCodec::new("ABCDEF0123456789ffff");
    let opening = long.header(net::wire_codec::Kind::Quick).data();
    assert_eq!(
        WireCodec::hex_encode(&opening),
        "10abcdef01234567890f",
        "the hash's first 8 bytes"
    );
}

/// Ours (ADR 0130): told against a snapshot its client holds, it is smaller and makes the same.
#[test]
fn a_snapshot_goes_as_what_changed_since_one_held() {
    let config = config();
    let mut sender = codec(&config);
    let mut taker = codec(&config);
    let mut sim = MatchSim::create(&config);
    let held = sim.state.tick;
    let first = sender.encode_snapshot(&sim.snapshot(), -1, -1, 0);
    taker.decode_snapshot(&first).unwrap();
    assert_eq!(taker.newest_taken(), held);

    sim.step(&vec![None; config.seats as usize]);
    sim.state.props[1].pos = sim.state.props[1].pos + Vec3::new(0.25, 0.0, -0.5);
    let sent = sim.snapshot();
    let whole = WireCodec::new(&config.data_hash()).encode_snapshot(&sent, 3, 4, 1);
    let told = sender.encode_snapshot_from(&sent, 3, 4, 1, held);
    assert!(
        told.len() * 2 < whole.len(),
        "{} of {} bytes",
        told.len(),
        whole.len()
    );
    let made = taker.decode_snapshot(&told).unwrap();
    let from_whole = codec(&config).decode_snapshot(&whole).unwrap();
    assert_eq!((made.ack, made.heard, made.early), (3, 4, 1));
    assert_eq!(
        common::told(&made.snapshot),
        common::told(&from_whole.snapshot)
    );
    assert_eq!(taker.newest_taken(), sim.state.tick);

    let unknown = sender.encode_snapshot_from(&sent, 3, 4, 1, held + 1000);
    assert_eq!(unknown, whole, "a tick never sent: the whole of it");
    let mut stranger = codec(&config);
    assert!(
        stranger.decode_snapshot(&told).is_none(),
        "a client without the base drops it"
    );
}

#[test]
fn a_prop_as_it_was_is_carried_as_the_entry_it_was() {
    let config = config();
    let mut codec = codec(&config);
    let mut sim = MatchSim::create(&config);
    let first = codec.encode_snapshot(&sim.snapshot(), -1, -1, 0);
    let taken = codec.decode_snapshot(&first).unwrap().snapshot;
    sim.state.props[1].pos = sim.state.props[1].pos + Vec3::new(0.25, 0.0, -0.5);
    let sent = sim.snapshot();
    let bytes = codec.encode_snapshot(&sent, -1, -1, 0);
    let fresh = WireCodec::new(&config.data_hash()).encode_snapshot(&sent, -1, -1, 0);
    assert_eq!(bytes, fresh, "as a new codec puts it");
    let again = codec.decode_snapshot(&bytes).unwrap().snapshot;
    within_quantum(&sent, &again, "snapshot", "snapshot");
    let props = records(&again["props"]);
    let before = records(&taken["props"]);
    assert!(props.len() > 2);
    for index in 0..props.len() {
        let same = Arc::ptr_eq(&props[index], &before[index]);
        assert_eq!(
            same,
            index != 1,
            "prop {index} the entry taken before: {same}"
        );
    }
}

/// The codec keeps the railings' hits it last put and took (#410), yet its bytes are a new one's.
#[test]
fn railings_as_they_were_are_carried_as_a_new_codec_carries_them() {
    let config = config();
    let mut codec = codec(&config);
    let mut sim = MatchSim::create(&config);
    assert!(sim.state.railing_hp.len() > 1, "the steamer has railings");
    for round in 0..4 {
        if round == 2 {
            sim.state.railing_hp[1] -= 0.75;
        }

        let sent = sim.snapshot();
        let bytes = codec.encode_snapshot(&sent, -1, -1, 0);
        let fresh_bytes = WireCodec::new(&config.data_hash()).encode_snapshot(&sent, -1, -1, 0);
        assert_eq!(bytes, fresh_bytes, "round {round}");
        let taken = codec.decode_snapshot(&bytes).unwrap().snapshot;
        let fresh = WireCodec::new(&config.data_hash())
            .decode_snapshot(&bytes)
            .unwrap()
            .snapshot;
        assert_eq!(
            taken["railing_hp"], fresh["railing_hp"],
            "round {round} as taken afresh"
        );
        within_quantum(&sent, &taken, "snapshot", "snapshot");
    }
}

#[test]
fn a_field_the_codec_forgets_is_lost_loudly() {
    let config = config();
    let mut codec = codec(&config);
    let mut sent = (*MatchSim::create(&config).snapshot()).clone();
    let mut seats: Vec<Arc<Snapshot>> = records(&sent["seats"]).to_vec();
    let mut seat = (*seats[1]).clone();
    seat.insert("grudge".into(), SnapValue::Int(3));
    seats[1] = Arc::new(seat);
    sent.insert("seats".into(), SnapValue::Records(Arc::new(seats)));
    let bytes = codec.encode_snapshot(&sent, -1, -1, 0);
    assert!(
        codec.pushed.iter().any(|line| line.starts_with("wire:")),
        "the codec says so as it encodes"
    );
    let received = codec.decode_snapshot(&bytes).unwrap().snapshot;
    let seat = &records(&received["seats"])[1];
    assert!(!seat.contains_key("grudge"), "and the field never arrives");
}

#[test]
fn input_redundancy_recovers_a_lost_packet() {
    let codec = codec(&config());
    let mut rng = SimRng::new(SEED);
    let mut played = Vec::new();
    for tick in 20..30 {
        let x = rng.randf_range(-1.0, 1.0);
        let y = rng.randf_range(-1.0, 1.0);
        let look = rng.randi_range(0, InputFrame::YAW_STEPS - 1);
        let buttons = rng.randi_range(0, 15);
        let stick = InputFrame::quantize(Vec2::new(x, y));
        played.push(InputFrame::new(0, tick, stick, buttons, look));
    }

    let redundancy = NetRules::load_default(&common::data_root())
        .unwrap()
        .input_redundancy as usize;
    assert!(redundancy > 1, "each packet repeats frames");

    // One packet per tick, each with the last frames; the one sent at tick 25 is lost.
    let mut heard = IndexMap::new();
    for newest in redundancy - 1..played.len() {
        let frames = &played[newest + 1 - redundancy..=newest];
        let bytes = codec.encode_inputs(frames);
        if played[newest].tick == 25 {
            continue;
        }

        for frame in codec.decode_inputs(&bytes, 2) {
            heard.insert(frame.tick, frame);
        }
    }

    for frame in &played[redundancy - 1..] {
        let got = heard
            .get(&frame.tick)
            .unwrap_or_else(|| panic!("tick {} is heard", frame.tick));
        assert_eq!(got.seat, 2, "for the seat the host reads it as");
        assert_eq!(
            (got.move_, got.look_yaw, got.buttons),
            (frame.move_, frame.look_yaw, frame.buttons),
            "tick {} exactly",
            frame.tick
        );
    }
}

#[test]
fn version_and_data_hash_are_carried() {
    let root = common::data_root();
    let config = config();
    let mut codec = codec(&config);
    let frames = [InputFrame::new(0, 5, Vec2i::new(3, -4), 1, 900)];
    let inputs = codec.encode_inputs(&frames);
    let snapshot = codec.encode_snapshot(&MatchSim::create(&config).snapshot(), 4, 5, 1);
    let version = WireCodec::PROTOCOL_VERSION as u8;
    assert_eq!(inputs[0], version, "the version opens a packet");
    assert_eq!(snapshot[0], version);
    assert_eq!(codec.kind_of(&inputs), net::wire_codec::Kind::Input as i32);
    assert_eq!(
        codec.kind_of(&snapshot),
        net::wire_codec::Kind::Snapshot as i32
    );
    assert_eq!(codec.decode_inputs(&inputs, 0).len(), 1);
    assert!(codec.decode_snapshot(&snapshot).is_some());

    let mut rules = common::rules(&root);
    rules.knockback += 1.0;
    let changed = common::config_with(&root, 3, 1, common::layout(&root, "steamer"), rules);
    let mut other = WireCodec::new(&changed.data_hash());
    assert_eq!(
        other.kind_of(&inputs),
        -1,
        "another match's data is refused"
    );
    assert!(other.decode_inputs(&inputs, 0).is_empty());
    assert!(other.decode_snapshot(&snapshot).is_none());

    for packet in [&inputs, &snapshot] {
        let mut newer = packet.clone();
        newer[0] = version + 1;
        assert_eq!(codec.kind_of(&newer), -1, "another protocol is refused");
    }

    let shortened = &snapshot[..snapshot.len() - 3];
    assert!(
        codec.decode_snapshot(shortened).is_none(),
        "and so is a packet cut short"
    );
}

#[test]
fn partial_seat_list_round_trips() {
    let root = common::data_root();
    let config = Arc::new(common::config(
        &root,
        6,
        1,
        common::layout(&root, "steamer"),
    ));
    let mut codec = codec(&config);
    let mut scrambler = Scrambler::new();
    let mut sent = scrambler.record(&MatchSim::create(&config).snapshot());
    let all = records(&sent["seats"]).clone();
    let some: Vec<Arc<Snapshot>> = [(4, 4), (1, 1), (5, 5)]
        .into_iter()
        .map(|(index, seat)| {
            let mut entry = (*all[index]).clone();
            entry.insert("seat".into(), SnapValue::Int(seat));
            Arc::new(entry)
        })
        .collect();
    sent.insert("seats".into(), SnapValue::Records(Arc::new(some)));
    let bytes = codec.encode_snapshot(&sent, -1, -1, 0);
    let received = codec.decode_snapshot(&bytes).unwrap().snapshot;
    let ids: Vec<i32> = records(&received["seats"])
        .iter()
        .map(|entry| entry["seat"].as_i32())
        .collect();
    assert_eq!(
        ids,
        vec![4, 1, 5],
        "the seats it lists, by id, in its order"
    );
    within_quantum(&sent, &received, "snapshot", "snapshot");
}

/// Any bytes after a good opening decode to a snapshot or none, never a panic (R9).
#[test]
fn random_bytes_never_break_the_codec() {
    let config = config();
    let mut codec = codec(&config);
    let good = codec.encode_snapshot(&MatchSim::create(&config).snapshot(), -1, -1, 0);
    let mut rng = SimRng::new(SEED);
    let from = (1 + WireCodec::HASH_BYTES + 1) as i32;
    for _ in 0..200 {
        let mut spoilt = good.clone();
        for _ in 0..4 {
            let at = rng.randi_range(from, spoilt.len() as i32 - 1) as usize;
            spoilt[at] = rng.randi_range(0, 255) as u8;
        }

        let _ = codec.decode_snapshot(&spoilt);
        let _ = codec.decode_inputs(&spoilt, 0);
    }
}
