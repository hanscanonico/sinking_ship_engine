//! PredictionTests (from the Godot test_prediction.gd): the client (D11). Over a wire 120 ms
//! long each way, jittered and lossy, it moves its seat on the tick its input is pressed, and
//! after a shove it could not foresee comes back to the host's answer; offline it is the host.

use crate::common::{self, lock, pos, scripted, seats, Scripted};
use indexmap::IndexMap;
use net::{
    ContactWatch, LoopbackMatch, LoopbackTransport, MatchClient, NetClock, NetConditions, NetRules,
    PlayedMatch, Reconciled, Transport, WireCodec,
};
use sim::input_frame::InputFrame;
use sim::input_source::{IdleSource, InputSource};
use sim::match_config::MatchConfig;
use sim::match_sim::MatchSim;
use sim::seed_streams::SeedStreams;
use sim::sim_event::{EventKind, SimEvent};
use sim::sim_math::SimMath;
use sim::snapshot_field::{field, SnapValue, Snapshot};
use sim::ticks::Ticks;
use sim::vec2::Vec2;
use sim::vec3::Vec3;
use std::sync::{Arc, Mutex};

const LAG: &str = "latency:120,jitter:20,loss:5";

/// How near a prediction must come to the host's answer for the same tick: a few quanta of the
/// snapshot it started from, grown over the ticks re-run from it.
const AGREE_M: f64 = 0.01;

/// Beats for the client's lead to settle before a test looks.
const SETTLE: i32 = 2 * Ticks::RATE;

/// The flat deck's starboard railing, along z 4 from the stern at x -15 to x 2.
const STARBOARD_SPAN: usize = 2;

type Ticked = IndexMap<i32, Vec3>;

fn idle() -> Box<dyn InputSource> {
    Box::new(IdleSource)
}

/// Two seats on the flat deck at the spawns (in an order the match's stream picks), the client
/// playing seat 0 through mine and the host seat 1 through theirs, over a lag, by some rules.
fn played(
    spawns: &[Vec3],
    mine: Box<dyn InputSource>,
    theirs: Box<dyn InputSource>,
    lag: &str,
    rules: Option<NetRules>,
) -> LoopbackMatch {
    let mut layout = common::layout(&common::data_root(), "flat_deck");
    layout.spawns = spawns.to_vec();
    let config = Arc::new(common::match_config(2, None, 3, Some(layout)));
    loopback(&config, mine, theirs, lag, rules)
}

fn loopback(
    config: &Arc<MatchConfig>,
    mine: Box<dyn InputSource>,
    theirs: Box<dyn InputSource>,
    lag: &str,
    rules: Option<NetRules>,
) -> LoopbackMatch {
    let rules = rules.unwrap_or_else(common::net_rules);
    let conditions = NetConditions::parse(lag).expect("conditions");
    LoopbackMatch::new(
        config,
        &rules,
        conditions,
        0,
        Some(mine),
        vec![None, Some(theirs)],
        None,
        None,
    )
}

fn own(played: &LoopbackMatch) -> Vec3 {
    pos(&seats(played.client.view())[0])
}

fn host_seat(played: &LoopbackMatch, seat: usize) -> Arc<Snapshot> {
    Arc::clone(&seats(&played.host.runner.snapshot)[seat])
}

fn view_tick(played: &LoopbackMatch) -> i32 {
    field(played.client.view(), "tick").as_i32()
}

/// Steps a match some beats, noting per tick the client's first prediction of seat 0 and the
/// host's answer; returns the events the client's view reached.
fn play(
    played: &mut LoopbackMatch,
    beats: i32,
    mut predicted: Option<&mut Ticked>,
    mut authority: Option<&mut Ticked>,
) -> Vec<SimEvent> {
    let mut events = Vec::new();
    for _ in 0..beats {
        events.extend(played.step());
        let tick = view_tick(played);
        if let Some(predicted) = predicted.as_deref_mut() {
            if !predicted.contains_key(&tick) {
                predicted.insert(tick, own(played));
            }
        }

        if let Some(authority) = authority.as_deref_mut() {
            authority.insert(played.host.tick(), pos(&host_seat(played, 0)));
        }
    }

    events
}

