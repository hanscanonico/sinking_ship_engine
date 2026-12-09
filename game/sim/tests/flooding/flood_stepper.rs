//! SinkStepper against closed forms: two tanks levelling, tanks filling through an orifice and a
//! chain, a sill's weir law, water conserved, a pure bake, and a box barge settling to 6.25 m or
//! resting on a shallow bottom.

use std::sync::Arc;

use crate::common::flooding::{held_at, root, structure};
use crate::common::sinking::scenario;
use sim::shared::Shared;
use sim::sinking::ship_opening::OpeningKind;
use sim::sinking::sink_timeline::{EventKind, SinkTimeline, TimelineEnd};
use sim::sinking::{
    Attitude, FloodCell, FloodState, HitDamage, HitMapper, HullSection, IcebergHit, MassItem,
    SeaPhysics, ShipOpening, ShipStructure, SinkStepper,
};
use sim::{SeedStreams, SimMath, Vec2, Vec3};

const SEA_DENSITY: f64 = 1025.0;

/// A barge so broad the water in her tanks barely moves the sea up her.
const BROAD: f64 = 1000.0;

fn within(actual: f64, expected: f64, by: f64, what: &str) {
    assert!(
        SimMath::abs(actual - expected) <= by,
        "{what}: {actual:?}, not {expected:?} within {by:?}"
    );
}

#[test]
fn two_tanks_level_in_100_s() {
    let mut stepper = two_tanks();

    // 2 √4 / (0.6 × 0.5 × √(2g) × (1/100 + 1/50)).
    let expected = 4.0 / (0.6 * 0.5 * SimMath::sqrt(2.0 * 9.81) * 0.03);
    within(expected, 100.3, 0.05, "the closed form");
    let start = filled(&mut stepper, &[6.0, 2.0]);
    let at_a_tenth = levelled(&mut stepper, start, 0.1).seconds;
    within(
        at_a_tenth,
        expected,
        expected * 0.01,
        "levels in 100.3 s ± 1%",
    );
    let start = filled(&mut stepper, &[6.0, 2.0]);
    let at_a_second = levelled(&mut stepper, start, 1.0).seconds;
    within(
        at_a_second,
        expected,
        expected * 0.01,
        "at the bake's 1 s step too",
    );
    let start = filled(&mut stepper, &[6.0, 2.0]);
    let mut state = levelled(&mut stepper, start, 30.0);
    for _ in 0..10 {
        state = stepper.step(&state, 30.0);
        within(
            stepper.head(0, state.water[0]),
            stepper.head(1, state.water[1]),
            1e-9,
            "level and still at a 30 s step",
        );
    }

    within(
        stepper.head(0, state.water[0]),
        700.0 / 150.0,
        1e-9,
        "at the shared level",
    );
}

#[test]
fn a_doorway_half_under_levels_without_a_slosh_at_a_30_s_step() {
    // The lower side's water stands inside the doorway, so its flow has no closed form over
    // the step (an orifice under it, a weir over it): only the levelling cap keeps a 30 s step
    // from throwing the water past the level and back (R22).
    let tanks = vec![
        cell("big", Vec3::new(0.0, 0.0, 0.0), Vec3::new(10.0, 10.0, 10.0)),
        cell(
            "small",
            Vec3::new(10.0, 0.0, 0.0),
            Vec3::new(15.0, 10.0, 10.0),
        ),
    ];
    let doorway = opening(
        "doorway",
        &["big", "small"],
        Vec3::new(10.0, 1.05, 5.0),
        Vec3::new(0.0, 2.1, 1.1),
    );
    let structure = barge(
        Hull {
            length: BROAD,
            beam: BROAD,
            keel: -20.0,
            deck: 20.0,
            draught: 10.0,
            count: 8,
        },
        tanks,
        vec![doorway],
    );
    let mut stepper = stepper_of(structure, flows());
    let mut state = filled(&mut stepper, &[6.0, 0.5]);
    for _ in 0..10 {
        state = stepper.step(&state, 30.0);
        let difference = stepper.head(0, state.water[0]) - stepper.head(1, state.water[1]);
        assert!(
            difference >= -1e-9,
            "never past the level, at {} s",
            state.seconds
        );
    }

    let level = ((6.0 * 100.0) + (0.5 * 50.0)) / 150.0;
    within(
        stepper.head(0, state.water[0]),
        level,
        1e-9,
        "level and still",
    );
    within(
        stepper.head(1, state.water[1]),
        level,
        1e-9,
        "on both sides",
    );
}

