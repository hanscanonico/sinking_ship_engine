//! FailuresTests (Godot test_failures.gd), on barges so broad their tanks barely lift the sea.

use std::sync::Arc;

use indexmap::IndexMap;

use crate::common::sinking as data;
use crate::flooding::box_barge::BoxBarge;
use sim::shared::Shared;
use sim::sinking::must_sink::Choice;
use sim::sinking::ship_fitting::FittingKind;
use sim::sinking::ship_opening::{OpeningKind, OpeningStart};
use sim::sinking::ship_power::Power;
use sim::sinking::ship_wall::WallAxis;
use sim::sinking::sink_timeline::{Event, EventKind};
use sim::sinking::{Attitude, FloodState, HitDamage, HitMapper, IcebergHit, SeaPhysics};
use sim::sinking::{ShipFitting, ShipOpening, ShipPower, ShipStructure, ShipWall, SinkBake};
use sim::sinking::{SinkFailures, SinkStepper, SinkTimeline};
use sim::{ExactMath, Rect2, ShipLayout, ShipPlatform, SimMath, SimRng, SinkSchedule};
use sim::{Vec2, Vec3};

const LEAK_HEAD: f64 = 1.0;
const COLLAPSE_HEAD: f64 = 3.0;

const FLOOR: f64 = -20.0;

/// Metres: the timeline's millimetre, and its rounding.
const LANDED: f64 = 3e-3;

/// Degrees: a few compartments flooded forward pass it.
const TRIM_LIMIT: f64 = 2.0;

fn within(actual: f64, expected: f64, by: f64, what: &str) {
    assert!(
        (actual - expected).abs() <= by,
        "{what}: {actual:?}, not {expected:?} within {by:?}"
    );
}

fn run(bake: &mut SinkBake) {
    bake.run(SinkBake::EVERY_STEP);
}

#[test]
fn door_leaks_then_collapses_at_its_heads() {
    let mut bake = SinkBake::new(tanks(5.0, "", COLLAPSE_HEAD), flows(), 7200.0, None);
    run(&mut bake);
    let leaks = when(&bake, EventKind::Leaking, "door");
    let gives = when(&bake, EventKind::GaveWay, "door");
    assert!(leaks > 0.0, "it leaks");
    assert!(gives > leaks, "then gives way");
    within(
        across_at(&mut bake, leaks),
        LEAK_HEAD,
        LANDED,
        "at its leak head",
    );
    within(
        across_at(&mut bake, gives),
        COLLAPSE_HEAD,
        LANDED,
        "at its collapse head",
    );
    let heads = bake.heads();
    let times = bake.times();
    let mut weeping = 0.0;
    for (state, &time) in times.iter().enumerate() {
        if time <= leaks {
            assert!(
                heads[(state * 2) + 1] <= FLOOR + 1e-9,
                "the dry tank dry till it leaks"
            );
        } else if time <= gives {
            weeping = heads[(state * 2) + 1] - FLOOR;
        }
    }

    assert!(weeping > 0.0, "a leak passes water");
    assert!(weeping < 0.5, "but little: {weeping}");
}

#[test]
fn a_door_that_never_gives_way_still_leaks_at_its_head() {
    let mut bake = SinkBake::new(tanks(5.0, "", 0.0), flows(), 7200.0, None);
    run(&mut bake);
    let leaks = when(&bake, EventKind::Leaking, "door");
    assert!(leaks > 0.0, "it leaks");
    within(
        across_at(&mut bake, leaks),
        LEAK_HEAD,
        LANDED,
        "at its leak head",
    );
    assert_eq!(
        when(&bake, EventKind::GaveWay, "door"),
        -1.0,
        "and never gives way"
    );
}

#[test]
fn hinged_door_opens_with_the_flow_and_holds_against_it() {
    // 2 m across it, between its two heads.
    let mut with_flow = SinkBake::new(tanks(2.0, "dry", COLLAPSE_HEAD), flows(), 7200.0, None);
    run(&mut with_flow);
    let opened = when(&with_flow, EventKind::GaveWay, "door");
    assert!(opened > 0.0, "pushed the way it opens, it opens");
    within(
        across_at(&mut with_flow, opened),
        LEAK_HEAD,
        LANDED,
        "at its leak head",
    );
    let mut against = SinkBake::new(tanks(2.0, "wet", COLLAPSE_HEAD), flows(), 7200.0, None);
    run(&mut against);
    assert!(
        when(&against, EventKind::Leaking, "door") > 0.0,
        "pushed shut, it weeps"
    );
    assert_eq!(
        when(&against, EventKind::GaveWay, "door"),
        -1.0,
        "and holds"
    );
}