/// The farthest a prediction of a tick from some on was from the host's answer for it.
fn farthest(predicted: &Ticked, authority: &Ticked, from: i32) -> (f64, i32) {
    let mut farthest: f64 = 0.0;
    let mut compared = 0;
    for (tick, at) in predicted {
        if *tick < from {
            continue;
        }

        if let Some(there) = authority.get(tick) {
            compared += 1;
            farthest = farthest.max(at.distance_to(*there));
        }
    }

    (farthest, compared)
}

fn steer(seat: &Arc<Mutex<Scripted>>, change: impl FnOnce(&mut Scripted)) {
    change(&mut lock(seat));
}

#[test]
fn local_input_moves_on_the_same_tick() {
    let (mine, source) = scripted(0);
    let spawns = [Vec3::new(-5.0, 0.0, 0.0), Vec3::new(5.0, 0.0, 0.0)];
    let mut played = played(&spawns, source, idle(), LAG, None);
    play(&mut played, SETTLE, None, None);
    let before = own(&played);
    let lead = view_tick(&played) - played.host.tick();
    assert!(
        lead > Ticks::from_seconds(0.12),
        "the client runs more than a one-way trip ahead: {lead}"
    );
    steer(&mine, |mine| mine.stick = Vec2::new(1.0, 0.0));
    played.step();
    assert_ne!(
        own(&played),
        before,
        "the seat moves on the beat the stick is pushed"
    );
    assert_eq!(
        field(&host_seat(&played, 0), "vel").as_vec3(),
        Vec3::ZERO,
        "long before the host has heard of it"
    );
}

/// The other seat stands within reach but out of touch of the walk, so the prediction is seldom
/// trusted as it stands: snapshot after snapshot resets it and re-runs the walk.
#[test]
fn prediction_matches_authority_without_contact() {
    let (mine, source) = scripted(0);
    let spawns = [Vec3::new(-6.0, 0.0, 0.0), Vec3::new(-2.0, 0.0, 2.0)];
    let mut played = played(&spawns, source, idle(), LAG, None);
    let mut predicted = Ticked::new();
    let mut authority = Ticked::new();
    play(&mut played, SETTLE, None, None);
    let from = view_tick(&played);
    let start = pos(&host_seat(&played, 0));
    // A wavering walk round a square and back, a turn of the look and a jump on the way: a frame
    // unlike the one before nearly every tick.
    let mut re_run = 0;
    let mut beat = 0;
    let legs = [
        Vec2::new(0.0, -1.0),
        Vec2::new(1.0, 0.0),
        Vec2::new(0.0, 1.0),
        Vec2::new(-1.0, 0.0),
    ];
    for (index, leg) in legs.iter().enumerate() {
        steer(&mine, |mine| {
            mine.look_deg += 90.0;
            mine.buttons = if index == 2 { InputFrame::JUMP } else { 0 };
        });
        for _ in 0..Ticks::from_seconds(0.5) {
            let turn = 0.6 * SimMath::sin(f64::from(beat) * 0.9);
            steer(&mine, |mine| mine.stick = leg.rotated(turn));
            beat += 1;
            play(&mut played, 1, Some(&mut predicted), Some(&mut authority));
            re_run += played.client.resim_ticks;
        }
    }

    steer(&mine, |mine| mine.stick = Vec2::ZERO);
    play(
        &mut played,
        Ticks::RATE,
        Some(&mut predicted),
        Some(&mut authority),
    );
    assert!(
        re_run > 2 * Ticks::RATE,
        "the walk was re-run, snapshot after snapshot: {re_run}"
    );
    let (farthest, compared) = farthest(&predicted, &authority, from);
    assert!(
        compared > 2 * Ticks::RATE,
        "the walk is compared tick by tick"
    );
    assert!(
        farthest < AGREE_M,
        "every tick drawn where the host then put it: {farthest}"
    );
    let last = *authority.keys().max().expect("a tick");
    assert!(
        authority[&last].distance_to(start) > 0.5,
        "the walk went somewhere"
    );
}

