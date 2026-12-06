//! The C# `FacesTests`, ported from the Godot tests/unit/core/test_faces.gd, test for test.
//! Every face of the ship's boxes is a surface (§5b.3, SH32): which are floors the attitude
//! decides — the axis nearest the world's up, kept through the band — and a body is upright to
//! the world on whichever it stands on. One room on test data: a floor, the deck over it, a wall
//! at each end, a wall to port and a wall to starboard with a doorway in it.

mod common;

use std::sync::Arc;

use common::{deck, sims, sinking, snapshots};
use sim::faces::Up;
use sim::input_frame::InputFrame;
use sim::match_sim::MatchSim;
use sim::player_state::PlayerBody;
use sim::seed_streams::SeedStreams;
use sim::ship_blocker::{BlockerShape, ShipBlocker};
use sim::ship_platform::ShipPlatform;
use sim::sink_scenario::SinkScenario;
use sim::sink_schedule::{SinkSchedule, SinkScheduleHooks};
use sim::sinking::ship_opening::{OpeningKind, ShipOpening};
use sim::sinking::ship_structure::ShipStructure;
use sim::snapshot_field::SnapValue;
use sim::ticks::Ticks;
use sim::{Faces, Rect2, Shared, ShipLayout, ShipPose, SimMath, Surfaces, Vec2, Vec3};

/// The room's floor and the deck over it, ship-local.
const FLOOR: f64 = 0.0;
const DECK: f64 = 2.5;

/// Where its walls' inner faces stand, and the doorway's half width in the starboard wall, by
/// the bow's x.
const PORT_FACE: f64 = -2.9;
const STARBOARD_FACE: f64 = 2.9;
const DOOR: f64 = 0.55;

/// The watertight door the ship shuts across that doorway, in DooredRoom.
const WTD: &str = "wtd_room";

const DECK_UP: i32 = Up::Deck as i32;
const KEEL_UP: i32 = Up::Keel as i32;
const STARBOARD_UP: i32 = Up::Starboard as i32;
const PORT_UP: i32 = Up::Port as i32;
const BOW_UP: i32 = Up::Bow as i32;
const STERN_UP: i32 = Up::Stern as i32;

/// The room: platforms at Floor and Deck, 0.2 m walls between them.
fn room() -> ShipLayout {
    let mut layout = ShipLayout {
        freeboard: 3.0,
        deck_thickness: 0.2,
        min_seats: 1,
        max_seats: 4,
        ..ShipLayout::default()
    };
    for height in [FLOOR, DECK] {
        layout.platforms.push(ShipPlatform {
            area: Rect2::from_xywh(-5.0, -3.0, 10.0, 6.0),
            height,
            ..ShipPlatform::default()
        });
    }

    for wall in [
        Rect2::from_xywh(-5.0, PORT_FACE - 0.2, 10.0, 0.2),
        Rect2::from_xywh(-5.0, STARBOARD_FACE, 5.0 - DOOR, 0.2),
        Rect2::from_xywh(DOOR, STARBOARD_FACE, 5.0 - DOOR, 0.2),
        Rect2::from_xywh(-5.1, -3.0, 0.2, 6.0),
        Rect2::from_xywh(4.9, -3.0, 0.2, 6.0),
    ] {
        layout.blockers.push(ShipBlocker {
            shape: BlockerShape::Box,
            area: wall,
            bottom: FLOOR,
            top: DECK,
            ..ShipBlocker::default()
        });
    }

    layout.spawns.push(Vec3::ZERO);
    layout
}

/// The room with a watertight door the ship shuts at the hit, Wtd, in its starboard doorway.
fn doored_room() -> ShipLayout {
    let mut layout = room();
    let door = ShipOpening {
        name: WTD.to_string(),
        kind: OpeningKind::WatertightDoor,
        centre: Vec3::new(0.0, (FLOOR + DECK) * 0.5, STARBOARD_FACE + 0.1),
        size: Vec3::new(DOOR * 2.0, DECK - FLOOR, 0.0),
        shuts_at_hit: true,
        ..ShipOpening::default()
    };
    let mut structure = ShipStructure::default();
    structure.openings.push(door);
    layout.structure = Some(Arc::new(structure));
    layout
}