#[test]
fn a_collapse_is_one_way() {
    let stepper = tanks(5.0, "", COLLAPSE_HEAD);
    let mut stepper = stepper.borrow_mut();
    let mut state = stepper.start();
    let door = stepper
        .opening_names()
        .iter()
        .position(|name| name == "door")
        .expect("the door");
    let mut given = false;
    let mut level = false;
    while state.seconds < 7200.0 && !level {
        state = stepper.advance(&state);
        if given {
            assert_eq!(
                state.opened[door],
                SinkFailures::GAVE_WAY,
                "still open at {} s",
                state.seconds
            );
        }

        given = state.opened[door] == SinkFailures::GAVE_WAY;
        level = given && (state.heads[0] - state.heads[1]).abs() < 1e-3;
    }

    assert!(level, "the tanks came level through it");
    let mut bake = SinkBake::new(tanks(5.0, "", COLLAPSE_HEAD), flows(), 7200.0, None);
    run(&mut bake);
    let times = bake
        .timeline()
        .events
        .iter()
        .filter(|happened| happened.kind == EventKind::GaveWay)
        .count();
    assert_eq!(times, 1, "it gives way once");
}

#[test]
fn funnel_falls_along_world_down() {
    let structure = Arc::new(trimming_barge(-4.0, TRIM_LIMIT));
    let sea = sea();
    let stepper = SinkStepper::new(structure, Arc::new(HitDamage::default()), Arc::clone(&sea));
    let mut bake = SinkBake::new(Shared::new(stepper), Arc::clone(&sea), 3600.0, None);
    run(&mut bake);
    let falling: Option<Event> = bake
        .events()
        .into_iter()
        .rfind(|happened| happened.kind == EventKind::FunnelFalling);
    let falling = falling.expect("the funnel falls");
    let state = bake
        .times()
        .iter()
        .position(|&time| time == falling.seconds)
        .expect("a state at its fall");
    let rotation: Vec<f64> = bake.rotations()[state * 9..state * 9 + 9].to_vec();
    let trim = BoxBarge::trim_deg(&rotation);
    within(
        trim,
        TRIM_LIMIT,
        0.05,
        "as her trim passes its stays' limit",
    );
    assert!(falling.along.x > 0.99, "toward her bow: {}", falling.along);
    within(
        falling.along.length(),
        1.0,
        1e-5,
        "a way, in her deck's plane",
    );

    let drop = |way: Vec2| (rotation[3] * way.x) + (rotation[5] * way.y);
    for turn in [-0.2, 0.2] {
        let other = Vec2::new(
            (falling.along.x * ExactMath::cos(turn)) - (falling.along.y * ExactMath::sin(turn)),
            (falling.along.x * ExactMath::sin(turn)) + (falling.along.y * ExactMath::cos(turn)),
        );
        assert!(drop(falling.along) < drop(other), "no way drops faster");
    }

    assert!(
        falling.warned < falling.seconds - sea.fall_warning + 1e-6,
        "creaking first"
    );
}