#[test]
fn reconciliation_converges_after_a_remote_shove() {
    let (_mine, source) = scripted(0);
    let (shover, theirs) = scripted(1);
    let spawns = [Vec3::new(-0.6, 0.0, 0.0), Vec3::new(0.6, 0.0, 0.0)];
    let mut played = played(&spawns, source, theirs, LAG, None);
    let at = pos(&host_seat(&played, 1));
    let target = pos(&host_seat(&played, 0));
    let toward = Vec2::new(target.x - at.x, target.z - at.z);
    steer(&shover, |shover| {
        shover.look_deg = SimMath::rad_to_deg(toward.angle());
    });
    play(&mut played, SETTLE, None, None);
    let mut predicted = Ticked::new();
    let mut authority = Ticked::new();
    let stood = pos(&host_seat(&played, 0));
    steer(&shover, |shover| shover.buttons = InputFrame::SHOVE);
    let mut events = play(&mut played, 2, Some(&mut predicted), Some(&mut authority));
    steer(&shover, |shover| shover.buttons = 0);
    let mut largest: f64 = 0.0;
    for _ in 0..2 * Ticks::RATE {
        events.extend(play(
            &mut played,
            1,
            Some(&mut predicted),
            Some(&mut authority),
        ));
        largest = largest.max(played.client.correction.length());
    }

    let landed = events
        .iter()
        .filter(|event| event.kind == EventKind::ShoveLanded && event.target == 0)
        .count();
    assert_eq!(
        landed, 1,
        "the host's word of the shove reached the client's view"
    );
    let shoved = pos(&host_seat(&played, 0));
    assert!(
        shoved.distance_to(stood) > 0.5,
        "the host's seat 1 shoved seat 0 away"
    );
    assert!(
        largest > 0.1,
        "the client could not foresee it, and was corrected: {largest}"
    );
    let settled = view_tick(&played) - Ticks::from_seconds(0.5);
    let (farthest, _) = farthest(&predicted, &authority, settled);
    assert!(
        farthest < AGREE_M,
        "and once it settled, the prediction is the host's again: {farthest}"
    );
}

/// A client over an honest wire beside the host end it hears from, and the codec they speak.
fn client(config: &Arc<MatchConfig>) -> (MatchClient, LoopbackTransport, WireCodec) {
    let clock = NetClock::new();
    let honest = NetConditions::default();
    let host_end = LoopbackTransport::new(0, clock.clone(), honest, SeedStreams::derive_seat(1, 0));
    let client_end = LoopbackTransport::new(1, clock, honest, SeedStreams::derive_seat(1, 1));
    LoopbackTransport::link(&host_end, &client_end);
    let rules = common::net_rules();
    let codec = WireCodec::new(&WireCodec::match_hash(config, &rules));
    let (_, source) = scripted(0);
    let made = MatchClient::new(
        config,
        rules,
        Box::new(client_end),
        0,
        0,
        Some(source),
        None,
        None,
    );
    (made, host_end, codec)
}

fn still_step(sim: &mut MatchSim, ticks: i32) {
    for _ in 0..ticks {
        sim.step(&[]);
    }
}