/// SimFixtures.tilted: a ship held at a trim and a heel, lifted well clear of the sea so that
/// only the tilt matters.
fn tilted(trim_deg: f64, heel_deg: f64) -> SinkScenario {
    sims::tilted(trim_deg, heel_deg)
}

fn faces_of(layout: ShipLayout) -> Faces {
    let layout = Arc::new(layout);
    let surfaces = Shared::new(deck::surfaces(&layout));
    Faces::new(
        layout,
        surfaces,
        deck::rules().brace_holds_to,
        true,
        None,
        0,
    )
}

/// TestData.MatchSchedule: a layout's schedule as a match makes it, seeded 1, its funnels'
/// falls placed.
fn match_schedule(layout: &ShipLayout, sinking: SinkScenario) -> SinkSchedule {
    let layout = Arc::new(layout.clone());
    let mut schedule = SinkSchedule::new(
        Arc::new(sinking),
        layout.freeboard,
        Some(SeedStreams::derive(1, "sink")),
        layout.structure.clone(),
        None,
        None,
        Some(deck::root()),
    );
    schedule.place_falls(&layout, deck::rules().railing_height, &deck::grid());
    schedule
}

/// TestData.MatchPose: a layout's pose at tick 0 as a match has it.
fn match_pose(layout: &ShipLayout, sinking: SinkScenario) -> Arc<ShipPose> {
    match_schedule(layout, sinking).pose_at(0)
}

/// A point in ship space as a frame has it, each number as a Godot vector holds it.
fn in_frame(up: i32, point: Vec3) -> Vec3 {
    (Faces::to_frame(up) * point.held()).held()
}

/// A match of one seat on the room — or a layout — held at a list — starboard down — and a
/// trim, its body placed on the floor at a point.
fn held(heel_deg: f64, at: Vec3, trim_deg: f64, layout: Option<ShipLayout>) -> MatchSim {
    let room = layout.unwrap_or_else(room);
    let mut sim = sims::sim(1, Some(tilted(trim_deg, heel_deg)), Some(room));
    sims::place(&mut sim, 0, at, 0.0);
    sim
}

/// A frame moving a seat, looking to her bow.
fn moving(seat: i32, move_: Vec2) -> InputFrame {
    sims::frame(seat, move_, 0, 0.0)
}

#[test]
fn wall_is_a_floor_past_55_degrees_of_roll() {
    let rules = deck::rules();
    let mut faces = faces_of(room());
    let over = match_pose(&room(), tilted(0.0, 54.0));
    assert_eq!(
        Faces::up_after(&over, DECK_UP, rules.brace_holds_to),
        DECK_UP
    );
    let past = match_pose(&room(), tilted(0.0, 56.0));
    assert_eq!(
        Faces::up_after(&past, DECK_UP, rules.brace_holds_to),
        PORT_UP
    );

    // Port up: the starboard wall's inner face is a floor, at its height along port's up.
    let walls = faces.surfaces(PORT_UP, None);
    let walls = walls.borrow();
    let above = in_frame(PORT_UP, Vec3::new(-2.0, 1.2, 0.0));
    let under = walls.landing(above, Surfaces::NONE);
    assert_ne!(under, Surfaces::NONE, "something to land on");
    assert!(
        (walls.height_at(under, above) - -STARBOARD_FACE).abs() <= 1e-6,
        "the wall's face"
    );

    // A body on her deck as she lies past it stands on that wall, upright to the world.
    let mut sim = held(60.0, Vec3::new(-2.0, FLOOR, 0.0), 0.0, None);
    sims::step_ticks(&mut sim, 3 * Ticks::RATE);
    let body = &sim.state.seats[0];
    assert_eq!(
        sim.state.up[0], PORT_UP,
        "the match stands on her port-facing faces"
    );
    assert_eq!(body.body, PlayerBody::Grounded, "on its feet");
    assert!(
        (body.pos.z - STARBOARD_FACE).abs() <= 1e-4,
        "its feet on the starboard wall: {}",
        body.pos.z
    );
    assert!(
        body.pos.y > FLOOR + rules.body_radius - 1e-4,
        "off the deck beside it"
    );
}