#[test]
fn tank_fills_from_the_sea_in_the_closed_form_time() {
    let tank = vec![cell(
        "tank",
        Vec3::new(0.0, 0.0, 0.0),
        Vec3::new(10.0, 10.0, 10.0),
    )];
    let hole = opening(
        "hole",
        &["tank", ShipOpening::SEA],
        Vec3::new(0.0, 0.5, 5.0),
        Vec3::new(0.0, 1.0, 0.25),
    );
    let structure = barge(
        Hull {
            length: BROAD,
            beam: BROAD,
            keel: -2.0,
            deck: 20.0,
            draught: 8.0,
            count: 8,
        },
        tank,
        vec![hole],
    );
    let mut stepper = stepper_of(structure, flows());
    let mut state = filled(&mut stepper, &[1.0]);
    let sea = state.sea;
    within(sea, 6.0, 1e-6, "the sea 5 m over the tank's water");

    // 2 A √Δ / (0.6 a √(2g)), the sea held.
    let expected =
        2.0 * 100.0 * SimMath::sqrt(sea - 1.0) / (0.6 * 0.25 * SimMath::sqrt(2.0 * 9.81));
    while state.seconds < 2.0 * expected && stepper.head(0, state.water[0]) < state.sea - 1e-9 {
        state = stepper.step(&state, 1.0);
    }

    within(
        state.seconds,
        expected,
        expected * 0.01,
        "filled in the closed-form time",
    );
    within(
        stepper.head(0, state.water[0]),
        state.sea,
        1e-6,
        "to the sea's level",
    );
}

#[test]
fn tank_fills_through_a_full_tank_in_the_series_orifice_time() {
    // The full tank has no surface to rise: the push of the sea passes straight through it
    // (§5b.1), as through one orifice of the two in series, at the bake's 1 s step.
    let expected = series_time(&[2.0, 25.0], 4.0, 0.01);
    within(expected, 71.7, 0.05, "the series form");
    let at_a_second = filled_through_full(&[25.0], 6.0, 1.0);
    within(
        at_a_second,
        expected,
        expected * 0.05,
        "71.7 s ± 5% at a 1 s step",
    );
    let at_a_tenth = filled_through_full(&[25.0], 6.0, 0.1);
    within(
        at_a_tenth,
        expected,
        expected * 0.05,
        "and at a tenth of one",
    );
}

#[test]
fn tank_fills_through_a_chain_of_full_tanks_in_the_series_orifice_time() {
    // The sea, two full tanks one over the other, and the tank filling over them.
    let expected = series_time(&[2.0, 4.0, 4.0], 4.0, 0.01);
    within(expected, 87.6, 0.05, "the series form");
    let at_a_second = filled_through_full(&[4.0, 4.0], 8.0, 1.0);
    within(
        at_a_second,
        expected,
        expected * 0.05,
        "87.6 s ± 5% at a 1 s step",
    );
}

