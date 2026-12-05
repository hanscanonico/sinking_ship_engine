//! ShippedWaterTests (from the Godot tests/unit/core/test_shipped_water.gd): green water over
//! an open well's edges (ShippedWater, R23) — nothing in a still sea until the edge is under,
//! the weir's depth to the one and a half over an edge in a wave, freeing ports holding the
//! well where shipping equals draining, loose water on a wide deck heeling her more than in a
//! narrow tank — and the sea she is struck in, drawn once after the first hit's draws.

use std::sync::Arc;

use crate::box_barge::BoxBarge;
use crate::common::flooding::{root, structure};
use crate::common::sinking::{scenario, sea};
use sim::sinking::flood_cell::CellKind;
use sim::sinking::must_sink::{Choice, MustSink, Origin};
use sim::sinking::ship_opening::OpeningKind;
use sim::sinking::{
    Attitude, BakePiece, FloodState, HitDamage, HitMapper, IcebergHit, MassItem, SeaPhysics,
    ShipOpening, ShipStructure, ShippedWater, SinkStepper,
};
use sim::{SeedStreams, SimMath, Vec2, Vec3};

const SEED: i64 = 27;

/// A barge so broad the water in her well barely moves the sea up her. The well: 20 m along
/// her, 10 m across, its deck 0.25 m under the sea and its edges 0.25 m over it; its freeing
/// ports' area, in m².
const BROAD: f64 = 1000.0;
const WELL_LENGTH: f64 = 20.0;
const WELL_BREADTH: f64 = 10.0;
const WELL_DECK: f64 = -0.25;
const WELL_EDGE: f64 = 0.25;
const PORTS: f64 = 16.0;

/// Closed forms within this share.
const SHARE: f64 = 1e-9;

/// Long enough for her to come to rest, in physics seconds.
const SETTLE: f64 = 3600.0;

fn within(actual: f64, expected: f64, by: f64, what: &str) {
    assert!(
        SimMath::abs(actual - expected) <= by,
        "{what}: {actual:?}, not {expected:?} within {by:?}"
    );
}

#[test]
fn a_still_sea_ships_nothing_until_the_edge_is_under() {
    // No waves: the well's edges stand 0.25 m over the sea and nothing comes over them,
    // however long she floats — as before there was green water.
    let structure = Arc::new(barge_with_well(false));
    let mut damage = HitDamage::default();
    let still = stepped(
        &mut SinkStepper::new(
            structure.clone(),
            Arc::new(damage.clone()),
            Arc::new(flows()),
        ),
        10.0,
        60,
    );
    assert_eq!(still.water[0], 0.0, "a still sea: the well stays dry");

    // The same edges under a still sea 0.25 m over them: a weir into the dry well.
    let sea = flows();
    let mut shipped = ShippedWater::new(&structure, 0.0, &sea);
    shipped.begin(&Attitude::level(), 0.0);
    assert_eq!(
        ShippedWater::into(&shipped, 0, WELL_DECK),
        0.0,
        "the edge over the sea: nothing"
    );
    shipped.begin(&Attitude::level(), 0.5);
    let weir = sea.shipping_discharge * SimMath::sqrt(2.0 * sea.gravity) * 2.0 * WELL_LENGTH;
    let expected = weir * SimMath::pow(0.25, 1.5);
    within(
        ShippedWater::into(&shipped, 0, WELL_DECK),
        expected,
        expected * SHARE,
        "the edge 0.25 m under: discharge × 2L × √(2g) × 0.25^1.5",
    );

    // A wave: the same dry edges now ship water.
    damage.wave_height = waves_reaching(0.5);
    let seaway = stepped(
        &mut SinkStepper::new(structure, Arc::new(damage), Arc::new(flows())),
        1.0,
        10,
    );
    assert!(
        seaway.water[0] > 0.0,
        "a seaway: green water over the edges"
    );
}