#[test]
fn funnel_on_the_wheelhouse_collapses_its_roof() {
    let mut outcomes: IndexMap<i32, Vec<String>> = IndexMap::new();
    for funnel_x in [-4.0, 4.0] {
        let structure = Arc::new(trimming_barge(funnel_x, TRIM_LIMIT));
        let layout = Arc::new(ShipLayout {
            platforms: vec![
                platform(
                    "deck",
                    Rect2::new(Vec2::new(-20.0, -5.0), Vec2::new(40.0, 10.0)),
                    5.0,
                ),
                platform(
                    "roof",
                    Rect2::new(Vec2::new(-2.0, -2.0), Vec2::new(4.0, 4.0)),
                    7.5,
                ),
            ],
            structure: Some(Arc::clone(&structure)),
            ..Default::default()
        });
        let schedule = schedule(structure, &layout);
        let fall = schedule.pose_at(1 << 30).falls[0].clone();
        let landed = schedule.pose_at(fall.lands_at);
        let before = schedule.pose_at(fall.lands_at - 1);
        outcomes.insert(funnel_x as i32, landed.collapsed.clone());
        if funnel_x < 0.0 {
            assert!(
                before.collapsing.iter().any(|name| name == "roof"),
                "the roof telegraphed as it falls"
            );
            assert!(
                !before.collapsed.iter().any(|name| name == "roof"),
                "still standing a tick before"
            );
        }
    }

    assert_eq!(
        outcomes[&-4],
        ["roof"],
        "the roof in its way collapses as it lands"
    );
    assert!(
        outcomes[&4].is_empty(),
        "nothing in its way, nothing collapses"
    );
}

fn platform(platform_name: &str, area: Rect2, height: f64) -> ShipPlatform {
    ShipPlatform {
        name: platform_name.to_string(),
        area,
        height,
        ..Default::default()
    }
}

/// From no hit at all: holed as her data has her.
fn schedule(structure: Arc<ShipStructure>, layout: &Arc<ShipLayout>) -> SinkSchedule {
    let sea = sea();
    let damage = Arc::new(HitDamage::default());
    let stepper = SinkStepper::new(
        Arc::clone(&structure),
        Arc::clone(&damage),
        Arc::clone(&sea),
    );
    let choice = Choice {
        hit: Some(Arc::new(IcebergHit::default())),
        damage: Some(damage),
        timeline: Some(Arc::new(SinkTimeline::bake(
            Shared::new(stepper),
            &sea,
            3600.0,
        ))),
        ..Default::default()
    };
    let scenario = data::scenario("steamer_open_sea");
    let mut schedule = SinkSchedule::new(
        Arc::new(scenario),
        3.0,
        Some(SimRng::new(1)),
        Some(structure),
        Some(sea),
        Some(Arc::new(choice)),
        Some(data::root()),
    );
    schedule.place_falls(layout, 1.0, &data::grid());
    schedule
}

#[test]
fn generator_cell_flooding_puts_the_lights_out() {
    let sea = sea();
    for minutes in [0.0, 1.0] {
        let what = format!("{minutes} min");
        let stepper = SinkStepper::new(
            Arc::new(powered_barge(minutes, false, false)),
            Arc::new(HitDamage::default()),
            Arc::clone(&sea),
        );
        let mut bake = SinkBake::new(Shared::new(stepper), Arc::clone(&sea), 3600.0, None);
        run(&mut bake);
        let stopped = when(&bake, EventKind::PowerLost, "generator");
        let dark = when(&bake, EventKind::LightsOut, "");
        assert!(stopped > 0.0, "{what}: the generator stops");
        let state = bake
            .times()
            .iter()
            .position(|&time| time == stopped)
            .expect("a state at its stop");
        let depth = bake.heads()[state] - (-3.0);
        within(
            depth,
            0.5,
            LANDED,
            &format!("{what}: as 0.5 m stands over its foot"),
        );
        within(
            dark - stopped,
            minutes * 60.0,
            1e-3,
            &format!("{what}: dark after"),
        );
        let lits = bake.lits();
        assert_eq!(
            i32::from(lits[state - 1]),
            Power::Main as i32,
            "{what}: lit till then"
        );
        let after = if minutes > 0.0 {
            Power::Emergency
        } else {
            Power::Dark
        };
        assert_eq!(
            i32::from(lits[state]),
            after as i32,
            "{what}: then on what is left"
        );
        assert_eq!(
            i32::from(lits[lits.len() - 1]),
            Power::Dark as i32,
            "{what}: and dark"
        );
    }
}

fn listed(list_deg: f64) -> Vec<f64> {
    Attitude::rolled(&Attitude::level(), list_deg * SimMath::PI / 180.0)
}

/// Her water far under her floor at any list.
fn dry_state(cells: usize) -> FloodState {
    FloodState {
        heads: vec![-100.0; cells],
        ..Default::default()
    }
}

