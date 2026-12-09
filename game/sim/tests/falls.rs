//! C#'s FallsTests, test for test (from the Godot tests/unit/core/test_falls.gd). Falling water
//! and air going free hit bodies (#631, Falls): water pouring down a hole in a floor knocks a
//! body under it off its feet, and dunks a swimmer under it and throws it outward; air going
//! free out of a pocket blows the swimmers by its way out clear.

mod common;

use common::{deck, matches, sims, sinking};
use indexmap::IndexMap;
use sim::brawl_rules::BrawlRules;
use sim::input_frame::InputFrame;
use sim::match_sim::MatchSim;
use sim::player_state::PlayerBody;
use sim::ship_pose::ShipPose;
use sim::sim_event::EventKind;
use sim::sim_math::SimMath;
use sim::sink_schedule::{SinkSchedule, SinkScheduleHooks};
use sim::sinking::cell_map::CellMap;
use sim::sinking::flood_cell::FloodCell;
use sim::sinking::ship_opening::{OpeningKind, ShipOpening};
use sim::sinking::ship_structure::ShipStructure;
use sim::sinking::sink_timeline::{Event, EventKind as TimelineKind, SinkTimeline};
use sim::ticks::Ticks;
use sim::vec2::Vec2;
use sim::vec3::Vec3;
use std::sync::Arc;

/// A rule's field, and what sets it wrong.
type Spoiled = (&'static str, fn(&mut BrawlRules));

#[test]
fn the_rules_reject_negative_pour_and_blast_values() {
    let rules = matches::rules();
    assert!(rules.problems().is_empty(), "the shipped numbers hold");
    let fields: [Spoiled; 5] = [
        ("pour_topple", |bad| bad.pour_topple = -1.0),
        ("blast_time", |bad| bad.blast_time = -1.0),
        ("blast_reach", |bad| bad.blast_reach = -1.0),
        ("blast_speed", |bad| bad.blast_speed = -1.0),
        ("blast_full_air", |bad| bad.blast_full_air = -1.0),
    ];
    for (field, set) in fields {
        let mut bad = rules.clone();
        set(&mut bad);
        assert_eq!(
            bad.problems(),
            vec![format!("brawl rules: {field} must be positive")],
            "{field}"
        );
    }
}

/// The flat deck's lower room's ceiling, where the upper room's stairwell opens, in metres over
/// the deck; and the stairwell's footprint, x then z.
const CEILING: f64 = 2.5;
const WELL: Vec2 = Vec2 { x: 1.0, y: 2.0 };

/// The tick the hold's air goes free at.
const VENTS: i32 = 5;

/// A schedule of the test's own: her poses as a calm deck's (`base`, a schedule built alike
/// without these hooks), every one with a structure's cells' water at some levels (world
/// heights) and their air at some pockets, some flows through the openings named; and, with
/// venting, the hold's air going free at VENTS.
struct Falling {
    base: SinkSchedule,
    structure: Arc<ShipStructure>,
    cells: Arc<CellMap>,
    levels: Vec<f64>,
    pockets: Vec<f64>,
    names: Vec<String>,
    flows: Vec<f64>,
    vented: Option<Arc<SinkTimeline>>,
}

impl SinkScheduleHooks for Falling {
    fn posed(&self, _schedule: &SinkSchedule, tick: i32) -> Option<ShipPose> {
        let mut pose = self.base.posed(tick);
        pose.cells = Some(Arc::clone(&self.cells));
        pose.levels = self.levels.clone();
        pose.pockets = self.pockets.clone();
        pose.passages = self.names.clone();
        pose.flows = self.flows.clone();
        Some(pose)
    }

    fn timeline(&self, _schedule: &SinkSchedule) -> Option<Option<Arc<SinkTimeline>>> {
        Some(self.vented.clone())
    }

    fn physics_tick(&self, _schedule: &SinkSchedule, seconds: f64) -> Option<i32> {
        Some(SimMath::round_to_int(seconds))
    }

    fn passages(&self, _schedule: &SinkSchedule) -> Option<Vec<ShipOpening>> {
        Some(self.structure.openings.clone())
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

fn opening(
    opening_name: &str,
    kind: OpeningKind,
    joins: &[&str],
    centre: Vec3,
    size: Vec3,
) -> ShipOpening {
    ShipOpening {
        name: opening_name.to_string(),
        kind,
        joins: joins.iter().map(|join| join.to_string()).collect(),
        centre,
        size,
        ..ShipOpening::default()
    }
}

/// The flat deck's structure: a room over the deck, CEILING high, with a room over it whose
/// stairwell, WELL across, opens in its ceiling at the deck's middle; and a hold under the
/// deck's after half, a hatch in its top at x = −5; the lower room so high.
fn structure(ceiling: f64) -> ShipStructure {
    let mut made = ShipStructure::default();
    made.cells = vec![
        cell(
            "room",
            Vec3::new(-15.0, 0.0, -4.0),
            Vec3::new(15.0, ceiling, 4.0),
        ),
        cell(
            "upper",
            Vec3::new(-15.0, ceiling, -4.0),
            Vec3::new(15.0, ceiling + 3.0, 4.0),
        ),
        cell(
            "hold",
            Vec3::new(-15.0, -6.0, -4.0),
            Vec3::new(0.0, 0.0, 4.0),
        ),
    ];
    made.openings = vec![
        opening(
            "well",
            OpeningKind::Stairwell,
            &["room", "upper"],
            Vec3::new(0.0, ceiling, 0.0),
            Vec3::new(WELL.x, 0.0, WELL.y),
        ),
        opening(
            "hatch",
            OpeningKind::Hatch,
            &["hold", "room"],
            Vec3::new(-5.0, 0.0, 0.0),
            Vec3::new(2.0, 0.0, 2.0),
        ),
    ];
    made
}

/// A match of so many seats on the flat deck whose rooms' water stands so deep over their
/// floors (room, upper, hold), so many m³ a second pouring down the stairwell a ceiling over
/// the deck — and, with vents, the hold's air going free at VENTS.
fn falls_sim(seats: i32, depths: Vec3, flow: f64, vents: bool, ceiling: f64) -> MatchSim {
    let mut layout = deck::layout("flat_deck");
    let built = Arc::new(structure(ceiling));
    layout.structure = Some(Arc::clone(&built));
    let deck = layout.freeboard;
    let config = sims::config(seats, Some(sinking::calm()), 1, Some(layout));
    let levels = vec![
        deck + depths.x,
        deck + ceiling + depths.y,
        deck - 6.0 + depths.z,
    ];
    let vented = vents.then(|| {
        let mut timeline = SinkTimeline::default();
        timeline.events.push(Event::new(
            f64::from(VENTS),
            TimelineKind::Vented,
            "hold",
            0.0,
            0.0,
        ));
        Arc::new(timeline)
    });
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
            schedule().with_hooks(Arc::new(Falling {
                base: schedule(),
                structure: Arc::clone(&built),
                cells: Arc::new(CellMap::new(Arc::clone(&built))),
                levels: levels.clone(),
                pockets: vec![0.0, 0.0, 10.5],
                names: vec!["well".to_string()],
                flows: vec![flow],
                vented: vented.clone(),
            }))
        },
    ));
    assert!(made.is_some(), "the schedule made as asked");
    MatchSim::create(&Arc::new(config))
}