#[test]
fn sure_hit_sinks_her_alike_at_a_second_and_a_twentieth() {
    // The flooding converges at the bake's step: a twentieth of it changes when she is gone by
    // under a tenth.
    let structure = Arc::new(structure("steamer"));
    let scenario = scenario("steamer_open_sea");
    let damage = HitMapper::map_explicit(
        structure.sure_hit.as_ref().expect("a sure hit"),
        &structure,
        scenario.hit.as_ref().expect("a hit"),
    );
    let mut gone = Vec::new();
    for seconds in [1.0, 0.05] {
        let sea = Arc::new(held_at(seconds));
        let stepper = SinkStepper::new(structure.clone(), damage.clone(), sea.clone());
        let timeline = SinkTimeline::bake(Shared::new(stepper), &sea, scenario.bake_cap);
        assert!(timeline.is_gone(), "gone at a {seconds} s step");
        gone.push(timeline.gone_at);
    }

    within(
        gone[0],
        gone[1],
        gone[1] * 0.1,
        "gone at 1 s within 10% of 0.05 s",
    );
}

#[test]
fn spill_over_a_sill_matches_the_weir_law() {
    let cells = vec![
        cell(
            "upstream",
            Vec3::new(0.0, 0.0, 0.0),
            Vec3::new(400.0, 5.0, 400.0),
        ),
        cell(
            "downstream",
            Vec3::new(400.0, 0.0, 0.0),
            Vec3::new(410.0, 5.0, 400.0),
        ),
    ];

    // A wall 2 m high with a 3 m sill-wide gap over it, up to the deck.
    let mut gap = opening(
        "over_the_wall",
        &["upstream", "downstream"],
        Vec3::new(400.0, 3.5, 200.0),
        Vec3::new(0.0, 3.0, 3.0),
    );
    gap.kind = OpeningKind::OverWall;
    let structure = barge(
        Hull {
            length: BROAD,
            beam: BROAD,
            keel: -20.0,
            deck: 20.0,
            draught: 10.0,
            count: 8,
        },
        cells,
        vec![gap],
    );
    let mut stepper = stepper_of(structure, flows());
    for depth in [0.1, 0.4, 1.2] {
        let state = filled(&mut stepper, &[2.0 + depth, 0.0]);
        let seconds = 0.01;
        let next = stepper.step(&state, seconds);
        let weir = 2.0 / 3.0 * 0.6 * 3.0 * SimMath::sqrt(2.0 * 9.81) * SimMath::pow(depth, 1.5);
        within(
            next.moved[0] / seconds,
            weir,
            weir * 1e-3,
            &format!("{depth} m over the sill"),
        );
    }
}

#[test]
fn water_is_never_made_or_lost() {
    let structure = Arc::new(structure("steamer"));
    let scenario = scenario("steamer_open_sea");
    let bands = scenario.hit.clone().expect("a hit");
    for seed_value in [1701, 5] {
        let mut stream = SeedStreams::derive(seed_value, "sink");
        let hit = Arc::new(IcebergHit::draw(&bands, &mut stream));
        let damage = HitMapper::map(&hit, &structure, &bands, &mut stream);
        let mut stepper = SinkStepper::new(structure.clone(), damage, Arc::new(sea()));
        let mut state = stepper.start();
        let mut worst: f64 = 0.0;
        for _ in 0..3600 {
            state = stepper.step(&state, 1.0);
            worst = SimMath::max(
                worst,
                SimMath::abs(state.total() - state.sea_given) / SimMath::max(state.total(), 1.0),
            );
        }

        assert!(
            worst < 1e-9,
            "seed {seed_value}: her water is what the sea gave, to 10⁻⁹: {worst:?}"
        );
        assert!(state.total() > 0.0, "seed {seed_value} took water");
    }
}

#[test]
fn bake_is_pure_in_its_inputs() {
    let structure = Arc::new(structure("steamer"));
    let scenario = scenario("steamer_open_sea");
    let bands = scenario.hit.clone().expect("a hit");
    let mut digests = Vec::new();
    for _ in 0..2 {
        let mut stream = SeedStreams::derive(1701, "sink");
        let hit = Arc::new(IcebergHit::draw(&bands, &mut stream));
        let damage = HitMapper::map(&hit, &structure, &bands, &mut stream);
        let stepper = SinkStepper::new(structure.clone(), damage, Arc::new(sea()));
        let timeline = SinkTimeline::bake(Shared::new(stepper), &Arc::new(sea()), 3600.0);
        digests.push(timeline.digest());
    }

    assert_eq!(digests[0], digests[1], "the same state hash twice");
}