#[test]
fn power_has_hysteresis() {
    // Limit 25°, recovers 3° back from it.
    let structure = Arc::new(powered_barge(30.0, false, false));
    let power = ShipPower::new(structure, sea());
    let mut state = dry_state(1);
    power.start(&mut state);
    let mut powers = Vec::new();
    for list_deg in [20.0, 26.0, 23.0, 21.0] {
        let mut next = state.copy();
        next.rotation = listed(list_deg);
        power.follow(&state, &mut next, 1.0);
        powers.push(next.power);
        state = next;
    }

    let main = Power::Main as i32;
    let emergency = Power::Emergency as i32;
    assert_eq!(
        powers,
        [main, emergency, emergency, main],
        "off past it, on 3° back"
    );
}

#[test]
fn pumps_run_only_on_main_power() {
    for minutes in [30.0, 0.0] {
        let structure = Arc::new(pumped(powered_barge(minutes, false, false), 0.05));
        let power = ShipPower::new(Arc::clone(&structure), sea());
        let mut state = dry_state(1);
        power.start(&mut state);
        let room = f64::from(structure.cell_named("engine_room"));
        let what = format!("{minutes} min");
        assert_eq!(power.pumping(&state), [room, 0.05], "{what}: it pumps");
        let mut listed_state = state.copy();
        listed_state.rotation = listed(30.0);
        power.follow(&state, &mut listed_state, 1.0);
        assert_ne!(
            listed_state.power,
            Power::Main as i32,
            "{what}: her generator stopped"
        );
        assert!(
            power.pumping(&listed_state).is_empty(),
            "{what}: and her pump with it"
        );
    }
}

#[test]
fn a_pump_beats_a_hole_while_its_generator_runs() {
    // 0.05 m² under 3 m of sea lets in about 0.23 m³/s, against the pump's 0.5.
    let sea = sea();
    let stepper = SinkStepper::new(
        Arc::new(pumped(powered_barge(0.0, false, false), 0.5)),
        Arc::new(HitDamage::default()),
        Arc::clone(&sea),
    );
    let mut pumped_bake = SinkBake::new(Shared::new(stepper), Arc::clone(&sea), 3600.0, None);
    run(&mut pumped_bake);
    assert_eq!(
        when(&pumped_bake, EventKind::PowerLost, "generator"),
        -1.0,
        "never drowned"
    );
    let deepest = pumped_bake
        .heads()
        .into_iter()
        .fold(f64::NEG_INFINITY, SimMath::max);
    assert!(
        deepest < -3.0 + 0.5,
        "the water kept under its drowning depth: {deepest}"
    );
    let stepper = SinkStepper::new(
        Arc::new(powered_barge(0.0, false, false)),
        Arc::new(HitDamage::default()),
        Arc::clone(&sea),
    );
    let mut unpumped = SinkBake::new(Shared::new(stepper), Arc::clone(&sea), 3600.0, None);
    run(&mut unpumped);
    assert!(
        when(&unpumped, EventKind::PowerLost, "generator") > 0.0,
        "unpumped, it drowns"
    );
}

#[test]
fn a_door_in_a_face_out_of_the_gashs_reach_keeps_its_heads() {
    let (structure, door) = faced_bulkhead();
    let damage = gash_ending_at(&structure, 54.6);
    assert_eq!(
        damage.weakened,
        ["bulkhead_e"],
        "the bulkhead beside its end"
    );
    assert_eq!(
        SinkFailures::kept_share(&structure, &damage, &door),
        1.0,
        "3.1 m from it: all of them"
    );
}

#[test]
fn a_door_in_a_face_the_gash_ends_beside_is_weakened() {
    let (structure, door) = faced_bulkhead();
    let damage = gash_ending_at(&structure, 52.0);
    assert_eq!(
        damage.weakened,
        ["bulkhead_e_face"],
        "the face beside its end"
    );
    assert_eq!(
        SinkFailures::kept_share(&structure, &damage, &door),
        0.5,
        "half its heads"
    );
}