/// Every seat of so many pressing nothing.
fn idle(seats: i32) -> IndexMap<i32, InputFrame> {
    let mut frames = IndexMap::new();
    for seat in 0..seats {
        frames.insert(seat, sims::frame(seat, Vec2::ZERO, 0, f64::NAN));
    }

    frames
}

#[test]
fn a_body_under_a_pouring_stairwell_is_staggered_and_one_beside_it_is_not() {
    let mut sim = falls_sim(2, Vec3::new(0.0, 1.0, 0.0), 1.0, false, CEILING);
    sims::place(&mut sim, 0, Vec3::new(0.1, 0.0, 0.2), 0.0);
    sims::place(&mut sim, 1, Vec3::new((WELL.x * 0.5) + 1.0, 0.0, 0.0), 0.0);
    sims::step(&mut sim, Some(&idle(2)), 1);
    let under = &sim.state.seats[0];
    let beside = &sim.state.seats[1];
    assert!(
        under.is_staggered(),
        "knocked off its feet by the water falling 2.5 m"
    );
    assert_eq!(
        under.body,
        PlayerBody::Grounded,
        "on a dry deck: still on it"
    );
    assert!(
        !beside.is_staggered(),
        "a metre beside the footprint: nothing"
    );
    assert_eq!(
        Vec2::new(beside.pos.x, beside.pos.z).held(),
        Vec2::new((WELL.x * 0.5) + 1.0, 0.0)
    );
}

#[test]
fn a_body_knocked_down_under_a_pour_is_washed_out_from_under_it() {
    let mut sim = falls_sim(1, Vec3::new(0.0, 1.0, 0.0), 1.0, false, CEILING);
    sims::place(&mut sim, 0, Vec3::new(0.1, 0.0, 0.2), 0.0);
    sims::step(&mut sim, Some(&idle(1)), Ticks::RATE * 2);
    let knocked = &sim.state.seats[0];
    let outside = Vec2::new(
        knocked.pos.x.abs() - (WELL.x * 0.5),
        knocked.pos.z.abs() - (WELL.y * 0.5),
    )
    .held();
    assert!(
        SimMath::max(outside.x, outside.y) > 0.0,
        "washed out of the cascade's footprint"
    );
    assert!(
        knocked.pos.z > 0.2,
        "outward, the way it stood off the footprint's middle"
    );
}

