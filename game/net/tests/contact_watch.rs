//! ContactWatchTests (from the Godot test_contact_watch.gd): the prediction's contact watch
//! counts her water (#626). A body a current carries comes faster than the rules move anything,
//! so a seat it may reach is not clear of it; far from any flowing opening the answer is as dry.

use crate::common;
use net::ContactWatch;
use sim::match_sim::MatchSim;
use sim::ship_pose::ShipPose;
use sim::sink_schedule::{SinkSchedule, SinkScheduleHooks};
use sim::sinking::cell_map::CellMap;
use sim::sinking::flood_cell::FloodCell;
use sim::sinking::ship_opening::{OpeningKind, ShipOpening};
use sim::sinking::ship_structure::ShipStructure;
use sim::ticks::Ticks;
use sim::vec3::Vec3;
use std::sync::Arc;

/// How long the seat's predicted path runs, in seconds.
const SPAN: f64 = 0.3;

/// The water through the doorway, m³ a second: its speed there is √(2 g Δh) across its 2.4 m
/// head, near 6.9 m/s.
const FLOW: f64 = 20.0;

/// A schedule of the test's own: her poses as a calm deck's (`base`), the after half's water to
/// the deckhead and the fore half's 0.6 m deep, its flow passing the doorway between.
struct Flowing {
    base: SinkSchedule,
    cells: Arc<CellMap>,
    levels: Vec<f64>,
    flow: f64,
}

impl SinkScheduleHooks for Flowing {
    fn posed(&self, _schedule: &SinkSchedule, tick: i32) -> Option<ShipPose> {
        let mut pose = self.base.posed(tick);
        pose.cells = Some(Arc::clone(&self.cells));
        pose.levels = self.levels.clone();
        pose.passages = vec!["door".into()];
        pose.flows = vec![self.flow];
        Some(pose)
    }
}

fn cell(cell_name: &str, low: Vec3, high: Vec3) -> FloodCell {
    FloodCell {
        name: cell_name.to_string(),
        low,
        high,
        ..FloodCell::default()
    }
}

/// The flat deck's after and fore halves, joined by a doorway 1 m wide at x = 0.
fn structure() -> ShipStructure {
    let mut made = ShipStructure::default();
    made.cells = vec![
        cell("aft", Vec3::new(-15.0, 0.0, -4.0), Vec3::new(0.0, 3.0, 4.0)),
        cell("fore", Vec3::new(0.0, 0.0, -4.0), Vec3::new(15.0, 3.0, 4.0)),
    ];
    made.openings = vec![ShipOpening {
        name: "door".into(),
        kind: OpeningKind::Door,
        joins: vec!["aft".into(), "fore".into()],
        centre: Vec3::new(0.0, 1.0, 0.0),
        size: Vec3::new(0.0, 2.0, 1.0),
        ..ShipOpening::default()
    }];
    made
}

/// A two-seat match on the flat deck, so many m³ a second passing its doorway.
fn flow_sim(flow: f64) -> MatchSim {
    let mut layout = common::layout(&common::data_root(), "flat_deck");
    let built = Arc::new(structure());
    layout.structure = Some(Arc::clone(&built));
    let levels = vec![layout.freeboard + 3.0, layout.freeboard + 0.6];
    let config = common::match_config(2, None, 1, Some(layout));
    let made = config.schedule_as(Arc::new(
        move |scenario, freeboard, stream, structure, sea, chosen, data_root| {
            let schedule = || {
                SinkSchedule::new(
                    Arc::clone(scenario),
                    freeboard,
                    stream.cloned(),
                    structure.cloned(),
                    sea.cloned(),
                    chosen.cloned(),
                    data_root.map(str::to_string),
                )
            };
            schedule().with_hooks(Arc::new(Flowing {
                base: schedule(),
                cells: Arc::new(CellMap::new(Arc::clone(&built))),
                levels: levels.clone(),
                flow,
            }))
        },
    ));
    assert!(made.is_some(), "the schedule made as asked");
    MatchSim::create(&Arc::new(config))
}

/// Seat 0 standing at a point for SPAN, seat 1 just beyond the reach the rules alone give over
/// it, at the point plus a way: whether the watch has seat 0 clear.
fn clear(mut sim: MatchSim, at: Vec3, way: Vec3) -> bool {
    let rules = Arc::clone(&sim.config.rules);
    let path = vec![at; Ticks::from_seconds(SPAN) as usize + 1];
    let span = (path.len() - 1) as f64 * Ticks::SECONDS_PER_TICK;
    let reach = (2.0 * rules.body_radius) + rules.shove_reach + (rules.fastest_speed() * span);
    common::place(&mut sim, 0, at);
    common::place(&mut sim, 1, at + (way * (reach + 0.05)));
    let snapshot = sim.snapshot();
    ContactWatch::new(&sim.config, &sim.schedule).clear(&snapshot, 0, &path, 0)
}

#[test]
fn a_body_the_current_carries_toward_the_seat_is_near() {
    let at = Vec3::new(0.5, 0.0, 0.0);
    let left = Vec3::new(-1.0, 0.0, 0.0);
    assert!(
        clear(flow_sim(0.0), at, left),
        "still water: beyond the rules' reach"
    );
    assert!(
        !clear(flow_sim(FLOW), at, left),
        "drawn to the doorway, it may reach her"
    );
}

#[test]
fn far_from_any_flowing_opening_the_watch_answers_as_without_water() {
    let at = Vec3::new(14.0, 0.0, 0.0);
    let left = Vec3::new(-1.0, 0.0, 0.0);
    assert!(clear(flow_sim(FLOW), at, left), "beyond the rules' reach");
    assert!(clear(flow_sim(0.0), at, left), "the same in still water");
}
