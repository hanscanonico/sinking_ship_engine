//! The ghost and the detached views (Unity's GhostWalkTests and ViewCameraTests, held to the
//! Godot game's test_ghost_walk.gd): it walks and jumps by a live seat's own rules — tick for
//! tick where a seat in the match goes —, railings hold it, it starts only where something of
//! her is under it and is done once off her; it is presentation only: a match steps to the same
//! snapshots with one walking and shoving. And the free camera may be flown only once the local
//! seat is out, or by a watcher.

mod common;

use drawing::ghost_walk::GhostWalk;
use drawing::observer_camera::Beam;
use drawing::view_cameras::ViewCameras;
use sim::brawl_rules::BrawlRules;
use sim::input_frame::InputFrame;
use sim::match_config::MatchConfig;
use sim::match_sim::MatchSim;
use sim::match_state::MatchPhase;
use sim::player_state::{PlayerAction, PlayerBody};
use sim::sink_keyframe::SinkKeyframe;
use sim::sink_scenario::SinkScenario;
use sim::snapshot_digest::SnapshotDigest;
use sim::snapshot_field::{SnapValue, Snapshot};
use sim::vec2::Vec2;
use sim::vec3::Vec3;
use std::sync::Arc;

fn scenario(rows: &[[f64; 4]]) -> SinkScenario {
    SinkScenario {
        keyframes: rows
            .iter()
            .map(|row| SinkKeyframe {
                at: row[0],
                sink: row[1],
                trim_deg: row[2],
                heel_deg: row[3],
                ..SinkKeyframe::default()
            })
            .collect(),
        ..SinkScenario::default()
    }
}

/// A match on the flat deck (x -15…15, z -4…4, railed along her sides), calm unless a sinking
/// is given.
fn sim(seats: i32, sinking: Option<SinkScenario>) -> MatchSim {
    let root = common::data_root();
    let rules = BrawlRules::load_default(&root).expect("the rules");
    let config = MatchConfig::new(
        &root,
        1,
        seats,
        Arc::new(rules),
        Arc::new(common::load_ship("flat_deck")),
        Arc::new(sinking.unwrap_or_else(|| scenario(&[[0.0; 4]]))),
        0,
    );
    MatchSim::create(&Arc::new(config))
}

/// A seat standing at a point, at rest, looking along her bow.
fn place(sim: &mut MatchSim, seat: usize, pos: Vec3) {
    let step = sim.config.rules.step_height;
    let surface = sim.surfaces.borrow().under(pos, step, -1);
    let player = &mut sim.state.seats[seat];
    player.pos = pos;
    player.vel = Vec3::ZERO;
    player.last_look = InputFrame::quantize_yaw(0.0);
    player.facing = InputFrame::yaw_angle(player.last_look);
    player.body = PlayerBody::Grounded;
    player.surface = surface;
}

/// A frame moving along a move in the ship plane, looking along +x.
fn frame(seat: i32, direction: Vec2, buttons: i32) -> InputFrame {
    InputFrame {
        seat,
        move_: InputFrame::quantize(direction),
        buttons,
        ..InputFrame::default()
    }
}

fn ghost(sim: &mut MatchSim, at: Vec3) -> GhostWalk {
    let mut ghost = GhostWalk::new(Arc::clone(&sim.config), Arc::clone(&sim.schedule));
    assert!(
        ghost.start(&sim.snapshot(), at, 0, Vec3::new(1.0, 0.0, 0.0)),
        "it stands on her"
    );
    ghost
}

#[test]
fn it_walks_and_jumps_as_a_live_seat_does() {
    let mut sim = sim(2, None);
    place(&mut sim, 0, Vec3::ZERO);
    place(&mut sim, 1, Vec3::new(-12.0, 0.0, 0.0));
    let mut ghost = ghost(&mut sim, Vec3::ZERO);
    let mut risen: f64 = 0.0;
    for tick in 0..45 {
        let moved = frame(
            0,
            Vec2::new(1.0, 0.3),
            if tick == 5 { InputFrame::JUMP } else { 0 },
        );
        assert!(ghost.walk(&sim.snapshot(), &moved));
        sim.step(&[Some(moved), None]);
        let seat = &sim.state.seats[0];
        let body = ghost.body().expect("its body");
        assert_eq!(body.pos, seat.pos, "tick {tick}: where the seat is");
        assert_eq!(body.body, seat.body);
        risen = risen.max(body.pos.y);
    }

    assert!(
        (risen - sim.config.rules.jump_height).abs() < 0.05,
        "it jumped a seat's jump"
    );
    assert_eq!(
        ghost.body().unwrap().body,
        PlayerBody::Grounded,
        "and landed"
    );
}