#[test]
fn her_mains_stop_once_no_boiler_room_stays_dry() {
    // The generator drowns at 0.5 m; the last names no boiler room.
    let mut powers = Vec::new();
    let steamed = [true, true, false];
    let over = [0.4, 0.6, 0.6];
    for which in 0..3 {
        let structure = Arc::new(powered_barge(30.0, true, steamed[which]));
        let power = ShipPower::new(Arc::clone(&structure), sea());
        let mut state = dry_state(2);
        let stokehold = structure.cell_named("stokehold") as usize;
        state.heads[stokehold] = -3.0 + over[which];
        assert_eq!(
            structure.cells.len(),
            2,
            "her engine room and her stokehold"
        );
        power.start(&mut state);
        let mut next = state.copy();
        power.follow(&state, &mut next, 1.0);
        powers.push(next.power);
    }

    let main = Power::Main as i32;
    let emergency = Power::Emergency as i32;
    assert_eq!(powers, [main, emergency, main], "dry, drowned, none named");
}

fn sea() -> Arc<SeaPhysics> {
    Arc::new(data::sea())
}

/// Only water moving: she stays level, her cells' air free.
fn flows() -> Arc<SeaPhysics> {
    let mut flows = data::sea();
    flows.attitude = false;
    flows.air = false;
    Arc::new(flows)
}

/// `opens_toward` empty for a sliding door; `collapse_head` 0 for never.
fn tanks(sea_over_floor: f64, opens_toward: &str, collapse_head: f64) -> Shared<SinkStepper> {
    let mut barge = BoxBarge::new(1000.0, 1000.0, 40.0, sea_over_floor, 10.0);
    barge.section_length = 250.0;
    barge.cell(
        "wet",
        Vec3::new(0.0, FLOOR, 0.0),
        Vec3::new(10.0, 0.0, 10.0),
        1.0,
    );
    barge.cell(
        "dry",
        Vec3::new(10.0, FLOOR, 0.0),
        Vec3::new(20.0, 0.0, 10.0),
        1.0,
    );
    barge.hole("wet", Vec3::new(5.0, FLOOR, 5.0), 0.1, true);
    barge.openings.push(ShipOpening {
        name: "door".to_string(),
        kind: OpeningKind::Door,
        joins: vec!["wet".to_string(), "dry".to_string()],
        centre: Vec3::new(10.0, FLOOR + 1.0, 5.0),
        size: Vec3::new(0.0, 2.0, 1.0),
        starts: OpeningStart::Shut,
        leak_head: LEAK_HEAD,
        collapse_head,
        leak_area: 0.005,
        opens_toward: opens_toward.to_string(),
        ..Default::default()
    });
    let mut structure = barge.structure();

    // Her keel moved to the tanks' floor.
    for section in &mut structure.sections {
        for point in &mut section.outline {
            *point = *point + Vec2::new(0.0, FLOOR - barge.keel());
        }
    }

    structure.keel_y = FLOOR;
    structure.waterline_y = FLOOR + sea_over_floor;
    let centre = structure.mass[0].centre;
    structure.mass[0].centre = Vec3::new(centre.x, FLOOR + 5.0, centre.z);
    Shared::new(SinkStepper::new(
        Arc::new(structure),
        Arc::new(HitDamage::default()),
        flows(),
    ))
}

fn powered_barge(minutes: f64, stokehold: bool, steamed: bool) -> ShipStructure {
    let mut barge = BoxBarge::new(40.0, 10.0, 8.0, 3.0, 3.0);
    barge.section_length = 2.0;
    barge
        .cell(
            "engine_room",
            Vec3::new(-5.0, -3.0, -5.0),
            Vec3::new(5.0, 1.0, 5.0),
            1.0,
        )
        .rooms = vec!["engine room".to_string()];
    if stokehold {
        barge.cell(
            "stokehold",
            Vec3::new(5.0, -3.0, -5.0),
            Vec3::new(15.0, 1.0, 5.0),
            1.0,
        );
    }

    barge.hole("engine_room", Vec3::new(0.0, -3.0, 0.0), 0.05, true);
    barge.vent("engine_room", Vec3::new(0.0, 1.0, 0.0), 0.5);
    barge.fittings.push(ShipFitting {
        kind: FittingKind::Generator,
        name: "generator".to_string(),
        cell: "engine_room".to_string(),
        base: Vec3::new(0.0, -3.0, 2.0),
        drowns_at: 0.5,
        list_limit_deg: 25.0,
        trim_limit_deg: 12.0,
        recovers_deg: 3.0,
        emergency_minutes: minutes,
        emergency_cells: vec!["engine_room".to_string()],
        boiler_cells: if steamed {
            vec!["stokehold".to_string()]
        } else {
            Vec::new()
        },
        ..Default::default()
    });
    barge.structure()
}

