//! LampCrossingsTests: a cell's lamps short inside the step whose water reached them, and a
//! lamp never changes the bake.

use std::sync::Arc;

use crate::box_barge::BoxBarge;
use crate::common::sinking as data;
use sim::shared::Shared;
use sim::sinking::ship_fitting::FittingKind;
use sim::sinking::ship_power::Power;
use sim::sinking::sink_timeline::EventKind;
use sim::sinking::{Attitude, HitDamage, SeaPhysics, ShipFitting, ShipStructure, SinkBake};
use sim::sinking::{SinkFailures, SinkStepper, SinkTimeline};
use sim::{SimText, Vec3};

/// The hold: its lamps hang the sea's lamp_drop under its ceiling, which stands this far over
/// her waterline.
const HOLD_CEILING: f64 = 0.5;

#[test]
fn a_lamp_never_changes_the_bake() {
    let sea = Arc::new(data::sea());
    let mut dark = baked(barge(false), &sea);
    let mut lit = baked(barge(true), &sea);
    let shorted = shorted_at(&lit, "hold");
    assert!(shorted > 0.0, "the hold's water reaches its lamps");
    assert_eq!(
        shorted_at(&dark, "hold"),
        -1.0,
        "a hold without lamps never shorts"
    );
    assert!(
        shorted_at(&lit, "engine_room") > 0.0,
        "the engine room's lamps short in the lit one"
    );
    assert_eq!(lit.times(), dark.times(), "the same steps");
    assert_eq!(lit.rotations(), dark.rotations(), "the same attitudes");
    assert_eq!(lit.seas(), dark.seas(), "the same sea up her");
    assert_eq!(lit.waters(), dark.waters(), "the same water in every cell");
    assert_eq!(lit.heads(), dark.heads(), "the same heads in every cell");
    assert_eq!(lit.end(), dark.end(), "the same end");
    assert_eq!(lit.gone_at(), dark.gone_at(), "gone at the same second");
    assert_eq!(
        others(&lit, "hold"),
        others(&dark, "hold"),
        "every other event alike"
    );
}

#[test]
fn a_lamp_shorts_inside_the_step_that_reached_it() {
    // The hold's lamps stand lamp_drop under its ceiling's middle: the step before the event
    // stands under them, the step after at or past them.
    let sea = Arc::new(data::sea());
    let structure = barge(true);
    let mut bake = baked(structure.clone(), &sea);
    let shorted = shorted_at(&bake, "hold");
    let times = bake.times().to_vec();
    let mut after = 1;
    while after < times.len() && times[after] < shorted {
        after += 1;
    }

    assert!(after < times.len(), "a step ends at or after it");
    assert!(shorted > times[after - 1], "after the step's start");
    assert!(shorted <= times[after], "by the step's end");
    let cell = structure.cell_named("hold");
    let hold = &structure.cells[cell as usize];
    let lamp = Vec3::new(
        (hold.low.x + hold.high.x) * 0.5,
        hold.high.y - sea.lamp_drop,
        (hold.low.z + hold.high.z) * 0.5,
    );
    let rotations = bake.rotations();
    let heads = bake.heads();
    let cells = bake.cells() as usize;
    let gaps: Vec<f64> = [after - 1, after]
        .iter()
        .map(|&state| {
            let up = Attitude::up(&rotations[state * 9..state * 9 + 9]);
            let height = (up[0] * lamp.x) + (up[1] * lamp.y) + (up[2] * lamp.z);
            height - heads[state * cells + cell as usize]
        })
        .collect();
    assert!(
        gaps[0] > SinkFailures::REACHED,
        "under its lamps before the step"
    );
    assert!(gaps[1] <= SinkFailures::REACHED, "at or past them after it");

    // The timeline keeps the state ending that step — at its microsecond — the hold dark from
    // it.
    let timeline = bake.timeline();
    let frame = timeline.frame_at(times[after] + 1e-6);
    assert!(
        (timeline.times[frame as usize] - times[after]).abs() <= 1e-6,
        "the step's end kept"
    );
    assert_eq!(
        timeline.lit(frame, cell),
        Power::Dark as i32,
        "the hold dark there"
    );
    assert_ne!(
        timeline.lit(frame - 1, cell),
        Power::Dark as i32,
        "and lit before it"
    );

    // Kept for the light it changes, not for its fit: however loose the compaction, the state
    // survives.
    let loose = SinkTimeline::made(&mut bake, 1000.0, 180.0, 1000.0);
    let kept = loose.frame_at(times[after] + 1e-6);
    assert!(
        (loose.times[kept as usize] - times[after]).abs() <= 1e-6,
        "kept however loose the fit"
    );
    assert_eq!(
        loose.lit(kept, cell),
        Power::Dark as i32,
        "the hold dark there too"
    );
}