#[test]
fn a_wave_ships_the_weirs_depth_to_the_one_and_a_half_over_an_edge() {
    // A crest 0.5 m over the still sea; the edges 0.25 m over it: q = discharge × L × √(2g) ×
    // 0.25^1.5 an edge. Pitched, each edge slopes: along it the crest's depth over it runs
    // straight from u0 to u1, and q = discharge × √(2g) × L (u0^2.5 − u1^2.5) / (2.5 (u0 −
    // u1)), where it stays over the edge. Once the well's own water stands over the edge, the
    // crest comes over that water and it goes back over the edge into the trough: halfway
    // between the edge and the crest, as much each way.
    let sea = flows();
    let structure = barge_with_well(false);
    let mut shipped = ShippedWater::new(&structure, waves_reaching(0.5), &sea);
    let rate = sea.shipping_discharge * SimMath::sqrt(2.0 * sea.gravity);
    shipped.begin(&Attitude::level(), 0.0);
    let level_edges = rate * 2.0 * WELL_LENGTH * SimMath::pow(0.25, 1.5);
    within(
        ShippedWater::into(&shipped, 0, WELL_DECK),
        level_edges,
        level_edges * SHARE,
        "level edges, a dry well",
    );
    assert_eq!(
        ShippedWater::into(&shipped, 0, 0.375),
        0.0,
        "its water halfway to the crest: no more"
    );
    assert!(
        ShippedWater::into(&shipped, 0, 0.4) < 0.0,
        "over that, it goes back over"
    );
    let pitch = Attitude::pitched(&Attitude::level(), 0.5 * SimMath::PI / 180.0);
    let up = Attitude::up(&pitch);
    shipped.begin(&pitch, 0.0);
    let u0 = 0.5 - ((up[0] * 0.0) + (up[1] * WELL_EDGE));
    let u1 = 0.5 - ((up[0] * WELL_LENGTH) + (up[1] * WELL_EDGE));
    assert!(u1 > 0.0, "the crest over the whole sloping edge");
    let sloping = 2.0 * rate * WELL_LENGTH * (SimMath::pow(u0, 2.5) - SimMath::pow(u1, 2.5))
        / (2.5 * (u0 - u1));
    within(
        ShippedWater::into(&shipped, 0, WELL_DECK),
        sloping,
        sloping * 1e-6,
        "a sloping edge's integral",
    );
}

#[test]
fn freeing_ports_hold_the_well_where_shipping_equals_draining() {
    // The crest 0.25 m over both 20 m edges ships discharge × 40 × √(2g) × 0.25^1.5; the ports,
    // under the sea, drain discharge × 16 × √(2g h), h the well's water over the sea: they
    // balance at h = (40 / 16)² × 0.25³ = 0.0977 m, under the edges — at a second's step or the
    // bake's longest, its head solved for the step as a stiff cell's is.
    let expected = SimMath::pow(2.0 * WELL_LENGTH / PORTS, 2.0) * SimMath::pow(0.25, 3.0);
    let damage = HitDamage {
        wave_height: waves_reaching(0.5),
        ..HitDamage::default()
    };
    let mut stepper = SinkStepper::new(
        Arc::new(barge_with_well(true)),
        Arc::new(damage),
        Arc::new(flows()),
    );
    for seconds in [1.0, 10.0] {
        let state = stepped(&mut stepper, seconds, SimMath::ceil_to_int(600.0 / seconds));
        let standing = state.heads[0] - state.sea;
        let what = format!("at a {seconds} s step");
        within(
            standing,
            expected,
            0.01 * expected,
            &format!("{what}: over the sea, ±1%"),
        );
        let later = stepper.step(&state, seconds);

        // Within what the held solve leaves in the well's water (SurplusTolerance).
        let still = 2.0 * SinkStepper::SURPLUS_TOLERANCE / (WELL_LENGTH * WELL_BREADTH);
        within(
            later.heads[0],
            state.heads[0],
            still,
            &format!("{what}: and stays there"),
        );
        within(
            later.sea_given,
            later.total(),
            1e-6,
            &format!("{what}: on the sea's account"),
        );
    }
}