/// `rate` in m³ a second.
fn pumped(mut structure: ShipStructure, rate: f64) -> ShipStructure {
    structure.fittings.push(ShipFitting {
        kind: FittingKind::Pump,
        name: "pump".to_string(),
        cell: "engine_room".to_string(),
        rate,
        ..Default::default()
    });
    structure
}

/// A bulkhead and its stretch in a bunker's face 2.5 m aft, a door in that stretch.
fn faced_bulkhead() -> (ShipStructure, ShipOpening) {
    let wall = |name: &str, at: f64, cells: [&str; 2]| ShipWall {
        name: name.to_string(),
        at,
        cells: cells.iter().map(|cell| cell.to_string()).collect(),
        axis: WallAxis::Across,
        span: Vec2::new(-10.0, 10.0),
        bottom: -19.0,
        top: -3.0,
        ..Default::default()
    };
    let mut structure = ShipStructure::default();
    structure.walls = vec![
        wall("bulkhead_e", 54.0, ["room", "tunnel"]),
        wall("bulkhead_e_face", 51.5, ["tunnel", "next_room"]),
    ];
    let door = ShipOpening {
        joins: vec!["next_room".to_string(), "tunnel".to_string()],
        centre: Vec3::new(51.5, -17.0, 2.875),
        size: Vec3::new(0.0, 2.1, 1.1),
        ..Default::default()
    };
    (structure, door)
}

/// HitMapper.Weaken is private in C# and Godot; the Godot test calls it all the same.
fn gash_ending_at(structure: &ShipStructure, end_x: f64) -> HitDamage {
    let mut damage = HitDamage {
        weakened_to: 0.5,
        ..Default::default()
    };
    let ends = [end_x, -17.0, 9.0, end_x + 60.0, -17.0, 9.0];
    HitMapper::weaken(structure, 1.0, &ends, &mut damage);
    damage
}

/// -1 for none.
fn when(bake: &SinkBake, kind: EventKind, named: &str) -> f64 {
    bake.events()
        .iter()
        .find(|happened| happened.kind == kind && happened.name == named)
        .map_or(-1.0, |happened| happened.seconds)
}

/// Each tank's head no lower than the door's sill.
fn across_at(bake: &mut SinkBake, seconds: f64) -> f64 {
    let state = bake
        .times()
        .iter()
        .position(|&time| time == seconds)
        .unwrap_or_else(|| panic!("a state stands at {seconds} s"));
    let heads = bake.heads();
    SimMath::max(heads[state * 2], FLOOR) - SimMath::max(heads[(state * 2) + 1], FLOOR)
}

/// Holed forward of amidships; the funnel crushes a roof the layout may put forward of it.
fn trimming_barge(funnel_x: f64, trim_deg: f64) -> ShipStructure {
    let mut barge = BoxBarge::new(40.0, 10.0, 8.0, 3.0, 3.5);
    barge.section_length = 1.0;
    barge.cell(
        "bow_room",
        Vec3::new(10.0, -3.0, -5.0),
        Vec3::new(20.0, 5.0, 5.0),
        1.0,
    );
    barge.hole("bow_room", Vec3::new(15.0, -3.0, 0.0), 0.5, true);
    barge.vent("bow_room", Vec3::new(15.0, 5.0, 0.0), 0.5);
    barge.fittings.push(ShipFitting {
        kind: FittingKind::Funnel,
        name: "funnel".to_string(),
        base: Vec3::new(funnel_x, 5.0, 0.0),
        height: 5.0,
        radius: 0.5,
        list_limit_deg: 60.0,
        trim_limit_deg: trim_deg,
        fall_time: 1.0,
        crushes: vec!["roof".to_string()],
        ..Default::default()
    });
    barge.structure()
}