#[test]
fn door_in_a_floor_is_a_hole() {
    let mut faces = faces_of(room());
    let walls = faces.surfaces(PORT_UP, None);
    let walls = walls.borrow();

    // Feet on the starboard wall's face, beside the doorway and over it.
    let beside = in_frame(PORT_UP, Vec3::new(-2.0, 1.2, STARBOARD_FACE));
    let over = in_frame(PORT_UP, Vec3::new(0.0, 1.2, STARBOARD_FACE));
    let step = deck::rules().step_height;
    assert_ne!(
        walls.under(beside, step, Surfaces::NONE),
        Surfaces::NONE,
        "the wall holds a body beside it"
    );
    assert_eq!(
        walls.under(over, step, Surfaces::NONE),
        Surfaces::NONE,
        "the doorway holds none"
    );

    // A body walking across it falls through, out of the room.
    let mut sim = held(90.0, Vec3::new(-2.0, 1.2, 0.0), 0.0, None);
    sims::step_ticks(&mut sim, 2 * Ticks::RATE);
    assert!(
        (sim.state.seats[0].pos.z - STARBOARD_FACE).abs() <= 1e-4,
        "on the wall first"
    );
    sims::step_frame(&mut sim, moving(0, Vec2::new(1.0, 0.0)), Ticks::RATE);
    assert!(
        sim.state.seats[0].pos.z > STARBOARD_FACE + 0.5,
        "through the doorway, under the wall"
    );
}

#[test]
fn upside_down_deck_underside_is_a_floor() {
    let rules = deck::rules();
    let mut faces = faces_of(room());
    let undersides = faces.surfaces(KEEL_UP, None);
    let undersides = undersides.borrow();
    let middle = in_frame(KEEL_UP, Vec3::new(0.0, 1.2, 0.0));
    let under = undersides.landing(middle, Surfaces::NONE);
    assert!(
        (undersides.height_at(under, middle) - -(DECK - 0.2)).abs() <= 1e-6,
        "the deck over it, below"
    );
    let mut sim = held(180.0, Vec3::new(-2.0, FLOOR, 0.0), 0.0, None);
    sims::step_ticks(&mut sim, 3 * Ticks::RATE);
    let body = sim.state.seats[0].clone();
    assert_eq!(sim.state.up[0], KEEL_UP, "she is upside down");
    assert_eq!(body.body, PlayerBody::Grounded, "standing");
    assert!(
        (body.pos.y - (DECK - 0.2)).abs() <= 1e-4,
        "on the deck's underside"
    );
    let pose = sim.pose();
    let head = pose.world_height((body.pos + (Vec3::DOWN * rules.body_height)).held());
    assert!(
        head > pose.world_height(body.pos),
        "its head up in the world"
    );
}