#[test]
fn a_pour_under_the_topple_staggers_no_one() {
    let mut sim = falls_sim(1, Vec3::new(0.0, 1.0, 0.0), 0.1, false, CEILING);
    sims::place(&mut sim, 0, Vec3::ZERO, 0.0);
    sims::step(&mut sim, Some(&idle(1)), 3);
    assert!(
        !sim.state.seats[0].is_staggered(),
        "0.1 m³ a second: too light to stagger"
    );
}

#[test]
fn a_body_knocked_down_in_water_deep_enough_to_swim_goes_into_it() {
    // Half a metre: wadeable on its feet, but too deep to stand back up in (stand_depth).
    let mut sim = falls_sim(1, Vec3::new(0.5, 1.0, 0.0), 1.0, false, CEILING);
    sims::place(&mut sim, 0, Vec3::ZERO, 0.0);
    let events = sims::step(&mut sim, Some(&idle(1)), 1);
    assert_eq!(
        sim.state.seats[0].body,
        PlayerBody::Swimming,
        "into the water"
    );
    assert_eq!(
        sims::of(&events, EventKind::EnteredWater).len(),
        1,
        "as any fall in"
    );
}

#[test]
fn a_swimmer_under_a_pour_is_dunked_and_thrown_outward() {
    // Water 2.4 m deep under a stairwell 4.5 m over the deck: a swimmer rests afloat in it.
    let mut poured = falls_sim(1, Vec3::new(2.4, 1.0, 0.0), 1.0, false, 4.5);
    let mut still = falls_sim(1, Vec3::new(2.4, 1.0, 0.0), 0.0, false, 4.5);
    for sim in [&mut poured, &mut still] {
        sims::swim(sim, 0, Vec3::new(0.2, 0.0, 0.4), 0.0);
        sims::step(sim, Some(&idle(1)), 6);
    }

    let under = &poured.state.seats[0];
    let calm = &still.state.seats[0];
    assert_eq!(under.body, PlayerBody::Swimming);
    assert!(
        under.pos.y < calm.pos.y - 0.1,
        "pushed down under the water"
    );
    assert!(
        under.pos.x > calm.pos.x + 0.05,
        "thrown out of the footprint's middle"
    );
    assert!(under.pos.z > calm.pos.z + 0.05, "away from it");
}

#[test]
fn a_swimmer_by_a_pocket_s_way_out_is_blown_clear_as_its_air_goes_free() {
    // The room's water 2.4 m deep over the hold, the hold's 5.5 m deep under its 0.5 m of air:
    // by the hatch, a swimmer diving; one 5 m off; one in the hold, under the hatch.
    let mut blown = falls_sim(3, Vec3::new(2.4, 0.0, 5.5), 0.0, true, CEILING);
    let mut still = falls_sim(3, Vec3::new(2.4, 0.0, 5.5), 0.0, false, CEILING);
    let places = [
        Vec3::new(-3.5, 0.0, 0.0),
        Vec3::new(1.0, 0.0, 0.0),
        Vec3::new(-5.0, -4.0, 0.0),
    ];
    for sim in [&mut blown, &mut still] {
        for (seat, &at) in places.iter().enumerate() {
            sims::swim(sim, seat as i32, at, 0.0);
        }

        sims::step(sim, Some(&idle(3)), VENTS);
        sim.state.seats[0].pos = Vec3::new(-3.5, 0.2, 0.0).held();
        sim.state.seats[0].vel = Vec3::new(0.0, -2.0, 0.0);
    }

    sims::step(&mut blown, Some(&idle(3)), 1);
    sims::step(&mut still, Some(&idle(3)), 1);
    let near = &blown.state.seats[0];
    assert!(near.pos.y > still.state.seats[0].pos.y + 0.05, "blown up");
    assert!(
        near.pos.x > still.state.seats[0].pos.x,
        "and away from the hatch"
    );
    let blast = Ticks::from_seconds(matches::rules().blast_time);
    sims::step(&mut blown, Some(&idle(3)), blast - 1);
    sims::step(&mut still, Some(&idle(3)), blast - 1);
    assert!(
        blown.state.seats[0].pos.x > still.state.seats[0].pos.x + 0.3,
        "blown clear"
    );
    assert_eq!(
        blown.state.seats[1].pos, still.state.seats[1].pos,
        "beyond blast_reach: nothing"
    );
    assert_eq!(
        blown.state.seats[2].pos, still.state.seats[2].pos,
        "inside the hold: nothing"
    );
    let after = blown.state.seats[0].vel.x;
    sims::step(&mut blown, Some(&idle(3)), 1);
    assert!(
        blown.state.seats[0].vel.x < after,
        "the blast over, it blows no more"
    );
}