#[test]
fn a_snapshot_without_some_seats_keeps_them() {
    let config = Arc::new(common::match_config(3, None, 1, None));
    let (mut client, mut host_end, mut codec) = client(&config);
    let first = pos(&seats(client.view())[1]);
    let mut host = MatchSim::create(&config);
    common::place(&mut host, 1, Vec3::new(4.0, 0.0, 2.5));
    common::place(&mut host, 2, Vec3::new(-4.0, 0.0, -2.5));
    still_step(&mut host, 5);
    let mut partial = Snapshot::clone(&host.snapshot());
    let all = Arc::clone(seats(&partial));
    partial.insert(
        "seats".into(),
        SnapValue::Records(Arc::new(vec![Arc::clone(&all[0]), Arc::clone(&all[2])])),
    );
    let bytes = codec.encode_snapshot(&partial, -1, -1, 0);
    host_end.send(1, &bytes);
    for _ in 0..10 {
        client.sample();
        client.step();
    }

    let drawn = seats(client.view());
    assert_eq!(drawn.len(), 3, "every seat is still drawn");
    assert_eq!(
        pos(&drawn[1]),
        first,
        "the one left out where it was last known"
    );
    assert!(pos(&drawn[2]).distance_to(Vec3::new(-4.0, 0.0, -2.5)) < 0.002);
    assert!(
        client.sim.state.tick >= 5,
        "and the prediction runs on from the snapshot"
    );
}

/// After a stall the newest snapshot is past every frame sampled: the seat leaps to it, and the
/// leap is a correction the scene draws away rather than a snap.
#[test]
fn a_snapshot_past_the_frames_sampled_is_a_correction() {
    let config = Arc::new(common::match_config(2, None, 1, None));
    let (mut client, mut host_end, mut codec) = client(&config);
    let was = pos(&seats(client.view())[0]);
    let mut host = MatchSim::create(&config);
    common::place(&mut host, 0, was + Vec3::new(2.0, 0.0, 1.0));
    still_step(&mut host, 5);
    let bytes = codec.encode_snapshot(&host.snapshot(), -1, -1, 0);
    host_end.send(1, &bytes);
    client.sample();
    client.step();
    assert_eq!(
        client.sim.state.tick, 5,
        "the prediction leapt to the snapshot"
    );
    let off = client.correction - Vec3::new(2.0, 0.0, 1.0);
    assert!(off.x.abs().max(off.y.abs()).max(off.z.abs()) <= 0.002);
}

/// A two-seat match on a deck 0.4 m out of a sea that rises 2 m in 8 s — it ends — the seats at
/// the spawns (in the match stream's order), over a lag.
fn sinking_match(
    spawns: &[Vec3],
    mine: Box<dyn InputSource>,
    theirs: Box<dyn InputSource>,
    lag: &str,
) -> LoopbackMatch {
    let mut layout = common::low_deck(0.4);
    layout.spawns = spawns.to_vec();
    let sinking = common::scenario_of(&[[0.0, 0.0, 0.0, 0.0], [8.0, 2.0, 0.0, 0.0]]);
    let config = MatchConfig::new(
        &common::data_root(),
        5,
        2,
        Arc::new(common::rules(&common::data_root())),
        Arc::new(layout),
        Arc::new(sinking),
        0,
    );
    loopback(&Arc::new(config), mine, theirs, lag, None)
}

/// What a beat's events were, comparably.
fn told(snapshot: &Snapshot) -> String {
    let told: Vec<String> = field(snapshot, "events")
        .as_records()
        .iter()
        .map(|entry| {
            let int = |key: &str| field(entry, key).as_i32();
            format!(
                "{} {} {} {}",
                int("tick"),
                int("kind"),
                int("seat"),
                int("target")
            )
        })
        .collect();
    told.join("|")
}

