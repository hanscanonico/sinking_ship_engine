//! FloodInvariantsTests (from the Godot tests/unit/core/test_flood_invariants.gd, test for
//! test). The flooding's invariants (FloodWatch, #619) at every step of whole ships' bakes: the
//! steamer's, the trawler's and the tug's sure hits, each baked to her end in her open sea,
//! keep her water conserved cell by cell, running down its head, within her cells' boxes,
//! rising only where something higher feeds it, and her pockets to Boyle's law. And the watch
//! itself sees a breach planted in a step. Run on the ships as the Godot game steps them
//! (structure_as_godot_steps; the hit's gashes as Godot holds them, damage_as_godot_holds).
//!
//! The C# tests bake (SinkBake, HullBreak, MustSink: work package P2) and wait for it. The
//! last two tests here are not C#'s: they take the steps of the tug's sure hit by
//! SinkStepper::advance alone, so the watch and the stepper's hooks are checked meanwhile.

use std::sync::Arc;

use crate::common::flooding::structure_as_godot_steps;
use crate::common::sinking::{scenario, sea};
use sim::shared::{Hook, Shared};
use sim::sinking::flood_watch::Law;
use sim::sinking::{
    FloodState, FloodWatch, HitDamage, HitMapper, HullBreak, MustSink, SeaPhysics, ShipStructure,
    SinkBake, SinkStepper, WatchedStepper,
};
use sim::{SeedStreams, Vec3};

const SHIPS: [&str; 3] = ["steamer", "trawler", "tug"];

/// The steps a planted breach is baked for, each showing it at least once.
const PLANTED_STEPS: i64 = 20;

#[test]
#[ignore = "needs SinkBake (P2)"]
fn every_step_of_the_fleets_sure_hits_keeps_the_invariants() {
    let laws = [
        Law::Conserved,
        Law::Downhill,
        Law::Capacity,
        Law::Fed,
        Law::Boyle,
    ];
    for ship in SHIPS {
        let watch = watched(ship, stepper(ship), SinkBake::EVERY_STEP);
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

#[test]
#[ignore = "needs SinkBake (P2)"]
fn a_watched_bake_is_the_bake_unwatched() {
    let structure = Arc::new(crate::common::flooding::structure("tug"));
    let damage = damage("tug");
    let sea = Arc::new(sea());
    let cap = scenario("tug_open_sea").bake_cap;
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
#[ignore = "needs SinkBake (P2)"]
fn the_watch_sees_water_made() {
    let watch = watched("tug", making(stepper("tug")), PLANTED_STEPS);
    let watch = watch.borrow();
    assert!(
        i64::from(watch.counts[Law::Conserved as usize]) >= PLANTED_STEPS,
        "water made is seen"
    );
}

#[test]
#[ignore = "needs SinkBake (P2)"]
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
#[ignore = "needs SinkBake (P2)"]
fn a_pocket_read_past_its_floor_makes_no_air() {
    // The ferry's open-sea hit on seed 11: a pocket of hers is left less room than
    // pocket_least, its push worked out at that room; a later step its room grows past it and
    // the air its floor left unread is read again — what was a gain. (The freighter's coast
    // sure hit did, 0.89 m3 in wing_1_p, until stalled held groups were solved in turn, #632.)
    let watch = watched_in("ferry", "open_sea", 11);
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
#[ignore = "needs SinkBake (P2)"]
fn a_pocket_leaked_under_its_floor_is_let_go_not_lost() {
    // The barque's coast hit on seed 21, aground: a pocket of hers leaks down through
    // pocket_least, and SinkAir counts it gone — 1 m3 that was a loss. (Seed 3's did until a
    // cell at a sill was held, #632.)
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
}

/// Not C#'s: the tug's sure hit stepped by advance alone, a litre made in each cell given
/// water, is seen breaking CONSERVED at every step.
#[test]
fn the_watch_sees_water_made_step_by_step() {
    let mut stepper = making(stepper("tug"));
    let watch = advanced(&mut stepper, PLANTED_STEPS);
    let mut watch = watch.borrow_mut();
    watch.close();
    let counts = watch.counts.clone();
    assert_eq!(i64::from(watch.steps), PLANTED_STEPS, "every step watched");
    assert!(
        i64::from(counts[Law::Conserved as usize]) >= PLANTED_STEPS,
        "water made is seen: {}",
        watch.breaches(Law::Conserved).join("; ")
    );
}

/// Not C#'s: the tug's sure hit stepped by advance alone, every flow turned round, keeps her
/// water but is seen running up its head; and stepped as it is, she keeps every law.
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

/// A stepper's watch after so many steps it chose (SinkStepper::advance), from the hit.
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
    let mapped = HitMapper::map_explicit(
        &sure_hit,
        &structure,
        scenario.hit.as_ref().expect("a hit"),
    );
    let mut damage = damage_as_godot_holds((*mapped).clone());
    damage.sea_depth = scenario.sea_depth;
    Arc::new(damage)
}

/// A hit's damage as the Godot game holds it (C#'s TestData.DamageAsGodotHolds): its
/// gashes' rectangles and its trace as 32-bit floats.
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

/// A ship's sure hit baked by a stepper: to her end, or some steps.
fn watched(ship: &str, stepper: SinkStepper, steps: i64) -> Shared<FloodWatch> {
    let structure = Arc::new(crate::common::flooding::structure(ship));
    let damage = damage(ship);
    let sea = Arc::new(sea());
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
    WatchedStepper::new(
        Arc::new(structure_as_godot_steps(ship)),
        damage(ship),
        Arc::new(sea()),
    )
}

/// A ship's bake in a setting of a match on a seed's hit — or her sure hit at 0 — watched to
/// her end.
fn watched_in(ship: &str, setting: &str, seed_value: i64) -> Shared<FloodWatch> {
    let structure: Arc<ShipStructure> = Arc::new(crate::common::flooding::structure(ship));
    let scenario = Arc::new(scenario(&format!("{ship}_{setting}")));
    let sea: Arc<SeaPhysics> = Arc::new(sea());
    let mut damage = if seed_value == 0 {
        let sure_hit = structure.sure_hit.clone().expect("a sure hit");
        (*HitMapper::map_explicit(
            &sure_hit,
            &structure,
            scenario.hit.as_ref().expect("a hit"),
        ))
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

/// A stepper that makes a litre of water in each cell it gives any to (C#'s Making, an
/// override of GiveTo).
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

/// A stepper whose every flow runs the other way: up its head, the water still conserved
/// (C#'s Uphill, an override of Transfer).
fn uphill(mut stepper: SinkStepper) -> SinkStepper {
    stepper.transfer_hook = Some(Hook::new(Arc::new(|_index: i32, amount: f64| -amount)));
    stepper
}
