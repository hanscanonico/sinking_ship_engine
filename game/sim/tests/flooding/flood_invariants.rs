//! The flooding's invariants (FloodWatch) at every step, run as Godot steps her.

use std::sync::Arc;

use crate::common::flooding::structure_as_godot_steps;
use crate::common::sinking::{reference_scenario, scenario, sea};
use sim::shared::{Hook, Shared};
use sim::sinking::flood_watch::Law;
use sim::sinking::{
    FloodState, FloodWatch, HitDamage, HitMapper, HullBreak, MustSink, SeaPhysics, ShipStructure,
    SinkBake, SinkStepper, WatchedStepper,
};
use sim::{SeedStreams, Vec3};

const SHIPS: [&str; 3] = ["steamer", "trawler", "tug"];

/// Each step shows a planted breach at least once.
const PLANTED_STEPS: i64 = 20;

#[test]
fn every_step_of_the_fleets_sure_hits_keeps_the_invariants() {
    let laws = [
        Law::Conserved,
        Law::Downhill,
        Law::Capacity,
        Law::Fed,
        Law::Boyle,
    ];
    for ship in SHIPS {
        let calm = Arc::new(calm());
        let watch = watched_on(ship, stepper_on(ship, &calm), SinkBake::EVERY_STEP, calm);
        let mut watch = watch.borrow_mut();
        let counts = watch.counts.clone();
        assert!(watch.steps > 0, "{ship}'s bake was watched");
        for law in laws {
            assert_eq!(
                counts[law as usize],
                0,
                "{ship}'s sure hit keeps {}: {}",
                FloodWatch::NAMES[law as usize],
                watch.breaches(law).join("; ")
            );
        }
    }
}

/// Downhill is not asked: a pocket let go within a step turns a door's flow, burst or none.
#[test]
fn a_room_that_bursts_neither_makes_nor_loses_water_or_air() {
    let laws = [Law::Conserved, Law::Capacity, Law::Fed, Law::Boyle];
    for ship in SHIPS {
        let watch = watched(ship, stepper(ship), SinkBake::EVERY_STEP);
        let mut watch = watch.borrow_mut();
        let counts = watch.counts.clone();
        for law in laws {
            assert_eq!(
                counts[law as usize],
                0,
                "{ship}'s sure hit keeps {}: {}",
                FloodWatch::NAMES[law as usize],
                watch.breaches(law).join("; ")
            );
        }
    }
}

#[test]
fn a_watched_bake_is_the_bake_unwatched() {
    let structure = Arc::new(crate::common::flooding::structure("tug"));
    let damage = damage("tug");
    let sea = Arc::new(sea());
    let cap = reference_scenario("tug_open_sea").bake_cap;
    let unwatched = SinkStepper::new(
        Arc::new(structure_as_godot_steps("tug")),
        damage.clone(),
        sea.clone(),
    );
    let mut plain = SinkBake::new(
        Shared::new(unwatched),
        sea.clone(),
        cap,
        HullBreak::of(&structure, &damage, &sea),
    );
    plain.run(SinkBake::EVERY_STEP);
    let mut watched = SinkBake::new(
        Shared::new(stepper("tug")),
        sea.clone(),
        cap,
        HullBreak::of(&structure, &damage, &sea),
    );
    watched.run(SinkBake::EVERY_STEP);
    assert_eq!(
        watched.timeline().digest(),
        plain.timeline().digest(),
        "the watch moves nothing"
    );
}

#[test]
fn the_watch_sees_water_made() {
    let watch = watched("tug", making(stepper("tug")), PLANTED_STEPS);
    let mut watch = watch.borrow_mut();
    let conserved = watch.counts[Law::Conserved as usize];
    assert!(
        i64::from(conserved) >= PLANTED_STEPS,
        "water made is seen: {:?}",
        watch.report("tug")
    );
}

#[test]
fn the_watch_sees_water_run_up_its_head() {
    let watch = watched("tug", uphill(stepper("tug")), PLANTED_STEPS);
    let watch = watch.borrow();
    assert_eq!(
        watch.counts[Law::Conserved as usize],
        0,
        "turned round, the water is kept"
    );
    assert!(
        watch.counts[Law::Downhill as usize] + watch.counts[Law::DownhillCut as usize] > 0,
        "water run up its head is seen"
    );
}

