//! FloodBakeTests (from the Godot tests/unit/core, test for test, the one-test files that
//! hold a whole bake to the physics: test_flood_released.gd, test_flood_step_sill.gd,
//! test_flood_full_well.gd, test_flood_step_bounds.gd, test_flood_step_shipped.gd and
//! test_boats_useless.gd — one module, a test each, named for its file). The C# keeps each
//! of them again as a class of its own (FloodReleasedTests, FloodStepSillTests,
//! FloodFullWellTests, FloodStepBoundsTests, FloodStepShippedTests, BoatsUselessTests): the
//! same tests, ported here once.

use std::sync::Arc;

use indexmap::IndexMap;

use crate::box_barge::BoxBarge;
use crate::common::flooding::{held_at, structure};
use crate::common::sinking::{scenario, sea};
use sim::shared::Shared;
use sim::sim_math::SimMath;
use sim::sinking::flood_cell::CellKind;
use sim::sinking::flood_watch::Law;
use sim::sinking::must_sink::{Choice, MustSink};
use sim::sinking::ship_fitting::FittingKind;
use sim::sinking::ship_opening::OpeningKind;
use sim::sinking::sink_timeline::{EventKind, SinkTimeline};
use sim::sinking::{
    HitDamage, HullBreak, SeaPhysics, ShipOpening, ShipStructure, SinkBake, SinkStepper,
    WatchedStepper,
};
use sim::{SeedStreams, SimText, Vec3};

/// test_flood_released: how far a flow through a cell let go may run against its head, in metres.
const AGAINST: f64 = 0.1;

/// test_flood_step_sill: how far apart her end at step_max and at a quarter of it may stand,
/// as a share of the finer one's.
const APART: f64 = 0.05;

/// test_flood_step_bounds and test_flood_step_shipped: the match hits the step is checked on,
/// and the water under nothing a cell may hold: rounding's, in m³.
const MATCH_SEEDS: i64 = 20;
const NOTHING: f64 = 1e-6;

// test_flood_full_well: a barge so broad the water in her well barely moves the sea up her.
// The well: 20 m along her, 10 m across, its deck 0.6 m under the sea and its edges 0.1 m
// under it, full; its freeing ports at its deck; waves cresting 0.25 m over the sea.
const BROAD: f64 = 1000.0;
const WELL_LENGTH: f64 = 20.0;
const WELL_BREADTH: f64 = 10.0;
const WELL_DECK: f64 = -0.6;
const WELL_EDGE: f64 = -0.1;
const PORTS: f64 = 16.0;
const CREST: f64 = 0.25;
const STEP_SECONDS: f64 = 5.0;

/// test_flood_released.gd. Cells held together whose solve does not close (#632): in a deep
/// plunge a group of full cells beside a squeezed pocket has slopes Newton's method cannot
/// follow, and let go to the capped sweep its water ran up its head — 52 m of it on the small
/// Titanic's seed 1, after_hold_fwd into electric_room at 2920 s. Solved alone in turn until
/// they creep to their heads, then by Newton's method from there, the group closes instead.
/// (C#'s Slow category.)
#[test]
fn a_stiff_group_let_go_runs_no_water_up_its_head() {
    let structure = Arc::new(structure("small_titanic"));
    let scenario = Arc::new(scenario("small_titanic_open_sea"));
    let sea = Arc::new(sea());
    let stream = SeedStreams::derive(1, "sink");
    let mut damage = chosen_damage(&MustSink::choose(&structure, &scenario, &stream, &sea));
    damage.sea_depth = scenario.sea_depth;
    let damage = Arc::new(damage);
    let stepper = WatchedStepper::new(structure.clone(), damage.clone(), sea.clone());
    let watch = stepper.watch().expect("a watched stepper");
    let mut bake = SinkBake::new(
        Shared::new(stepper),
        sea.clone(),
        scenario.bake_cap,
        HullBreak::of(&structure, &damage, &sea),
    );
    bake.run(SinkBake::EVERY_STEP);
    let mut watch = watch.borrow_mut();
    watch.close();
    assert!(watch.steps > 0, "her bake was watched");
    let worst = watch.worst[Law::Released as usize];
    assert!(
        worst <= AGAINST,
        "{}",
        watch.breaches(Law::Released).join("; ")
    );
}