#[test]
fn water_neither_slows_nor_drowns_it() {
    let mut dry_sim = sim(2, None);
    let mut dry = ghost(&mut dry_sim, Vec3::ZERO);
    let mut sunk_sim = sim(2, Some(scenario(&[[0.0, 4.0, 0.0, 0.0]])));
    assert!(
        sunk_sim.schedule.pose_at(0).water_height(Vec3::ZERO) > 0.5,
        "her deck is under"
    );
    let mut sunk = ghost(&mut sunk_sim, Vec3::ZERO);
    for _ in 0..30 {
        assert!(dry.walk(&dry_sim.snapshot(), &frame(0, Vec2::new(1.0, 0.0), 0)));
        assert!(sunk.walk(&sunk_sim.snapshot(), &frame(0, Vec2::new(1.0, 0.0), 0)));
    }

    assert_eq!(
        sunk.body().unwrap().pos,
        dry.body().unwrap().pos,
        "no slower under water"
    );
    assert_eq!(
        sunk.body().unwrap().body,
        PlayerBody::Grounded,
        "never swimming"
    );
}

#[test]
fn railings_hold_it_and_off_her_it_is_done() {
    let mut sim = sim(2, None);
    let mut ghost = ghost(&mut sim, Vec3::ZERO);
    let edge = common::load_ship("flat_deck").platforms[0].area.end().y;
    for _ in 0..60 {
        assert!(
            ghost.walk(&sim.snapshot(), &frame(0, Vec2::new(0.0, 1.0), 0)),
            "still on her"
        );
    }

    assert!(
        ghost.body().unwrap().pos.z < edge,
        "held inside the railing"
    );
    assert_eq!(ghost.body().unwrap().body, PlayerBody::Grounded);
    let mut walked = true;
    for _ in 0..120 {
        walked = ghost.walk(&sim.snapshot(), &frame(0, Vec2::new(1.0, 0.0), 0));
        if !walked {
            break;
        }
    }

    assert!(!walked, "off the end of her deck");
    assert!(!ghost.active, "and the view no longer its");
}

#[test]
fn it_starts_only_on_her() {
    let mut sim = sim(2, None);
    let mut ghost = GhostWalk::new(Arc::clone(&sim.config), Arc::clone(&sim.schedule));
    let snapshot = sim.snapshot();
    let ahead = Vec3::new(1.0, 0.0, 0.0);
    assert!(!ghost.start(&snapshot, Vec3::new(0.0, 0.0, 30.0), 0, ahead));
    assert!(!ghost.active, "in the sea off her, no ghost");
    assert!(ghost.start(&snapshot, Vec3::new(1.0, 0.8, 0.5), 0, ahead));
    assert!(ghost.active);
    assert_eq!(
        ghost.body().unwrap().pos,
        Vec3::new(1.0, 0.0, 0.5),
        "on her deck under that spot"
    );
    assert_eq!(ghost.body().unwrap().body, PlayerBody::Grounded);
    assert!(
        ghost.start_yaw.abs() < 1e-5,
        "looking where it was asked to"
    );
    assert_eq!(ghost.stature(), 1.0, "standing a seat's height");
    assert!(
        !ghost.start(&Snapshot::new(), Vec3::ZERO, 0, ahead),
        "nothing to stand on"
    );
}

#[test]
fn its_ticks_are_the_frames_seconds() {
    let mut sim = sim(2, None);
    let mut ghost = ghost(&mut sim, Vec3::ZERO);
    let from = ghost.body().unwrap().pos;
    let half = sim::ticks::Ticks::SECONDS_PER_TICK * 0.5;
    assert!(ghost.advance(&sim.snapshot(), half, |_| InputFrame::default()));
    assert_eq!(
        ghost.body().unwrap().pos,
        from,
        "half a tick walks nothing yet"
    );
    assert_eq!(ghost.feet(), from);
}