#[test]
fn offline_the_view_is_the_hosts_snapshot_of_the_same_beat() {
    let (mine, source) = scripted(0);
    let (theirs, their_source) = scripted(1);
    let spawns = [Vec3::new(-0.6, 0.0, 0.0), Vec3::new(0.6, 0.0, 0.0)];
    let mut played = sinking_match(&spawns, source, their_source, "");
    let mut beats = 0;
    let mut differ = String::new();
    let mut re_run = 0;
    while !played.host.is_over() && beats < 30 * Ticks::RATE {
        // Both shove and walk about, so the match has contact, falls and the sea.
        steer(&mine, |mine| {
            mine.buttons = if beats % 20 < 3 { InputFrame::SHOVE } else { 0 };
            mine.stick = Vec2::from_angle(f64::from(beats) * 0.05) * 0.6;
            mine.look_deg = f64::from(beats) * 3.0;
        });
        steer(&theirs, |theirs| {
            theirs.buttons = if beats % 25 < 3 { InputFrame::SHOVE } else { 0 };
            theirs.look_deg = 180.0 - (f64::from(beats) * 2.0);
        });
        played.step();
        beats += 1;
        re_run += played.client.resim_ticks;
        let view = played.client.view();
        let host = &played.host.runner.snapshot;
        if !differ.is_empty() {
            continue;
        }

        let int = |snapshot: &Snapshot, key: &str| field(snapshot, key).as_i32();
        if int(view, "tick") != int(host, "tick") || int(view, "phase") != int(host, "phase") {
            differ = format!(
                "beat {beats}: tick {} phase {}, host's {} {}",
                int(view, "tick"),
                int(view, "phase"),
                int(host, "tick"),
                int(host, "phase")
            );
        }

        for (index, (theirs, drawn)) in seats(host).iter().zip(seats(view).iter()).enumerate() {
            if !WireCodec::within_quantum("seats", theirs, drawn) {
                differ = format!("beat {beats}: seat {index} is not the host's");
            }
        }

        if played.client.correction != Vec3::ZERO {
            differ = format!("beat {beats}: corrected by {:?}", played.client.correction);
        }

        if told(view) != told(host) {
            differ = format!("beat {beats}: events {}, host's {}", told(view), told(host));
        }
    }

    assert!(played.host.is_over(), "the match ended");
    assert!(beats > 2 * Ticks::RATE, "after a while");
    assert_eq!(
        differ, "",
        "every beat, the view is the host's snapshot of it"
    );
    assert_eq!(re_run, 0, "and nothing was ever re-run");
    assert!(
        played.client.is_over(),
        "the client saw the verdict the beat it came"
    );
}

#[test]
fn over_a_lying_wire_others_are_drawn_interp_delay_behind() {
    let (walker, theirs) = scripted(1);
    let (_, source) = scripted(0);
    let spawns = [Vec3::new(-10.0, 0.0, -2.0), Vec3::new(-10.0, 0.0, 2.0)];
    let mut played = played(&spawns, source, theirs, LAG, None);
    steer(&walker, |walker| walker.stick = Vec2::new(0.5, 0.0));
    let mut walked = Ticked::new();
    for _ in 0..SETTLE + Ticks::RATE {
        played.step();
        walked.insert(played.host.tick(), pos(&host_seat(&played, 1)));
    }

    let drawn = pos(&seats(played.client.view())[1]);
    let mut at = -1;
    for (tick, there) in &walked {
        if there.distance_to(drawn) < 0.001 {
            at = *tick;
        }
    }

    let behind = played.client.host_tick() - at;
    let delay = common::net_rules().interp_ticks();
    assert!(at > 0, "seat 1 is drawn where the host had it at some tick");
    assert!(
        (delay - 1..=delay + 1).contains(&behind),
        "interp_delay behind the newest snapshot: {behind}"
    );
    let lead = view_tick(&played) - played.client.host_tick();
    assert!(
        lead > 2 * Ticks::from_seconds(0.12),
        "and its own seat a round trip ahead: {lead}"
    );
}