/// test_flood_step_sill.gd. A cell whose surface hovers at a sill it spills over (#632): the
/// trawler's seed 1 brings the fish hold's water to the sill of the gaps in its floor from
/// about 250 s, the gash filling it and the engine room's door taking the rest. Swept in turn,
/// the gaps took the gash's water on the steps it was swept first and none on the others, so
/// at a 5 s step the bilge under it filled and she lay at her list for 1593 s, at 1.25 s she
/// rolled over at 885 s. Held at the sill, its head solved for the step with every opening at
/// once, her end no longer hangs on the step.
#[test]
fn a_cell_hovering_at_a_sill_leaves_her_end_to_the_physics() {
    let step_max = sea().step_max;
    let coarse = gone_at(1, step_max);
    let fine = gone_at(1, step_max / 4.0);
    assert!(fine > 0.0, "seed 1 sinks her");
    assert!(
        (coarse - fine).abs() <= APART * fine,
        "gone at {} s at a {} s step, {} s at {}",
        SimText::fixed(coarse, 0),
        SimText::fixed(step_max, 2),
        SimText::fixed(fine, 0),
        SimText::fixed(step_max / 4.0, 2)
    );
}

/// test_flood_full_well.gd. A full open well whose edges stand under the still sea is the
/// sea's own: nothing comes over its edges (ShippedWater.ship), and the solve of its head
/// counts nothing coming over them either — or its freeing ports pass out what that solve
/// counted on coming in, and the well drains under the sea it stands open to (#619: the tug's
/// towing deck, 14 cm under the sea in one step of her seed 1's bake).
#[test]
fn a_full_well_under_the_sea_stays_full() {
    let mut stepper = well_stepper();
    let mut state = stepper.start();
    let full = stepper.capacity_of(0);
    state.water[0] = full;
    state.heads[0] = stepper.head(0, full);
    let next = stepper.step(&state, STEP_SECONDS);
    let watch = stepper.watch().expect("a watched stepper");
    assert!(
        next.water[0] >= full - SinkStepper::SURPLUS_TOLERANCE,
        "it stays full, the sea over it"
    );
    assert!(
        next.heads[0] >= next.sea - 1e-3,
        "its water stands no lower than the sea"
    );
    let mut watch = watch.borrow_mut();
    watch.close();

    // A step taken outside advance is a cut one, its breaches counted apart.
    let law = Law::DownhillCut;
    let count = watch.counts[law as usize];
    assert_eq!(
        count,
        0,
        "its ports pass no water up its head: {}",
        watch.breaches(law).join("; ")
    );
}

/// test_flood_step_bounds.gd. §5b.4 layer 1: the bake held to the longest step the physics
/// takes still makes no water of nothing.
#[test]
fn no_cell_gives_more_than_it_holds_at_the_longest_step() {
    // The stiff cells' solve can miss at a long step: its cells then go back to the capped
    // sweep, and a held cell never gives more than it holds — on twenty match hits held to the
    // longest step the physics takes, no cell's water ever goes under nothing.
    let structure = Arc::new(structure("steamer"));
    let scenario = scenario("steamer_open_sea");
    let longest = Arc::new(held_at(sea().step_max));
    let mut under = Vec::new();
    for index in 0..MATCH_SEEDS {
        let damage = match_hit(index + 1).damage.clone().expect("a damage");
        let mut stepper = SinkStepper::new(structure.clone(), damage, longest.clone());
        let mut state = stepper.start();
        let mut least: f64 = 0.0;
        while state.seconds < scenario.bake_cap && state.above > -longest.gone_depth {
            state = stepper.advance(&state);
            for &water in &state.water {
                least = SimMath::min(least, water);
            }
        }

        if least < -NOTHING {
            under.push(format!(
                "seed {}: {} m³",
                index + 1,
                SimText::fixed(least, 3)
            ));
        }
    }

    assert!(
        under.is_empty(),
        "no cell under nothing at a {} s step: {under:?}",
        SimText::num(longest.step_max)
    );
}

/// test_flood_step_shipped.gd. §5b.4 layer 1: the step the physics chooses sinks her as the
/// bake held to a second does.
#[test]
fn the_shipped_step_sinks_her_as_a_second_does() {
    // The step the physics chooses reaches step_max while little changes: on twenty match hits
    // she is gone within a tenth of when the bake held to a second has her gone. With the
    // failures stage off, the hits chosen under it too: a door or a wall's panel the water
    // stands just under the head of, as a list lingers, may give way at one step and not the
    // other — a threshold, which no step converges across (R21); the failures' own landing is
    // test_failures'.
    let structure = Arc::new(structure("steamer"));
    let scenario = Arc::new(scenario("steamer_open_sea"));
    let mut chosen = sea();
    chosen.failures = false;
    let chosen = Arc::new(chosen);
    let mut second = held_at(1.0);
    second.failures = false;
    let second = Arc::new(second);
    let mut off = Vec::new();
    for index in 0..MATCH_SEEDS {
        let stream = SeedStreams::derive(index + 1, "sink");
        let choice = MustSink::choose(&structure, &scenario, &stream, &chosen);
        let stepper = SinkStepper::new(
            structure.clone(),
            choice.damage.clone().expect("a damage"),
            second.clone(),
        );
        let held = SinkTimeline::bake(Shared::new(stepper), &second, scenario.bake_cap);
        let shipped = choice.timeline.as_ref().expect("a timeline").gone_at;
        if (shipped - held.gone_at).abs() > held.gone_at * 0.1 {
            off.push(format!(
                "seed {}: {} s against {} s",
                index + 1,
                SimText::fixed(shipped, 0),
                SimText::fixed(held.gone_at, 0)
            ));
        }
    }

    assert!(
        off.is_empty(),
        "gone within 10% of the bake held to 1 s: {off:?}"
    );
}