#[test]
fn box_barge_with_its_middle_flooded_settles_to_625_m() {
    // 40 m long, 8 m wide, 10 m deep, floating 5 m deep; the middle 8 m holed at the keel, a
    // hatch on deck letting its air out: lost buoyancy puts her 5 × 40 / 32 = 6.25 m deep — to
    // the 10 µm her heave has left in it when she lies still, level, the hole in her middle.
    let stepper = stepper_of(middle_holed_barge(), sea());
    let timeline = SinkTimeline::bake(Shared::new(stepper), &Arc::new(sea()), 3600.0);
    assert_eq!(
        timeline.end,
        TimelineEnd::Afloat,
        "she floats once the water stops"
    );
    let last = (timeline.count() - 1) as usize;
    let sea = timeline.seas[last];
    within(sea - -10.0, 6.25, 1e-5, "6.25 m deep");
    within(timeline.heads[last], sea, 1e-5, "flooded to the sea");
    let rotation = &timeline.rotations[last * 9..(last * 9) + 9];
    assert!(Attitude::squareness(rotation) < 1e-12, "square");
    let level = Attitude::level();
    for index in 0..9 {
        within(
            rotation[index],
            level[index],
            1e-12,
            &format!("level, entry {index}"),
        );
    }
}

#[test]
fn box_barge_flooded_over_a_shallow_bottom_rests_on_it() {
    // The barge over a bottom 5.8 m down, shallower than the 6.25 m she would settle to: she
    // comes down level, the bottom taking the 115 m³ her lift lost on her twenty keel corners
    // (800 m³ a metre each, so 7 mm), and she rests aground with her deck dry.
    let damage = HitDamage {
        sea_depth: 5.8,
        ..HitDamage::default()
    };
    let stepper = SinkStepper::new(
        Arc::new(middle_holed_barge()),
        Arc::new(damage),
        Arc::new(sea()),
    );
    let timeline = SinkTimeline::bake(Shared::new(stepper), &Arc::new(sea()), 3600.0);
    assert_eq!(
        timeline.end,
        TimelineEnd::Aground,
        "at rest on the bottom, her deck dry"
    );
    let touched = timeline
        .events
        .iter()
        .any(|happened| happened.kind == EventKind::Grounded);
    assert!(touched, "she touches the bottom");
    let last = (timeline.count() - 1) as usize;
    let keel = timeline.seas[last] - -10.0;
    assert!(
        (5.8..=5.81).contains(&keel),
        "her keel on it, millimetres in: {keel:?}"
    );
    let rotation = &timeline.rotations[last * 9..(last * 9) + 9];
    let level = Attitude::level();
    for index in 0..9 {
        within(
            rotation[index],
            level[index],
            1e-6,
            &format!("level, entry {index}"),
        );
    }
}

#[test]
fn a_bottom_out_of_her_reach_changes_nothing() {
    // A bottom deeper than she ever reaches pushes on nothing: her bake over it is her bake
    // over no bottom at all, state for state (D4).
    let mut digests = Vec::new();
    for depth in [f64::INFINITY, 200.0] {
        let damage = HitDamage {
            sea_depth: depth,
            ..HitDamage::default()
        };
        let stepper = SinkStepper::new(
            Arc::new(middle_holed_barge()),
            Arc::new(damage),
            Arc::new(sea()),
        );
        digests.push(SinkTimeline::bake(Shared::new(stepper), &Arc::new(sea()), 3600.0).digest());
    }

    assert_eq!(digests[0], digests[1], "the same bake");
}