#[test]
fn a_pocket_read_past_its_floor_makes_no_air() {
    // Seed 11 leaves a pocket under pocket_least, then grows it past again.
    let watch = watched_in_on("ferry", "open_sea", 11, calm());
    let mut watch = watch.borrow_mut();
    let counts = watch.counts.clone();
    assert_eq!(
        counts[Law::Boyle as usize],
        0,
        "her pockets keep Boyle's law: {}",
        watch.breaches(Law::Boyle).join("; ")
    );
    assert!(watch.floored > 0, "a pocket was read past its floor");
}

#[test]
fn a_pocket_leaked_under_its_floor_is_let_go_not_lost() {
    crate::common::on_reference(|| {
        // Seed 21 leaks a pocket down through pocket_least: once a loss of 1 m³ (#632).
        let watch = watched_in("barque", "coast", 21);
        let mut watch = watch.borrow_mut();
        let counts = watch.counts.clone();
        assert_eq!(
            counts[Law::Boyle as usize],
            0,
            "her pockets keep Boyle's law: {}",
            watch.breaches(Law::Boyle).join("; ")
        );
        assert!(watch.let_go > 0, "a pocket was let go under its floor");
    });
}

/// Not C#'s: by SinkStepper::advance alone, without a bake.
#[test]
fn the_watch_sees_water_made_step_by_step() {
    let mut stepper = making(stepper("tug"));
    let watch = advanced(&mut stepper, PLANTED_STEPS);
    let mut watch = watch.borrow_mut();
    watch.close();
    let counts = watch.counts.clone();
    // A step tried again at half its length is watched again.
    assert!(
        i64::from(watch.steps) >= PLANTED_STEPS,
        "every step watched"
    );
    assert!(
        i64::from(counts[Law::Conserved as usize]) >= PLANTED_STEPS,
        "water made is seen: {}",
        watch.breaches(Law::Conserved).join("; ")
    );
}

/// Not C#'s: by SinkStepper::advance alone, without a bake.
#[test]
fn the_watch_sees_water_run_up_its_head_step_by_step() {
    let mut turned = uphill(stepper("tug"));
    let watch = advanced(&mut turned, PLANTED_STEPS);
    let mut watch = watch.borrow_mut();
    watch.close();
    let counts = watch.counts.clone();
    assert_eq!(
        counts[Law::Conserved as usize],
        0,
        "turned round, the water is kept: {}",
        watch.breaches(Law::Conserved).join("; ")
    );
    assert!(
        counts[Law::Downhill as usize] + watch.counts[Law::DownhillCut as usize] > 0,
        "water run up its head is seen"
    );

    let mut plain = stepper("tug");
    let watch = advanced(&mut plain, 200);
    let mut watch = watch.borrow_mut();
    watch.close();
    let counts = watch.counts.clone();
    for law in [
        Law::Conserved,
        Law::Downhill,
        Law::Capacity,
        Law::Fed,
        Law::Boyle,
    ] {
        assert_eq!(
            counts[law as usize],
            0,
            "the tug's sure hit keeps {}: {}",
            FloodWatch::NAMES[law as usize],
            watch.breaches(law).join("; ")
        );
    }
}

fn advanced(stepper: &mut SinkStepper, steps: i64) -> Shared<FloodWatch> {
    let mut state = stepper.start();
    for _ in 0..steps {
        state = stepper.advance(&state);
    }

    stepper.watch().expect("a watched stepper")
}

fn damage(ship: &str) -> Arc<HitDamage> {
    let structure = Arc::new(crate::common::flooding::structure(ship));
    let scenario = scenario(&format!("{ship}_open_sea"));
    let sure_hit = structure.sure_hit.clone().expect("a sure hit");
    let mapped =
        HitMapper::map_explicit(&sure_hit, &structure, scenario.hit.as_ref().expect("a hit"));
    let mut damage = damage_as_godot_holds((*mapped).clone());
    damage.sea_depth = scenario.sea_depth;
    Arc::new(damage)
}