#[test]
fn searches_follow_the_axis_nearest_up() {
    let keep = deck::rules().brace_holds_to;
    let layout = room();
    let mut faces = faces_of(layout.clone());

    // [trim, heel, the face up, the face a body comes down on from the room's middle].
    let rows: [(f64, f64, i32, f64); 10] = [
        (0.0, 0.0, DECK_UP, FLOOR),
        (0.0, 30.0, DECK_UP, FLOOR),
        (0.0, 60.0, PORT_UP, -STARBOARD_FACE),
        (0.0, -60.0, STARBOARD_UP, PORT_FACE),
        (0.0, 90.0, PORT_UP, -STARBOARD_FACE),
        (0.0, 120.0, PORT_UP, -STARBOARD_FACE),
        (0.0, 150.0, KEEL_UP, -(DECK - 0.2)),
        (0.0, 180.0, KEEL_UP, -(DECK - 0.2)),
        (70.0, 0.0, STERN_UP, -4.9),
        (-70.0, 0.0, BOW_UP, -4.9),
    ];
    for (trim, heel, face, height) in rows {
        let told = format!("trim {trim} heel {heel}");
        let pose = match_pose(&layout, tilted(trim, heel));
        let up = Faces::up_after(&pose, DECK_UP, keep);
        assert_eq!(up, face, "{told}");
        let world_up = (pose.transform.basis.inverse() * Vec3::UP).normalized();
        for other in 0..Faces::UP_COUNT {
            assert!(
                world_up.dot(Faces::axis(up)) >= world_up.dot(Faces::axis(other)),
                "{told}"
            );
        }

        let here = faces.surfaces(up, None);
        let here = here.borrow();
        let middle = in_frame(up, Vec3::new(-2.0, 1.2, 0.0));
        let under = here.landing(middle, Surfaces::NONE);
        assert_ne!(under, Surfaces::NONE, "{told}");
        assert!(
            (here.height_at(under, middle) - height).abs() <= 1e-6,
            "{told}"
        );
        assert!(faces.framed(&pose, up).slope_deg() <= keep, "{told}");
    }
}

/// The room held at a list, its watertight door Wtd shut from the first tick — or given way —
/// as a sinking's pose has it (SinkSchedule). C#'s subclass overrides Posed and calls the
/// base's; here the hook asks a schedule of its own, made as the base is.
struct DoorPose {
    base: SinkSchedule,
    door: String,
    gave_way: bool,
}

impl SinkScheduleHooks for DoorPose {
    fn posed(&self, _schedule: &SinkSchedule, tick: i32) -> Option<ShipPose> {
        let mut pose = self.base.posed(tick);
        pose.doors_shut.insert(self.door.clone(), 1.0);
        if self.gave_way {
            pose.opened.insert(self.door.clone(), 2);
        }

        Some(pose)
    }
}

fn door_pose(heel_deg: f64, freeboard: f64, door: &str, given: bool) -> SinkSchedule {
    let schedule = || {
        SinkSchedule::new(
            Arc::new(tilted(0.0, heel_deg)),
            freeboard,
            Some(sim::sim_rng::SimRng::new(1701)),
            None,
            None,
            None,
            None,
        )
    };
    schedule().with_hooks(Arc::new(DoorPose {
        base: schedule(),
        door: door.to_string(),
        gave_way: given,
    }))
}

#[test]
fn nobody_walks_between_35_and_55_degrees() {
    let rules = deck::rules();
    let uphill = Vec2::new(0.0, -1.0);

    // Below the stand limit a body walks up the slope; in the band it cannot.
    let mut walking = held(
        rules.stand_limit_deg - 5.0,
        Vec3::new(-2.0, FLOOR, 1.0),
        0.0,
        None,
    );
    sims::step_frame(
        &mut walking,
        sims::frame(0, uphill, 0, f64::NAN),
        Ticks::RATE,
    );
    assert!(
        walking.state.seats[0].pos.z < 1.0 - 1.0,
        "up the slope at 30°"
    );
    for heel in [
        rules.stand_limit_deg + 1.0,
        45.0,
        rules.brace_holds_to - 1.0,
    ] {
        let mut sim = held(heel, Vec3::new(-2.0, FLOOR, 1.0), 0.0, None);
        sims::step_frame(&mut sim, sims::frame(0, uphill, 0, f64::NAN), Ticks::RATE);
        assert!(
            sim.state.seats[0].pos.z > 1.0,
            "at {heel}° it slides however it walks"
        );
    }

    // Along the slope it moves: along the corner it slides into.
    let mut along = held(45.0, Vec3::new(-4.5, FLOOR, 1.0), 0.0, None);
    sims::step_ticks(&mut along, Ticks::RATE);
    sims::step_frame(&mut along, moving(0, Vec2::new(1.0, 0.0)), Ticks::RATE / 2);
    let body = &along.state.seats[0];
    assert!(body.pos.x > -3.5, "toward the bow");
    assert!(
        (body.pos.z - (STARBOARD_FACE - rules.body_radius)).abs() <= 1e-3,
        "along the corner"
    );
}