fn middle_holed_barge() -> ShipStructure {
    let middle = vec![cell(
        "middle",
        Vec3::new(-4.0, -10.0, -4.0),
        Vec3::new(4.0, 0.0, 4.0),
    )];
    let hole = opening(
        "hole",
        &["middle", ShipOpening::SEA],
        Vec3::new(0.0, -10.0, 0.0),
        Vec3::new(1.0, 0.0, 1.0),
    );
    let hatch = opening(
        "hatch",
        &["middle", ShipOpening::SKY],
        Vec3::new(0.0, 0.0, 0.0),
        Vec3::new(1.0, 0.0, 1.0),
    );
    barge(
        Hull {
            length: 40.0,
            beam: 8.0,
            keel: -10.0,
            deck: 0.0,
            draught: 5.0,
            count: 10,
        },
        middle,
        vec![hole, hatch],
    )
}

fn sea() -> SeaPhysics {
    SeaPhysics::load_default(&root()).expect("the sea")
}

fn flows() -> SeaPhysics {
    let mut flows = without_air();
    flows.attitude = false;
    flows
}

fn without_air() -> SeaPhysics {
    let mut without = sea();
    without.air = false;
    without
}

fn stepper_of(structure: ShipStructure, sea: SeaPhysics) -> SinkStepper {
    SinkStepper::new(
        Arc::new(structure),
        Arc::new(HitDamage::default()),
        Arc::new(sea),
    )
}

fn cell(name: &str, low: Vec3, high: Vec3) -> FloodCell {
    FloodCell {
        name: name.into(),
        low,
        high,
        permeability: 1.0,
        ..FloodCell::default()
    }
}

fn opening(name: &str, joins: &[&str], centre: Vec3, size: Vec3) -> ShipOpening {
    ShipOpening {
        name: name.into(),
        kind: if size.y > 0.0 {
            OpeningKind::Door
        } else {
            OpeningKind::Stairwell
        },
        joins: joins.iter().map(|join| (*join).to_string()).collect(),
        centre,
        size,
        ..ShipOpening::default()
    }
}

/// A box barge's hull: so long and broad, of count sections from her keel to her deck,
/// floating draught deep.
#[derive(Clone, Copy)]
struct Hull {
    length: f64,
    beam: f64,
    keel: f64,
    deck: f64,
    draught: f64,
    count: i32,
}

/// A box barge of a hull, her cells and openings these.
fn barge(hull: Hull, cells: Vec<FloodCell>, openings: Vec<ShipOpening>) -> ShipStructure {
    let Hull {
        length,
        beam,
        keel,
        deck,
        draught,
        count,
    } = hull;
    let mut structure = ShipStructure::default();
    for index in 0..count {
        structure.sections.push(HullSection {
            x: (-length * 0.5) + (length * (f64::from(index) + 0.5) / f64::from(count)),
            length: length / f64::from(count),
            outline: vec![
                Vec2::new(-beam * 0.5, keel),
                Vec2::new(beam * 0.5, keel),
                Vec2::new(beam * 0.5, deck),
                Vec2::new(-beam * 0.5, deck),
            ],
        });
    }

    structure.mass.push(MassItem {
        name: "barge".into(),
        mass: length * beam * draught * SEA_DENSITY,
        centre: Vec3::new(0.0, keel, 0.0),
        along: Vec2::new(-length * 0.5, length * 0.5),
    });
    structure.cells = cells;
    structure.openings = openings;
    structure.waterline_y = keel + draught;
    structure.keel_y = keel;
    structure
}

fn two_tanks() -> SinkStepper {
    let tanks = vec![
        cell("big", Vec3::new(0.0, 0.0, 0.0), Vec3::new(10.0, 10.0, 10.0)),
        cell(
            "small",
            Vec3::new(10.0, 0.0, 0.0),
            Vec3::new(15.0, 10.0, 10.0),
        ),
    ];
    let orifice = opening(
        "orifice",
        &["big", "small"],
        Vec3::new(10.0, 0.5, 5.0),
        Vec3::new(0.0, 1.0, 0.5),
    );
    stepper_of(
        barge(
            Hull {
                length: BROAD,
                beam: BROAD,
                keel: -20.0,
                deck: 20.0,
                draught: 10.0,
                count: 8,
            },
            tanks,
            vec![orifice],
        ),
        flows(),
    )
}