#[test]
fn a_body_coming_within_reach_forces_a_full_rewind() {
    let (walker, theirs) = scripted(1);
    let (_, source) = scripted(0);
    // The reset that comes now and then put off, so the first one is the contact's.
    let mut patient = common::net_rules().copy();
    patient.trust_limit = 60.0;
    let spawns = [Vec3::new(-12.0, 0.0, 0.0), Vec3::new(4.0, 0.0, 0.0)];
    let mut played = played(&spawns, source, theirs, LAG, Some(patient));
    let mut predicted = Ticked::new();
    let mut authority = Ticked::new();
    play(
        &mut played,
        SETTLE,
        Some(&mut predicted),
        Some(&mut authority),
    );
    let mine = pos(&host_seat(&played, 0));
    let from = pos(&host_seat(&played, 1));
    steer(&walker, |walker| {
        walker.stick = Vec2::new(mine.x - from.x, mine.z - from.z).normalized();
        walker.look_deg = SimMath::rad_to_deg(walker.stick.angle());
    });
    let mut walked = Ticked::new();
    let mut trusted = 0;
    let mut rewound_at = f64::INFINITY;
    for _ in 0..3 * Ticks::RATE {
        play(&mut played, 1, Some(&mut predicted), Some(&mut authority));
        walked.insert(played.host.tick(), pos(&host_seat(&played, 1)));
        let client = &played.client;
        if client.how_reconciled == Reconciled::Trusted {
            trusted += 1;
        } else if client.how_reconciled == Reconciled::Rewound && rewound_at.is_infinite() {
            // How far apart the snapshot it met had the two.
            let other = walked.get(&client.host_tick()).copied().unwrap_or(from);
            let known = authority[&client.host_tick()] - other;
            rewound_at = Vec2::new(known.x, known.z).length();
        }
    }

    let rules = common::rules(&common::data_root());
    let touch = (2.0 * rules.body_radius) + rules.shove_reach;
    assert!(
        trusted > Ticks::RATE,
        "far apart, the prediction stands without a rewind: {trusted}"
    );
    assert!(
        (touch..=10.0).contains(&rewound_at),
        "a body coming within reach forces one, early: {rewound_at}"
    );
    let (farthest, _) = farthest(&predicted, &authority, i32::MIN);
    assert!(
        farthest < AGREE_M,
        "and every tick was predicted where the host had it: {farthest}"
    );
}

/// Seat 0's view: the longest run of beats a match went on without its own seat moving.
fn longest_still(played: &mut LoopbackMatch, beats: i32) -> i32 {
    let mut was = own(played);
    let mut still = 0;
    let mut longest = 0;
    for _ in 0..beats {
        played.step();
        let now = own(played);
        still = if now == was { still + 1 } else { 0 };
        longest = longest.max(still);
        was = now;
    }

    longest
}

/// However still a body stands in a snapshot, it may be knocked away at the fastest the rules
/// move anything and slide down the heeled deck on top of that: within that reach it is near.
#[test]
fn a_still_body_is_near_within_a_knockback_and_a_slide() {
    let config = Arc::new(common::match_config(
        2,
        Some(common::tilted(0.0, 12.0)),
        1,
        None,
    ));
    let rules = Arc::clone(&config.rules);
    let mut sim = MatchSim::create(&config);
    let at = Vec3::new(-6.0, 0.0, 0.0);
    common::place(&mut sim, 0, at);
    let path = vec![at; Ticks::from_seconds(0.3) as usize + 1];
    let span = (path.len() - 1) as f64 * Ticks::SECONDS_PER_TICK;
    let fastest = rules.walk_speed.max(rules.vault_speed).max(
        rules
            .charged_knockback
            .max(rules.knockback.max(rules.crate_knockback)),
    );
    let pull = rules.gravity * SimMath::sin(SimMath::deg_to_rad(12.0));
    let reach = (2.0 * rules.body_radius) + rules.shove_reach + ((fastest + (pull * span)) * span);
    let mut watch = ContactWatch::new(&config, &sim.schedule);
    common::place(&mut sim, 1, at + Vec3::new(reach - 0.05, 0.0, 0.0));
    assert!(!watch.clear(&sim.snapshot(), 0, &path, 0), "within reach");
    common::place(&mut sim, 1, at + Vec3::new(reach + 0.05, 0.0, 0.0));
    assert!(watch.clear(&sim.snapshot(), 0, &path, 0), "beyond it");
}