#[test]
fn water_on_a_wide_deck_heels_her_more_than_in_a_narrow_tank() {
    // The same 40 m³, its centre at the same height, a ton on her starboard rail: loose on a
    // deck across her whole 12 m beam it runs to the low side and heels her more than in a tank
    // 2 m wide — its surface's l b³ / 12 the larger by far (R23).
    let mut heels = [0.0; 2];
    for (which, wide) in [true, false].into_iter().enumerate() {
        let mut barge = BoxBarge::new(40.0, 12.0, 10.0, 4.0, 3.0);
        barge.section_length = 2.0;
        if wide {
            let cell = barge.cell(
                "deck",
                Vec3::new(-5.0, 1.0, -6.0),
                Vec3::new(5.0, 2.0, 6.0),
                1.0,
            );
            cell.kind = CellKind::OpenWell;
        } else {
            let floor_y = 1.0 + (40.0 / 120.0 * 0.5) - 1.0;
            barge.cell(
                "tank",
                Vec3::new(-5.0, floor_y, -1.0),
                Vec3::new(5.0, floor_y + 3.0, 1.0),
                1.0,
            );
        }

        let mut structure: ShipStructure = barge.structure();
        structure.mass.push(MassItem {
            name: "weight".into(),
            mass: 1000.0,
            centre: Vec3::new(0.0, 2.0, 5.0),
            along: Vec2::new(-1.0, 1.0),
            ..MassItem::default()
        });
        let mut stepper = SinkStepper::new(
            Arc::new(structure),
            Arc::new(HitDamage::default()),
            Arc::new(SeaPhysics::load_default(&root()).expect("the sea")),
        );
        let mut state = stepper.start();
        state.water[0] = 40.0;
        state.heads[0] = stepper.head(0, 40.0);
        while state.seconds < SETTLE {
            state = stepper.advance(&state);
            if SimMath::abs(state.roll_rate) < BakePiece::STILL_TURN && state.seconds > 60.0 {
                break;
            }
        }

        heels[which] = BoxBarge::heel_deg(&state.rotation);
    }

    assert!(heels[1] > 0.0, "the tank: heeled to the weight's side");
    assert!(
        heels[0] > heels[1] * 1.3,
        "the wide deck: further ({}° vs {}°)",
        heels[0],
        heels[1]
    );
}

#[test]
fn the_sea_is_drawn_once_after_the_first_hits_draws() {
    // The trawler's sea: drawn from her scenario's band right after the first hit's draws —
    // gash, doors, openings — and the same however often the rule redraws; a client draws it
    // again from the timeline's origin.
    let structure = Arc::new(structure("trawler"));
    let scenario = Arc::new(scenario("trawler_open_sea"));
    let sea = Arc::new(sea());
    assert!(scenario.has_waves(), "her open sea has waves");
    let stream = SeedStreams::derive(SEED, "sink");
    let choice = MustSink::choose(&structure, &scenario, &stream, &sea);
    let mut again = SeedStreams::derive(SEED, "sink");
    let bands = scenario.hit.clone().expect("a hit");
    let first = Arc::new(IcebergHit::draw(&bands, &mut again));
    HitMapper::map(&first, &structure, &bands, &mut again);
    let drawn = scenario.draw_wave_height(&mut again);
    let damage = choice.damage.clone().expect("a damage");
    assert_eq!(
        damage.wave_height, drawn,
        "drawn after the first hit's draws"
    );
    assert!(
        drawn >= scenario.wave_height.x && drawn <= scenario.wave_height.y,
        "within her band"
    );
    let timeline = choice.timeline.clone().expect("a timeline");
    let origin = timeline.origin.clone();
    assert_eq!(
        origin.len(),
        Origin::WaveHeight as usize + 1,
        "her timeline's origin keeps it"
    );
    let client = MustSink::replay(
        &structure,
        &scenario,
        &SeedStreams::derive(SEED, "sink"),
        &timeline,
    );
    let client: Arc<Choice> = client.expect("a client draws her hit again");
    assert_eq!(
        client.damage.as_ref().expect("a damage").wave_height,
        drawn,
        "and her sea"
    );

    // An origin whose sea is not the one her stream draws is refused, as is one that leaves
    // her sea out.
    let mut forged = origin.clone();
    forged[Origin::WaveHeight as usize] = (drawn + 0.25).to_bits() as i64;
    let cut = origin[..Origin::WaveHeight as usize].to_vec();
    for kept in [forged, cut] {
        let length = kept.len();
        let mut changed = (*timeline).clone();
        changed.origin = kept;
        assert!(
            MustSink::replay(
                &structure,
                &scenario,
                &SeedStreams::derive(SEED, "sink"),
                &Arc::new(changed),
            )
            .is_none(),
            "a client refuses an origin of {length} with another sea"
        );
    }
}