#[test]
fn body_slides_into_the_corner() {
    let rules = deck::rules();
    let mut sim = held(45.0, Vec3::new(-2.0, FLOOR, -1.0), 0.0, None);
    sims::step_ticks(&mut sim, 3 * Ticks::RATE);
    let body = &sim.state.seats[0];
    assert_eq!(sim.state.up[0], DECK_UP, "still on her deck in the band");
    assert_eq!(body.body, PlayerBody::Grounded, "on its feet");
    assert!(
        (body.pos.z - (STARBOARD_FACE - rules.body_radius)).abs() <= 1e-3,
        "in the corner"
    );
    assert!(body.vel.length() <= 1e-3, "at rest there");
}

#[test]
fn brace_holds_up_to_the_band_top() {
    let rules = deck::rules();
    let brace = sims::frame(0, Vec2::ZERO, InputFrame::BRACE, f64::NAN);
    let start = Vec3::new(-2.0, FLOOR, -1.0);
    let mut held_on = held(rules.brace_holds_to - 1.0, start, 0.0, None);
    sims::step_frame(&mut held_on, brace, Ticks::RATE);
    assert!(held_on.state.seats[0].bracing, "braced");
    assert!(
        held_on.state.seats[0].pos.distance_to(start) <= 1e-3,
        "it holds there"
    );

    // Its rules holding a brace only to 45°, the same list throws it off.
    let mut softer = held(rules.brace_holds_to - 1.0, start, 0.0, None);
    let snapshot = softer.snapshot();
    let mut less = (*rules.copy()).clone();
    less.brace_holds_to = 45.0;
    let mut config = sims::config(
        1,
        Some(tilted(0.0, rules.brace_holds_to - 1.0)),
        1,
        Some(room()),
    );
    config.rules = Arc::new(less);
    let mut softer_held = MatchSim::from_snapshot(&snapshot, &Arc::new(config));
    sims::step_frame(&mut softer_held, brace, Ticks::RATE);
    assert!(
        softer_held.state.seats[0].pos.z > start.z + 0.5,
        "past its hold it goes"
    );
    drop(softer);

    // Past the band's top the brace holds nothing: the wall is the floor.
    let mut past = held(rules.brace_holds_to + 1.0, start, 0.0, None);
    sims::step_frame(&mut past, brace, 2 * Ticks::RATE);
    assert_eq!(past.state.up[0], PORT_UP, "the wall is the floor");
    assert!(
        (past.state.seats[0].pos.z - STARBOARD_FACE).abs() <= 1e-4,
        "it fell onto it"
    );
}

#[test]
fn a_match_continues_exactly_as_she_turns_onto_another_face() {
    // She rolls from upright onto her side and on over (D5): the frame the match stands in is
    // in its snapshot, so a sim rebuilt from any snapshot on the way goes on exactly as the
    // match did — through the turn from her decks to her wall, and from her wall to the
    // undersides of her decks.
    let rolling = sinking::scenario_of(
        &[
            [0.0, -10.0, 0.0, 0.0],
            [2.0, -10.0, 0.0, 90.0],
            [4.0, -10.0, 0.0, 180.0],
        ],
        0.0,
    );
    let mut layout = room();
    layout.spawns.push(Vec3::new(2.0, FLOOR, 1.0));
    let config = Arc::new(sims::config(2, Some(rolling), 1, Some(layout)));
    let mut sim = MatchSim::create(&config);
    sims::place(&mut sim, 0, Vec3::new(-2.0, FLOOR, -1.0), 0.0);
    sims::place(&mut sim, 1, Vec3::new(2.0, FLOOR, 1.0), 0.0);
    let frames = |tick: i32| {
        vec![
            Some(sims::frame(0, Vec2::new(1.0, 0.0), 0, 0.0)),
            Some(sims::frame(
                1,
                Vec2::ZERO,
                if tick < 45 { InputFrame::BRACE } else { 0 },
                0.0,
            )),
        ]
    };
    let mut played = vec![sim.snapshot()];
    for tick in 0..5 * Ticks::RATE {
        sim.step(&frames(tick));
        played.push(sim.snapshot());
    }

    let mut ups = Vec::new();
    for snapshot in &played {
        let Some(SnapValue::Ints(up)) = snapshot.get("up") else {
            panic!("a snapshot's up is ints");
        };
        if !ups.contains(&up[0]) {
            ups.push(up[0]);
        }
    }

    assert_eq!(ups, vec![DECK_UP, PORT_UP, KEEL_UP], "deck, wall, under");
    let last = played.len() as i32 - 1;
    for start in (0..last).step_by(3) {
        let mut resumed = MatchSim::from_snapshot(&played[start as usize], &config);
        let ahead = SimMath::min_i32(Ticks::RATE / 2, last - start);
        for offset in 1..=ahead {
            resumed.step(&frames(start + offset - 1));
            assert!(
                snapshots::same(&resumed.snapshot(), &played[(start + offset) as usize]),
                "from tick {start} it left the match at {}",
                start + offset
            );
        }
    }
}