/// A barge holed in her engine room aft and her hold forward, her generator aft, its emergency
/// power lighting both for an hour; the hold with lamps — a room in it — or none.
fn barge(lit_hold: bool) -> ShipStructure {
    let mut barge = BoxBarge::new(40.0, 10.0, 8.0, 3.0, 3.0);
    barge.section_length = 2.0;
    barge
        .cell(
            "engine_room",
            Vec3::new(-15.0, -3.0, -5.0),
            Vec3::new(-5.0, 1.0, 5.0),
            1.0,
        )
        .rooms = vec!["engine room".to_string()];
    let hold = barge.cell(
        "hold",
        Vec3::new(5.0, -3.0, -5.0),
        Vec3::new(15.0, HOLD_CEILING, 5.0),
        1.0,
    );
    if lit_hold {
        hold.rooms = vec!["hold".to_string()];
    }

    barge.hole("engine_room", Vec3::new(-10.0, -3.0, 0.0), 0.02, true);
    barge.vent("engine_room", Vec3::new(-10.0, 1.0, 0.0), 0.5);
    barge.hole("hold", Vec3::new(10.0, -3.0, 2.0), 0.05, true);
    barge.vent("hold", Vec3::new(10.0, HOLD_CEILING, 0.0), 0.5);
    barge.fittings.push(ShipFitting {
        kind: FittingKind::Generator,
        name: "generator".to_string(),
        cell: "engine_room".to_string(),
        base: Vec3::new(-10.0, -3.0, 2.0),
        drowns_at: 0.5,
        list_limit_deg: 25.0,
        trim_limit_deg: 12.0,
        recovers_deg: 3.0,
        emergency_minutes: 60.0,
        emergency_cells: vec!["engine_room".to_string(), "hold".to_string()],
        ..Default::default()
    });
    barge.structure()
}

fn baked(structure: ShipStructure, sea: &Arc<SeaPhysics>) -> SinkBake {
    let stepper = SinkStepper::new(
        Arc::new(structure),
        Arc::new(HitDamage::default()),
        Arc::clone(sea),
    );
    let mut bake = SinkBake::new(Shared::new(stepper), Arc::clone(sea), 3600.0, None);
    bake.run(SinkBake::EVERY_STEP);
    bake
}

/// A bake's events but the SHORTED ones naming a cell, as text.
fn others(bake: &SinkBake, cell: &str) -> Vec<String> {
    bake.events()
        .iter()
        .filter(|happened| !(happened.kind == EventKind::Shorted && happened.name == cell))
        .map(|happened| {
            format!(
                "{} {} {} {}",
                SimText::round_trip(happened.seconds),
                happened.kind as i32,
                happened.name,
                happened.piece
            )
        })
        .collect()
}

fn shorted_at(bake: &SinkBake, cell: &str) -> f64 {
    bake.events()
        .iter()
        .find(|happened| happened.kind == EventKind::Shorted && happened.name == cell)
        .map_or(-1.0, |happened| happened.seconds)
}