#[test]
fn a_still_sea_draws_nothing() {
    // The steamer's open sea declares no waves: the rule draws nothing for it, her timelines'
    // origins end at the hit's width as they always did, and her bakes — the golden match's
    // among them (test_determinism) — are byte for byte what they were.
    let still = Arc::new(scenario("steamer_open_sea"));
    assert!(!still.has_waves(), "a still sea");
    let mut stream = SeedStreams::derive(SEED, "sink");
    let before = stream.state();
    assert_eq!(still.draw_wave_height(&mut stream), 0.0, "no waves");
    assert_eq!(stream.state(), before, "and nothing drawn");
    let structure = Arc::new(structure("steamer"));
    let sea = Arc::new(sea());
    for seed_value in 1..=3 {
        let choice = MustSink::choose(
            &structure,
            &still,
            &SeedStreams::derive(seed_value, "sink"),
            &sea,
        );
        assert_eq!(
            choice.damage.as_ref().expect("a damage").wave_height,
            0.0,
            "struck in a still sea"
        );
        assert_eq!(
            choice.timeline.as_ref().expect("a timeline").origin.len(),
            Origin::WaveHeight as usize,
            "no wave kept"
        );
    }
}

fn flows() -> SeaPhysics {
    let mut flows = SeaPhysics::load_default(&root()).expect("the sea");
    flows.attitude = false;
    flows.air = false;
    flows
}

fn waves_reaching(reach: f64) -> f64 {
    reach
        / SeaPhysics::load_default(&root())
            .expect("the sea")
            .wave_reach
}

fn barge_with_well(ports: bool) -> ShipStructure {
    let mut barge = BoxBarge::new(BROAD, BROAD, 20.0, 10.0, 0.0);
    barge.section_length = BROAD / 4.0;
    let well = barge.cell(
        "well",
        Vec3::new(0.0, WELL_DECK, 0.0),
        Vec3::new(WELL_LENGTH, WELL_EDGE, WELL_BREADTH),
        1.0,
    );
    well.kind = CellKind::OpenWell;
    well.shipping_edges = vec![
        Vec3::new(0.0, WELL_EDGE, 0.0),
        Vec3::new(WELL_LENGTH, WELL_EDGE, 0.0),
        Vec3::new(0.0, WELL_EDGE, WELL_BREADTH),
        Vec3::new(WELL_LENGTH, WELL_EDGE, WELL_BREADTH),
    ];
    if ports {
        barge.openings.push(ShipOpening {
            name: "freeing_ports".into(),
            kind: OpeningKind::FreeingPort,
            joins: vec!["well".into(), ShipOpening::SEA.into()],
            centre: Vec3::new(WELL_LENGTH * 0.5, WELL_DECK + 0.05, 0.0),
            size: Vec3::new(2.0, 0.1, 0.0),
            area: PORTS,
            ..ShipOpening::default()
        });
    }

    barge.structure()
}

fn stepped(stepper: &mut SinkStepper, seconds: f64, steps: i32) -> FloodState {
    let mut state = stepper.start();
    for _ in 0..steps {
        state = stepper.step(&state, seconds);
    }

    state
}