/// Gashes and trace as f32, as Godot holds them (C#'s TestData.DamageAsGodotHolds).
fn damage_as_godot_holds(mut damage: HitDamage) -> HitDamage {
    for opening in &mut damage.openings {
        opening.centre = as_floats(opening.centre);
        opening.size = as_floats(opening.size);
    }

    for point in &mut damage.trace {
        *point = as_floats(*point);
    }

    damage
}

fn as_floats(value: Vec3) -> Vec3 {
    Vec3::new(
        f64::from(value.x as f32),
        f64::from(value.y as f32),
        f64::from(value.z as f32),
    )
}

/// Her rooms do not burst.
fn calm() -> SeaPhysics {
    let mut calm = sea();
    calm.pressure = false;
    calm
}

fn watched(ship: &str, stepper: SinkStepper, steps: i64) -> Shared<FloodWatch> {
    watched_on(ship, stepper, steps, Arc::new(sea()))
}

fn watched_on(
    ship: &str,
    stepper: SinkStepper,
    steps: i64,
    sea: Arc<SeaPhysics>,
) -> Shared<FloodWatch> {
    let structure = Arc::new(crate::common::flooding::structure(ship));
    let damage = damage(ship);
    let watch = stepper.watch().expect("a watched stepper");
    let mut bake = SinkBake::new(
        Shared::new(stepper),
        sea.clone(),
        scenario(&format!("{ship}_open_sea")).bake_cap,
        HullBreak::of(&structure, &damage, &sea),
    );
    bake.run(steps);
    watch.borrow_mut().close();
    watch
}

fn stepper(ship: &str) -> SinkStepper {
    stepper_on(ship, &Arc::new(sea()))
}

fn stepper_on(ship: &str, sea: &Arc<SeaPhysics>) -> SinkStepper {
    WatchedStepper::new(
        Arc::new(structure_as_godot_steps(ship)),
        damage(ship),
        Arc::clone(sea),
    )
}

/// Seed 0 is her sure hit.
fn watched_in(ship: &str, setting: &str, seed_value: i64) -> Shared<FloodWatch> {
    watched_in_on(ship, setting, seed_value, sea())
}

fn watched_in_on(
    ship: &str,
    setting: &str,
    seed_value: i64,
    sea: SeaPhysics,
) -> Shared<FloodWatch> {
    let structure: Arc<ShipStructure> = Arc::new(crate::common::flooding::structure(ship));
    let scenario = Arc::new(reference_scenario(&format!("{ship}_{setting}")));
    let sea: Arc<SeaPhysics> = Arc::new(sea);
    let mut damage = if seed_value == 0 {
        let sure_hit = structure.sure_hit.clone().expect("a sure hit");
        (*HitMapper::map_explicit(&sure_hit, &structure, scenario.hit.as_ref().expect("a hit")))
            .clone()
    } else {
        let stream = SeedStreams::derive(seed_value, "sink");
        let choice = MustSink::choose(&structure, &scenario, &stream, &sea);
        damage_as_godot_holds((*choice.damage.clone().expect("a damage")).clone())
    };
    damage.sea_depth = scenario.sea_depth;
    let damage = Arc::new(damage);
    let stepper = WatchedStepper::new(
        Arc::new(structure_as_godot_steps(ship)),
        damage.clone(),
        sea.clone(),
    );
    let watch = stepper.watch().expect("a watched stepper");
    let mut bake = SinkBake::new(
        Shared::new(stepper),
        sea.clone(),
        scenario.bake_cap,
        HullBreak::of(&structure, &damage, &sea),
    );
    bake.run(SinkBake::EVERY_STEP);
    watch.borrow_mut().close();
    watch
}

/// A litre made in each cell given water (C#'s Making).
fn making(mut stepper: SinkStepper) -> SinkStepper {
    stepper.give_to_hook = Some(Hook::new(Arc::new(
        |side: i32, _amount: f64, state: &mut FloodState, _heads: &mut [f64]| {
            if side != SinkStepper::OUTSIDE {
                state.water[side as usize] += 1e-3;
            }
        },
    )));
    stepper
}

/// Every flow turned round, the water still conserved (C#'s Uphill).
fn uphill(mut stepper: SinkStepper) -> SinkStepper {
    stepper.transfer_hook = Some(Hook::new(Arc::new(|_index: i32, amount: f64| -amount)));
    stepper
}