#[test]
fn a_railing_broken_far_away_is_gone_from_the_prediction() {
    let (mine, source) = scripted(0);
    steer(&mine, |mine| mine.look_deg = 90.0);
    let spawns = [Vec3::new(0.0, 0.0, 0.0), Vec3::new(-12.0, 0.0, -3.0)];
    let mut played = played(&spawns, source, idle(), LAG, None);
    play(&mut played, SETTLE, None, None);
    let stood = pos(&host_seat(&played, 0));
    assert!(stood.length() < 0.02, "seat 0 stands mid-deck");
    // Broken as a body slammed into it far along would: out of reach of seat 0, whose own record
    // goes on agreeing with the prediction's.
    played.host.runner.sim.state.railing_hp[STARBOARD_SPAN] = 0.0;
    let broke = played.host.tick();
    let mut gone_after = -1;
    let mut predicted = Ticked::new();
    let mut authority = Ticked::new();
    let mut largest: f64 = 0.0;
    for beat in 0..3 * Ticks::RATE {
        if beat == Ticks::RATE {
            steer(&mine, |mine| mine.stick = Vec2::new(0.0, 1.0));
        }

        play(&mut played, 1, Some(&mut predicted), Some(&mut authority));
        let held = played.client.sim.state.railing_hp[STARBOARD_SPAN];
        if gone_after < 0 && held == 0.0 {
            gone_after = played.host.tick() - broke;
        }

        largest = largest.max(played.client.correction.length());
    }

    assert!(
        (0..=Ticks::from_seconds(0.3)).contains(&gone_after),
        "gone from it within a round trip: {gone_after}"
    );
    let walked = pos(&host_seat(&played, 0));
    assert!(
        walked.z > 4.5,
        "seat 0 walked out where the railing was: {walked:?}"
    );
    assert!(
        largest < 0.03,
        "and was never corrected by more than a few centimetres: {largest}"
    );
    let (farthest, _) = farthest(&predicted, &authority, broke + 1);
    assert!(
        farthest < AGREE_M,
        "every tick predicted where the host had it: {farthest}"
    );
}

#[test]
fn a_crate_moved_far_away_is_moved_in_the_prediction() {
    let mut layout = common::crated(vec![common::crate_at(Vec3::new(12.0, 0.0, -2.0))]);
    layout.spawns = vec![Vec3::new(-2.0, 0.0, 2.0), Vec3::new(-14.0, 0.0, -2.0)];
    let config = Arc::new(common::match_config(2, None, 3, Some(layout)));
    let (_, source) = scripted(0);
    let mut played = loopback(&config, source, idle(), LAG, None);
    play(&mut played, SETTLE, None, None);
    // Moved as a shove far from seat 0 would.
    let crate_ = &mut played.host.runner.sim.state.props[0];
    crate_.pos = crate_.pos + Vec3::new(0.0, 0.0, 1.5);
    let moved_to = crate_.pos;
    let moved = played.host.tick();
    let mut caught_up = -1;
    for _ in 0..Ticks::RATE {
        played.step();
        let held = played.client.sim.state.props[0].pos;
        if caught_up < 0 && held.distance_to(moved_to) < 0.01 {
            caught_up = played.host.tick() - moved;
        }
    }

    assert!(
        (0..=Ticks::from_seconds(0.3)).contains(&caught_up),
        "moved in it within a round trip: {caught_up}"
    );
}