/// test_boats_useless.gd. A side's lifeboats go useless as news once (§5b.1): the ferry and the
/// Titanic hang several boats a side, and the timeline — so the transcript and the HUD — says
/// it once. The seed is the Godot tests' pinned "heavy_list" (tests/fixtures/pinned_seeds.tres),
/// 130.
#[test]
fn a_side_with_two_boats_is_announced_useless_once() {
    // heavy_list with a second boat hung on each side, as the ferry and the Titanic hang
    // several: her high side's boats go useless together, and the timeline says so once.
    const HEAVY_LIST: i64 = 130;
    let mut structure: ShipStructure = structure("steamer");
    let sea = Arc::new(sea());
    let scenario = scenario("steamer_open_sea");
    for fitting in structure.fittings.clone() {
        if fitting.kind == FittingKind::Lifeboat {
            let mut second = fitting.clone();
            second.name = format!("{}_2", fitting.name);
            structure.fittings.push(second);
        }
    }

    let choice = match_hit(HEAVY_LIST);
    let stepper = SinkStepper::new(
        Arc::new(structure),
        choice.damage.clone().expect("a damage"),
        sea.clone(),
    );
    let timeline = SinkBake::new(Shared::new(stepper), sea, scenario.bake_cap, None).uncompacted();
    let mut told: IndexMap<String, i32> = IndexMap::new();
    for happened in &timeline.events {
        if happened.kind == EventKind::BoatsUseless {
            *told.entry(happened.name.clone()).or_insert(0) += 1;
        }
    }

    assert!(!told.is_empty(), "her high side's boats go useless");
    for (side, count) in &told {
        assert_eq!(*count, 1, "her {side} boats announced useless once");
    }
}

/// A match's hit on the steamer in her open sea on a seed (C#'s TestData.MatchHit).
fn match_hit(seed: i64) -> Arc<Choice> {
    MustSink::choose(
        &Arc::new(structure("steamer")),
        &Arc::new(scenario("steamer_open_sea")),
        &SeedStreams::derive(seed, "sink"),
        &Arc::new(sea()),
    )
}

/// The damage a choice made, as a value to change.
fn chosen_damage(choice: &Choice) -> HitDamage {
    (**choice.damage.as_ref().expect("a damage")).clone()
}

/// The trawler's open-sea bake of a match on a seed's hit, its step no longer than step_max:
/// when she is gone.
fn gone_at(seed_value: i64, step_max: f64) -> f64 {
    let structure = Arc::new(structure("trawler"));
    let scenario = Arc::new(scenario("trawler_open_sea"));
    let sea = Arc::new(sea());
    let stream = SeedStreams::derive(seed_value, "sink");
    let mut damage = chosen_damage(&MustSink::choose(&structure, &scenario, &stream, &sea));
    damage.sea_depth = scenario.sea_depth;
    let mut stepped = crate::common::sinking::sea();
    stepped.step_max = step_max;
    SinkBake::of(
        &structure,
        &Arc::new(damage),
        &Arc::new(stepped),
        scenario.bake_cap,
    )
    .timeline()
    .gone_at
}

fn well_stepper() -> SinkStepper {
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
    let port = ShipOpening {
        name: "freeing_ports".into(),
        kind: OpeningKind::FreeingPort,
        joins: vec!["well".into(), ShipOpening::SEA.into()],
        centre: Vec3::new(WELL_LENGTH * 0.5, WELL_DECK + 0.05, 0.0),
        size: Vec3::new(2.0, 0.1, 0.0),
        area: PORTS,
        ..ShipOpening::default()
    };
    barge.openings.push(port);
    let mut sea: SeaPhysics = sea();
    sea.attitude = false;
    sea.air = false;
    let damage = HitDamage {
        wave_height: CREST / sea.wave_reach,
        ..HitDamage::default()
    };
    WatchedStepper::new(Arc::new(barge.structure()), Arc::new(damage), Arc::new(sea))
}