#[test]
fn a_door_that_gave_way_is_open_on_any_face() {
    // Upside down, the room's watertight door stands across its doorway as the pose has it, as
    // on her decks (DoorLeaves): a body walking through is stopped by it shut and passes once
    // it has given way.
    let rules = deck::rules();
    let mut reached = [0.0; 2];
    for gave_way in [false, true] {
        let layout = doored_room();
        let freeboard = layout.freeboard;
        let mut sim = held(180.0, Vec3::new(0.0, FLOOR, 0.0), 0.0, Some(layout));
        sim.schedule = Arc::new(door_pose(180.0, freeboard, WTD, gave_way));
        sims::step_ticks(&mut sim, 3 * Ticks::RATE);
        assert_eq!(sim.state.up[0], KEEL_UP, "she is upside down");
        let toward_starboard = moving(0, Vec2::new(0.0, -1.0));
        sims::step_frame(&mut sim, toward_starboard, 2 * Ticks::RATE);
        reached[usize::from(gave_way)] = sim.state.seats[0].pos.z;
    }

    let leaf = STARBOARD_FACE + 0.1 - (Faces::LEAF_THICKNESS * 0.5);
    assert!(
        (reached[0] - (leaf - rules.body_radius)).abs() <= 1e-3,
        "held back by the leaf: {}",
        reached[0]
    );
    assert!(
        reached[1] > STARBOARD_FACE + 0.2,
        "through the doorway it gave way in: {}",
        reached[1]
    );
}

#[test]
fn no_jump_off_a_face_the_world_turned_under_it() {
    // Kept on her decks however far over she goes (capsized_movement off), a body on her floor
    // rolled 120° has the world's up under it: no take-off, no stamina spent. The Godot test
    // turns the shared sea's switch off while its match is made; here a config reads its own
    // sea, so the match's own is turned off.
    let config = sims::config(1, Some(tilted(0.0, 120.0)), 1, Some(room()));
    let mut sea = sinking::sea();
    sea.capsized_movement = false;
    config.give_sea(sea);
    let mut sim = MatchSim::create(&Arc::new(config));
    sims::place(&mut sim, 0, Vec3::new(-2.0, FLOOR, 0.0), 0.0);
    let stamina = sim.state.seats[0].stamina;
    sims::step_frame(
        &mut sim,
        sims::frame(0, Vec2::ZERO, InputFrame::JUMP, f64::NAN),
        1,
    );
    let body = &sim.state.seats[0];
    assert_eq!(sim.state.up[0], DECK_UP, "still on her decks");
    assert!(!body.jumped, "it does not take off");
    assert_eq!(body.stamina, stamina, "nothing spent");
    assert!(
        body.vel.x.is_finite() && body.vel.y.is_finite() && body.vel.z.is_finite(),
        "nothing thrown"
    );
}