/// A bonus that came aboard on the plan (#310), then taken far from seat 0 — gone from the
/// host's snapshot, seat 0's record agreeing all the while — is gone from the prediction too.
#[test]
fn a_bonus_taken_far_away_is_gone_from_the_prediction() {
    let mut layout = common::below_decks();
    layout.spawns = vec![Vec3::new(5.0, 0.0, 0.0), Vec3::new(12.0, 0.0, 2.0)];
    let mut config = common::match_config(2, Some(common::calm_until(600.0)), 3, Some(layout));
    config.bonus_rules = Some(Arc::new(common::bonus_rules_of(0.5)));
    let config = Arc::new(config);
    let (_, source) = scripted(0);
    let mut played = loopback(&config, source, idle(), LAG, None);
    play(&mut played, SETTLE, None, None);
    assert_eq!(
        played.client.sim.state.bonuses.len(),
        1,
        "it came aboard in the prediction too"
    );
    played.host.runner.sim.state.bonuses.clear();
    let taken = played.host.tick();
    let mut gone_after = -1;
    for _ in 0..Ticks::RATE {
        played.step();
        if gone_after < 0 && played.client.sim.state.bonuses.is_empty() {
            gone_after = played.host.tick() - taken;
        }
    }

    assert!(
        (0..=Ticks::from_seconds(0.3)).contains(&gone_after),
        "gone from it within a round trip: {gone_after}"
    );
}

/// The other seat, swimming with its cold all but spent, is pulled out on the host the tick
/// after: the prediction, repeating its last input, ends the match on it — and is not trusted.
#[test]
fn a_prediction_ended_by_a_phantom_does_not_freeze_the_seat() {
    let (mine, source) = scripted(0);
    let spawns = [Vec3::new(-8.0, 0.0, 3.0), Vec3::new(8.0, 0.0, -3.0)];
    let mut played = played(&spawns, source, idle(), LAG, None);
    play(&mut played, SETTLE, None, None);
    steer(&mine, |mine| mine.stick = Vec2::new(0.5, 0.0));
    assert!(
        longest_still(&mut played, Ticks::from_seconds(0.5)) <= 1,
        "seat 0 walks"
    );
    let near = pos(&host_seat(&played, 0)) + Vec3::new(1.0, 0.0, 3.0);
    common::swim(&mut played.host.runner.sim, 1, near);
    played.host.runner.sim.state.seats[1].cold = 0.3;
    played.step();
    // Out of the sea, far off and warm: nothing near seat 0 the host knows of.
    let host = &mut played.host.runner.sim;
    common::place(host, 1, Vec3::new(12.0, 0.0, -3.0));
    host.state.seats[1].cold = common::rules(&common::data_root()).cold_meter;
    let still = longest_still(&mut played, Ticks::RATE);
    assert!(!played.host.is_over(), "the host's match goes on");
    assert!(
        still <= 2,
        "and seat 0 never stands still for more than a lost snapshot: {still}"
    );
}

#[test]
fn a_trusted_prediction_is_still_reset_now_and_then() {
    let (_, source) = scripted(0);
    let spawns = [Vec3::new(-12.0, 0.0, 0.0), Vec3::new(12.0, 0.0, 0.0)];
    let mut played = played(&spawns, source, idle(), LAG, None);
    play(&mut played, SETTLE, None, None);
    let limit = common::net_rules().trust_ticks();
    let mut reset_at = played.client.host_tick();
    let mut longest = 0;
    let mut resets = 0;
    let mut trusted = 0;
    for _ in 0..4 * Ticks::RATE {
        played.step();
        match played.client.how_reconciled {
            Reconciled::Trusted => trusted += 1,
            Reconciled::Rewound => {
                resets += 1;
                longest = longest.max(played.client.host_tick() - reset_at);
                reset_at = played.client.host_tick();
            }
            Reconciled::NothingNew => {}
        }
    }

    longest = longest.max(played.client.host_tick() - reset_at);
    assert!(
        trusted > 2 * Ticks::RATE,
        "far apart, the prediction is trusted: {trusted}"
    );
    assert!(resets > 1, "and still reset: {resets}");
    assert!(
        longest <= limit + Ticks::from_seconds(0.1),
        "at least every trust_limit: {longest}"
    );
}

/// What the server hands its threads: a host, a client and a loopback match are `Send`.
#[test]
fn the_ends_of_a_match_are_send() {
    fn sends<T: Send>() {}
    sends::<MatchClient>();
    sends::<net::MatchHost>();
    sends::<LoopbackMatch>();
    sends::<net::RemoteMatch>();
    sends::<net::ClientSeat>();
}