/// Her state at the hit with each cell's water standing at a head.
fn filled(stepper: &mut SinkStepper, heads: &[f64]) -> FloodState {
    let mut state = stepper.start();
    for (cell, &head) in heads.iter().enumerate() {
        state.water[cell] = stepper.volume_at(cell as i32, head);
        state.heads[cell] = head;
    }

    state
}

/// Steps two tanks until they level, asserting no slosh on the way.
fn levelled(stepper: &mut SinkStepper, mut state: FloodState, seconds: f64) -> FloodState {
    let mut difference = 4.0;
    while state.seconds < 1000.0 {
        state = stepper.step(&state, seconds);
        let now = stepper.head(0, state.water[0]) - stepper.head(1, state.water[1]);
        assert!(
            now >= -1e-9 && now <= difference + 1e-9,
            "no slosh at {} s",
            state.seconds
        );
        difference = now;
        if now <= 1e-9 {
            break;
        }
    }

    state
}

/// The seconds a tank over a chain of full ones, holed to each other by holes of these
/// areas, takes to fill to a sea at a height.
fn filled_through_full(holes: &[f64], sea_height: f64, seconds: f64) -> f64 {
    let mut tanks = Vec::new();
    let mut openings = vec![opening(
        "hole",
        &["tank_0", ShipOpening::SEA],
        Vec3::new(0.0, 0.5, 5.0),
        Vec3::new(0.0, 1.0, 2.0),
    )];
    let mut heads = Vec::new();
    for (index, &hole) in holes.iter().enumerate() {
        let ceiling = 2.0 * (index as f64 + 1.0);
        tanks.push(cell(
            &format!("tank_{index}"),
            Vec3::new(0.0, ceiling - 2.0, 0.0),
            Vec3::new(10.0, ceiling, 10.0),
        ));
        let side = SimMath::sqrt(hole);
        let first = format!("tank_{index}");
        let second = format!("tank_{}", index + 1);
        openings.push(opening(
            &format!("floor_{index}"),
            &[&first, &second],
            Vec3::new(5.0, ceiling, 5.0),
            Vec3::new(side, 0.0, side),
        ));
        heads.push(ceiling);
    }

    let top = 2.0 * holes.len() as f64;
    let last = holes.len();
    tanks.push(cell(
        &format!("tank_{last}"),
        Vec3::new(0.0, top, 0.0),
        Vec3::new(10.0, 40.0, 10.0),
    ));
    heads.push(top);
    let structure = barge(
        Hull {
            length: BROAD,
            beam: BROAD,
            keel: -2.0,
            deck: 60.0,
            draught: sea_height + 2.0,
            count: 8,
        },
        tanks,
        openings,
    );
    let mut stepper = stepper_of(structure, without_air());
    let mut state = filled(&mut stepper, &heads);
    within(
        state.sea,
        sea_height,
        1e-3,
        "the sea where the barge floats",
    );
    let last = last as i32;
    while state.seconds < 1000.0
        && stepper.head(last, state.water[last as usize]) < state.sea - 0.01
    {
        state = stepper.step(&state, seconds);
    }

    state.seconds
}

/// The seconds a tank 100 m² in plan fills from a head over the sea to another through
/// orifices of these areas in series.
fn series_time(areas: &[f64], start: f64, end: f64) -> f64 {
    let mut inverse = 0.0;
    for &each in areas {
        inverse += 1.0 / (each * each);
    }

    let area = 1.0 / SimMath::sqrt(inverse);
    2.0 * 100.0 * (SimMath::sqrt(start) - SimMath::sqrt(end))
        / (0.6 * area * SimMath::sqrt(2.0 * 9.81))
}