#[test]
fn a_match_is_the_same_with_a_ghost_walking_and_shoving() {
    let sinking = scenario(&[[0.0, 0.0, 0.0, 0.0], [4.0, 4.0, 2.0, 3.0]]);
    let mut alone = sim(3, Some(sinking.clone()));
    let mut watched = sim(3, Some(sinking));
    let mut ghost = ghost(&mut watched, Vec3::new(2.0, 0.0, 1.0));
    for tick in 0..150 {
        let row = [
            Some(frame(
                0,
                Vec2::new(1.0, 0.5),
                if tick % 20 == 0 { InputFrame::JUMP } else { 0 },
            )),
            Some(frame(
                1,
                Vec2::new(-0.5, 1.0),
                if tick % 15 == 0 { InputFrame::SHOVE } else { 0 },
            )),
            None,
        ];
        alone.step(&row);
        let shoving = if tick % 2 == 0 { InputFrame::SHOVE } else { 0 };
        ghost.walk(
            &watched.snapshot(),
            &frame(0, Vec2::new(-1.0, 0.2), InputFrame::JUMP | shoving),
        );
        assert_eq!(
            ghost.body().unwrap().action,
            PlayerAction::Idle,
            "it never shoves"
        );
        watched.step(&row);
        assert_eq!(
            SnapshotDigest::quantized(&watched.snapshot()),
            SnapshotDigest::quantized(&alone.snapshot()),
            "tick {tick} is the same with a ghost walking"
        );
    }
}

fn phased(local_out: bool, phase: MatchPhase) -> Snapshot {
    let seat = |out: bool| {
        let mut entry = Snapshot::new();
        entry.insert("out".into(), SnapValue::Bool(out));
        Arc::new(entry)
    };
    let mut snapshot = Snapshot::new();
    snapshot.insert(
        "seats".into(),
        SnapValue::Records(Arc::new(vec![seat(local_out), seat(false)])),
    );
    snapshot.insert("phase".into(), SnapValue::Int(phase as i32));
    snapshot
}

#[test]
fn the_free_camera_may_fly_only_once_the_local_seat_is_out_or_for_a_watcher() {
    assert!(!ViewCameras::may_fly(
        &phased(false, MatchPhase::Live),
        0,
        false
    ));
    assert!(ViewCameras::may_fly(
        &phased(true, MatchPhase::Live),
        0,
        false
    ));
    assert!(
        !ViewCameras::may_fly(&phased(true, MatchPhase::Live), 0, true),
        "never from the observer's"
    );
    assert!(
        ViewCameras::may_fly(&phased(false, MatchPhase::Live), -1, false),
        "a watcher's all match long"
    );
    assert!(
        !ViewCameras::may_fly(&phased(true, MatchPhase::Ended), 0, false),
        "never once it has ended"
    );
}

#[test]
fn the_ghost_stands_at_the_seat_watched_or_the_free_camera_opens() {
    let config = bots::config("trawler", 7, 8);
    let mut sim = MatchSim::create(&config);
    let mut cameras = ViewCameras::new(&config, false, Beam::Starboard, true);
    let ahead = Vec3::new(1.0, 0.0, 0.0);
    let snapshot = sim.snapshot();
    cameras.toggle_ghost(&snapshot, -1, 2, Vec3::ZERO, ahead);
    assert!(cameras.walking(), "on her deck where seat 2 stands");
    assert!(!cameras.free.active);
    let seat = sim.state.seats[2].pos;
    let body = cameras.ghost.body().unwrap().pos;
    assert!((body.x - seat.x).abs() < 1e-9 && (body.z - seat.z).abs() < 1e-9);
    cameras.toggle_ghost(&snapshot, -1, 2, Vec3::ZERO, ahead);
    assert!(!cameras.walking(), "and back to the eyes");

    sim.state.seats[2].pos = Vec3::new(0.0, 0.0, 200.0);
    cameras.toggle_ghost(&sim.snapshot(), -1, 2, Vec3::ZERO, ahead);
    assert!(
        !cameras.walking(),
        "nothing of her under a seat far out in the sea"
    );
    assert!(cameras.free.active, "so the free camera");
}
