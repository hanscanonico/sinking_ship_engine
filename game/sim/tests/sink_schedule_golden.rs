//! SinkScheduleGoldenTests: SinkSchedule, and what reads its poses — ShipPose, WaterFronts,
//! Currents, AirVents and the water questions of Surfaces — held to what the Godot game answers
//! over a baked timeline (`golden/sink_schedule.txt`, moved from SinkScheduleGoldens by
//! `tools/cs_goldens.py`, printed by tools/godot_goldens/sink_schedule.gd, the game's extension
//! off). The schedule is handed the bake the bake's own goldens hold to Godot's last bit
//! (sink_bake_golden.rs: the rule's hit, its damage as Godot holds it, baked on the ship as
//! Godot steps her), so until her hull parts every tick the schedule works out — the hit, her
//! end, her going, each event's, each fall's — and everything it only reads off the timeline —
//! her lights, her doors, her flows — is asserted the same, and what it announces on every tick
//! is held by a digest.
//!
//! A pose is not Godot's bits: Godot keeps her transform, a Basis and a Vector3, in 32-bit
//! floats, and the sim in 64. Her leans, her transform, her cells' water and what is read off
//! them at a point are held within the shares of `within`, measured on these runs. What is
//! chosen off a pose at a point — its cell, whether it is wet, the way out of the sea — is
//! asserted the same too, and holds at these seeded points.
//!
//! Once a hinge forms in her hull and it parts, her pieces are cut where the sim worked them out
//! and Godot's on 32-bit vectors (PieceStructure), and the bakes differ from there: from that
//! tick on only her pieces, their spans, which stand and how many cells each has are asserted;
//! and where her cells' first water runs (WaterFronts), made from the whole timeline, is held
//! only on the runs whose hull stays whole.
//!
//! Faces' answer on each `decks` line (`Faces::up_after`) is P3's: it has a test of its own
//! here, ignored until Faces lands. C# runs the Titanic in its Slow category; here every run is
//! a test of its own.

mod common;

use std::collections::BTreeMap;
use std::sync::Arc;

use common::golden_text::{self, number, numbers, same, words};
use common::{deck, flooding, sha256};
use sim::shared::Shared;
use sim::sinking::must_sink::{Choice, MustSink};
use sim::sinking::sink_timeline::{EventKind, SinkTimeline};
use sim::sinking::{HitDamage, HullBreak, SinkBake, SinkStepper};
use sim::{AirVents, BrawlRules, Currents, Faces, SeedStreams, ShipLayout, ShipPose, Surfaces};
use sim::{SinkSchedule, Vec3};

/// How near two openings' tops stand, in metres, for either to be the way a cell's air goes
/// out.
const TIED: f64 = 1e-5;

/// How near a number of a pose is held to Godot's, by what it is: a share of its size, of 1
/// at least.
fn within(kind: &str) -> f64 {
    match kind {
        "leans" => 1e-6,
        "turn" => 5e-7,
        "origin" => 1e-6,
        "levels" => 5e-6,
        "pockets" => 1e-9,
        "slope" => 2e-6,
        "water" => 1e-5,
        "current" => 2e-6,
        "climb" => 1e-6,
        "reaches" => 1e-9,
        "front" => 1e-6,
        "pours" => 1e-9,
        "clock" => 1e-9,
        _ => panic!("no share for {kind}"),
    }
}

macro_rules! runs {
    ($($test:ident, $faces:ident, $run:literal;)*) => {
        $(
            #[test]
            fn $test() {
                the_schedule_answers_as_godots($run);
            }

            #[test]
            #[ignore = "needs Faces::up_after (P3)"]
            fn $faces() {
                faces_turn_as_godots($run);
            }
        )*

        #[test]
        fn every_run_of_the_golden_is_a_test() {
            let ours: Vec<&str> = vec![$($run),*];
            let given: Vec<String> = golden_text::lines("sink_schedule")
                .iter()
                .filter(|line| line.starts_with("run "))
                .map(|line| words(line)[1].to_string())
                .collect();
            assert_eq!(ours, given);
        }
    };
}

runs! {
    steamer_open_sea_1701_answers_as_godots, steamer_open_sea_1701_turns_up_as_godots, "steamer_open_sea:1701";
    steamer_coast_1701_answers_as_godots, steamer_coast_1701_turns_up_as_godots, "steamer_coast:1701";
    freighter_coast_1701_answers_as_godots, freighter_coast_1701_turns_up_as_godots, "freighter_coast:1701";
    titanic_open_sea_1701_answers_as_godots, titanic_open_sea_1701_turns_up_as_godots, "titanic_open_sea:1701";
}

/// A run's ship, her schedule handed Godot's choice, and what reads its poses.
struct Ran {
    rules: Arc<BrawlRules>,
    layout: Arc<ShipLayout>,
    schedule: SinkSchedule,
    timeline: Arc<SinkTimeline>,
    /// The tick her bake stops being Godot's: where she first hinges or parts.
    parts: i32,
}

impl Ran {
    fn new(run: &str) -> Self {
        let (scenario_name, seed) = run.split_once(':').expect("a run");
        let seed: i64 = seed.parse().expect("a seed");
        let ship = scenario_name
            .strip_suffix("_coast")
            .or_else(|| scenario_name.strip_suffix("_open_sea"))
            .expect("a ship's scenario");
        let sea = Arc::new(flooding::sea());
        let rules = Arc::new(deck::rules());
        let layout = Arc::new(deck::layout(ship));
        let structure = Arc::clone(layout.structure.as_ref().expect("her structure"));
        let scenario = Arc::new(common::sinking::scenario(scenario_name));
        let choice = godots_choice(ship, &structure, &scenario, seed, &sea);
        let mut schedule = SinkSchedule::new(
            scenario,
            layout.freeboard,
            None,
            Some(structure),
            Some(sea),
            Some(choice),
            Some(deck::root()),
        );
        schedule.place_falls(&layout, rules.railing_height, &deck::grid());
        let timeline = schedule.timeline().expect("its timeline");
        let parts = if timeline.parents.len() > 1 {
            schedule.physics_tick(first_parting(&timeline))
        } else {
            i32::MAX
        };
        Ran {
            rules,
            layout,
            schedule,
            timeline,
            parts,
        }
    }

    /// The lines of the golden of this run.
    fn lines(run: &str) -> Vec<String> {
        golden_text::lines("sink_schedule")
            .into_iter()
            .filter(|line| {
                let said = words(line);
                said.len() >= 2 && said[1] == run
            })
            .collect()
    }
}

/// The tick a line asks about: the third word of every line that holds a pose.
fn tick_of(said: &[&str]) -> i32 {
    let kind = said[0];
    if said.len() > 2 && !["piece", "placed", "events", "front", "run"].contains(&kind) {
        int(said[2])
    } else {
        0
    }
}

fn the_schedule_answers_as_godots(run: &str) {
    let ran = Ran::new(run);
    let schedule = &ran.schedule;
    let timeline = &ran.timeline;
    let rules = &ran.rules;
    let structure = Arc::clone(ran.layout.structure.as_ref().expect("her structure"));
    let parts = ran.parts;
    let mut surfaces = deck::surfaces(&ran.layout);
    let mut more = schedule.damage().expect("its damage").openings.clone();
    more.extend(schedule.failing().iter().cloned());
    let sea = flooding::sea();
    let mut currents = Currents::new(
        Some(Arc::clone(rules)),
        Arc::clone(&structure),
        Some(more),
        sea.gravity,
    );
    let vents = AirVents::new(
        Arc::clone(&structure),
        schedule.passages(),
        schedule.failing().to_vec(),
    );
    let mut tally = Tally::default();
    let mut placed = 0;
    let mut poses = 0;
    let mut chosen = 0;
    let mut tied = 0;
    let mut pose: Option<Arc<ShipPose>> = None;
    for line in Ran::lines(run) {
        let line = line.as_str();
        let said = words(line);
        let tick = tick_of(&said);
        let whole = tick < parts;
        match said[0] {
            "run" => {
                if parts == i32::MAX {
                    assert_eq!(
                        [
                            schedule.hit_tick(),
                            schedule.end_tick(),
                            schedule.gone_tick(),
                            schedule.plunge_tick()
                        ],
                        [int(said[2]), int(said[3]), int(said[4]), int(said[5])],
                        "{line}"
                    );
                    assert_eq!(timeline.count(), int(said[7]), "{line}");
                }

                assert_eq!(schedule.hit_tick(), int(said[2]), "{line}");
                assert_eq!(schedule.piece_count(), int(said[6]), "{line}");
                assert_eq!(timeline.is_whole(), said[8] == "1", "{line}");
            }
            "piece" => {
                let piece = int(said[2]);
                let span = schedule.span_of(piece);
                tally.hold("front", span.x, number(said[3]), line);
                tally.hold("front", span.y, number(said[4]), line);
                assert_eq!(schedule.parent_of(piece), int(said[5]), "{line}");
                assert_eq!(
                    schedule.piece_gone_tick(piece) == -1,
                    int(said[6]) == -1,
                    "{line}"
                );
                assert_eq!(
                    schedule.structure_of(piece).cells.len() as i32,
                    int(said[7]),
                    "{line}"
                );
            }
            "placed" => {
                let scheduled = &schedule.scheduled_events()[placed];
                placed += 1;
                assert_eq!(scheduled.event.kind as i32, int(said[2]), "{line}");
                assert_eq!(word(&scheduled.event.platform), said[3], "{line}");
                assert_eq!(scheduled.event.railing, int(said[4]), "{line}");
                if scheduled.at < parts {
                    assert_eq!(scheduled.at, int(said[5]), "{line}");
                    assert_eq!(scheduled.warned_at, int(said[6]), "{line}");
                }
            }
            "events" => {
                if parts == i32::MAX {
                    let mut told = Vec::new();
                    for at in 0..schedule.end_tick() + 90 {
                        for sim_event in schedule.events_at(at) {
                            told.push(format!(
                                "{at} {} {} {}",
                                sim_event.kind as i32,
                                sim_event.cell,
                                common::hex(sim_event.heel_deg)
                            ));
                        }
                    }

                    assert_eq!(told.len() as i32, int(said[2]), "{line}");
                    assert_eq!(sha(told.join("|").as_bytes()), said[3], "{line}");
                }
            }
            "front" => {
                // Where a cell's first water runs is made from the whole timeline: a hull that
                // parts has other fronts than Godot's from the start.
                if parts == i32::MAX {
                    let fronts = schedule.water_fronts().expect("its fronts");
                    let cell = int(said[2]);
                    assert!(fronts.spreading_cells().contains(&cell), "{line}");
                    let of = fronts.of_cell(cell);
                    assert_eq!([of.x, of.y], [int(said[3]), int(said[4])], "{line}");
                    let span = fronts.span_of(cell);
                    let rect = fronts.rect_of(of.x);
                    tally.hold_all(
                        "front",
                        &[span.x, span.y, rect.x, rect.y, rect.z, rect.w],
                        &numbers(&said, 5, 6),
                        line,
                    );
                }
            }
            "pose" => {
                let posed = schedule.pose_at(tick);
                poses += 1;
                hold_pose(&mut tally, schedule, &posed, tick, whole, &said, line);
                pose = Some(posed);
            }
            "levels" => {
                let pose = pose.as_ref().expect("a pose");
                if whole {
                    tally.hold_all("levels", &pose.levels, &rest(&said, 3), line);
                } else {
                    assert_eq!(pose.levels.len(), rest(&said, 3).len(), "{line}");
                }
            }
            "pockets" => {
                if whole {
                    let pose = pose.as_ref().expect("a pose");
                    tally.hold_all("pockets", &pose.pockets, &rest(&said, 3), line);
                }
            }
            "lit" => {
                if whole {
                    let pose = pose.as_ref().expect("a pose");
                    assert_eq!(digits(&pose.lit), said[3], "{line}");
                }
            }
            "doors" => {
                if whole {
                    hold_doors(pose.as_ref().expect("a pose"), &said, line);
                }
            }
            "flows" => {
                let pose = pose.as_ref().expect("a pose");
                assert_eq!(pose.flows.len() as i32, int(said[3]), "{line}");
                if whole {
                    let bytes: Vec<u8> = pose
                        .flows
                        .iter()
                        .flat_map(|flow| flow.to_le_bytes())
                        .collect();
                    assert_eq!(sha(&bytes), said[4], "{line}");
                }
            }
            "reached" => {
                if parts == i32::MAX {
                    let pose = pose.as_ref().expect("a pose");
                    assert_eq!(digits(&pose.spreading), said[3], "{line}");
                    assert_eq!(ints(&pose.spread_cells), said[4], "{line}");
                    tally.hold_all("reaches", &pose.reaches, &rest(&said, 5), line);
                }
            }
            "piecepose" => {
                let pose = pose.as_ref().expect("a pose");
                let own = &pose.of_piece(int(said[3]));
                let expected = numbers(&said, 4, 15);
                if whole {
                    hold_place(&mut tally, own, &expected, line);
                }

                assert_eq!(own.levels.len() as i32, int(said[19]), "{line}");
            }
            "water" => {
                if whole {
                    let pose = pose.as_ref().expect("a pose");
                    hold_water(
                        &mut tally,
                        pose,
                        &surfaces,
                        &mut currents,
                        rules,
                        &said,
                        line,
                    );
                    chosen += 1;
                }
            }
            "decks" => {
                let pose = pose.as_ref().expect("a pose");
                surfaces.honour(pose, None, None, false);
                if whole {
                    assert_eq!(surfaces.highest_platform(pose), int(said[3]), "{line}");
                    assert_eq!(surfaces.sunk(pose, 0.5), said[4] == "1", "{line}");
                    // said[5], Faces' up: faces_turn_as_godots.
                    let flooded: String = (0..surfaces.count().min(60))
                        .map(|surface| {
                            if surfaces.flooded(surface, pose) {
                                '1'
                            } else {
                                '0'
                            }
                        })
                        .collect();
                    assert_eq!(flooded, said[6], "{line}");
                }
            }
            "pours" => {
                if whole {
                    let pose = pose.as_ref().expect("a pose");
                    let pours = currents.pours(pose);
                    assert_eq!(pours.len() as i32, int(said[3]), "{line}");
                    for (at, pour) in pours.iter().enumerate() {
                        assert_eq!(pour.opening.name, said[4 + at * 4], "{line}");
                        tally.hold("pours", pour.flow, number(said[5 + at * 4]), line);
                        tally.hold("pours", pour.speed, number(said[6 + at * 4]), line);
                        assert_eq!(pour.lower, int(said[7 + at * 4]), "{line}");
                    }
                }
            }
            "vents" => {
                if whole {
                    let pose = pose.as_ref().expect("a pose");
                    let ways: Vec<&str> = said[3].split(',').collect();
                    assert!(ways.len() >= structure.cells.len(), "{line}");
                    for (cell, way) in ways.iter().take(structure.cells.len()).enumerate() {
                        tied += hold_way_out(&vents, cell as i32, pose, int(way), line);
                    }
                }
            }
            _ => panic!("a line of no kind known: {line}"),
        }
    }

    assert_eq!(poses, 14, "every pose of the run asked");
    assert_eq!(
        placed,
        schedule.scheduled_events().len(),
        "every placed event held"
    );
    println!(
        "{run}: {chosen} points asked while whole, {tied} ways out of a cell another opening as high; the worst off by a share of {tally}"
    );
    for (kind, worst) in &tally.worst {
        assert!(
            *worst < within(kind),
            "{run}: {kind} off by {worst:e} ({})",
            tally.place[kind]
        );
    }
}

/// The `decks` lines' Faces column: the face that is up after each pose, from the deck,
/// keeping to the rules' brace (P3's Faces).
fn faces_turn_as_godots(run: &str) {
    let ran = Ran::new(run);
    for line in Ran::lines(run) {
        let said = words(&line);
        if said[0] != "decks" || tick_of(&said) >= ran.parts {
            continue;
        }

        let pose = ran.schedule.pose_at(tick_of(&said));
        assert_eq!(
            Faces::up_after(&pose, sim::faces::Up::Deck as i32, ran.rules.brace_holds_to),
            int(said[5]),
            "{line}"
        );
    }
}

/// The rule's choice as Godot's schedule holds it: its hit, its damage as Godot holds it and
/// that damage baked on the ship as Godot steps her (sink_bake_golden.rs).
fn godots_choice(
    ship: &str,
    structure: &Arc<sim::sinking::ShipStructure>,
    scenario: &Arc<sim::SinkScenario>,
    seed: i64,
    sea: &Arc<sim::sinking::SeaPhysics>,
) -> Arc<Choice> {
    let choice = MustSink::choose(structure, scenario, &SeedStreams::derive(seed, "sink"), sea);
    let damage = damage_as_godot_holds(choice.damage.as_ref().expect("its damage"));
    let mut cap = scenario.bake_cap;
    if !choice.sure && scenario.explicit_hit.is_none() && scenario.sinks_within > 0.0 {
        cap = scenario.sinks_within.min(scenario.bake_cap);
    }

    let stepper = SinkStepper::new(
        Arc::new(flooding::structure_as_godot_steps(ship)),
        Arc::clone(&damage),
        Arc::clone(sea),
    );
    let mut bake = SinkBake::new(
        Shared::new(stepper),
        Arc::clone(sea),
        cap,
        HullBreak::of(structure, &damage, sea),
    );
    bake.run(SinkBake::EVERY_STEP);
    Arc::new(Choice {
        hit: choice.hit.clone(),
        damage: Some(damage),
        timeline: Some(bake.timeline()),
        ..Default::default()
    })
}

/// Her damage as Godot holds it: each gash's centre and size, and the trace, as 32-bit floats.
fn damage_as_godot_holds(damage: &Arc<HitDamage>) -> Arc<HitDamage> {
    let mut held = (**damage).clone();
    for opening in &mut held.openings {
        opening.centre = as_floats(opening.centre);
        opening.size = as_floats(opening.size);
    }

    for point in &mut held.trace {
        *point = as_floats(*point);
    }

    Arc::new(held)
}

fn as_floats(value: Vec3) -> Vec3 {
    Vec3::new(
        f64::from(value.x as f32),
        f64::from(value.y as f32),
        f64::from(value.z as f32),
    )
}

/// The second a hinge first forms in her hull, or she first parts: from where her bake is no
/// longer Godot's (sink_bake_golden.rs' "broke").
fn first_parting(timeline: &SinkTimeline) -> f64 {
    let mut first = f64::INFINITY;
    for &born in timeline.born.iter().skip(1) {
        first = first.min(born);
    }

    for told in &timeline.events {
        if told.kind == EventKind::Hinging {
            first = first.min(told.seconds);
        }
    }

    first
}

fn hold_pose(
    tally: &mut Tally,
    schedule: &SinkSchedule,
    pose: &ShipPose,
    tick: i32,
    whole: bool,
    said: &[&str],
    line: &str,
) {
    let expected = numbers(said, 3, 20);
    if !whole {
        assert_eq!(joined(&pose.standing), said[24], "{line}");
        return;
    }

    hold_place(tally, pose, &expected, line);
    same(pose.lurch_warning, expected[15], line);
    same(pose.lurch, expected[16], line);
    tally.hold("slope", pose.slope_deg(), expected[17], line);
    tally.hold("water", pose.highest_water(), expected[18], line);

    // Her paced clock is made from how far she has flooded over the whole timeline: a hull
    // that parts later paces her a last digit apart from the start.
    if schedule.piece_count() == 1 {
        same(schedule.physics_at(tick), expected[19], line);
    } else {
        tally.hold("clock", schedule.physics_at(tick), expected[19], line);
    }

    assert_eq!(word(&schedule.phase_at(tick)), said[23], "{line}");
    assert_eq!(joined(&pose.standing), said[24], "{line}");
    assert_eq!(pose.falls.len() as i32, int(said[25]), "{line}");
    assert_eq!(pose.felled.len() as i32, int(said[26]), "{line}");
    assert_eq!(names(&pose.collapsed), said[27], "{line}");
    assert_eq!(names(&pose.collapsing), said[28], "{line}");
    assert_eq!(ints(&pose.broken_railings), said[29], "{line}");
}

/// C#'s `string.Join(",", …)`: nothing at all for none, where `ints` prints "-".
fn joined(values: &[i32]) -> String {
    values
        .iter()
        .map(i32::to_string)
        .collect::<Vec<_>>()
        .join(",")
}

/// A pose's sink and leans and its transform against fifteen numbers of a line.
fn hold_place(tally: &mut Tally, pose: &ShipPose, expected: &[f64], line: &str) {
    let turn = pose.transform.basis;
    let origin = pose.transform.origin;
    tally.hold("origin", pose.sink, expected[0], line);
    tally.hold("leans", pose.trim_deg, expected[1], line);
    tally.hold("leans", pose.heel_deg, expected[2], line);
    let (x, y, z) = (turn.x(), turn.y(), turn.z());
    tally.hold_all(
        "turn",
        &[x.x, x.y, x.z, y.x, y.y, y.z, z.x, z.y, z.z],
        &expected[3..12],
        line,
    );
    tally.hold_all(
        "origin",
        &[origin.x, origin.y, origin.z],
        &expected[12..15],
        line,
    );
}

fn hold_doors(pose: &ShipPose, said: &[&str], line: &str) {
    let mut doors = 0;
    if said[3] != "-" {
        for door in said[3].split(',') {
            let (name, shut) = door.split_once('=').expect("a door");
            let held = pose
                .doors_shut
                .get(name)
                .unwrap_or_else(|| panic!("{name} shut: {line}"));
            same(*held, number(shut), &format!("{name}: {line}"));
            doors += 1;
        }
    }

    assert_eq!(pose.doors_shut.len(), doors, "{line}");
    let mut opened = 0;
    if said[4] != "-" {
        for given in said[4].split(',') {
            let (name, how) = given.split_once('=').expect("an opening");
            let held = pose
                .opened
                .get(name)
                .unwrap_or_else(|| panic!("{name} opened: {line}"));
            assert_eq!(*held, int(how), "{name}: {line}");
            opened += 1;
        }
    }

    assert_eq!(pose.opened.len(), opened, "{line}");
}

/// The water at a point of a line under a pose.
fn hold_water(
    tally: &mut Tally,
    pose: &Arc<ShipPose>,
    surfaces: &Surfaces,
    currents: &mut Currents,
    rules: &BrawlRules,
    said: &[&str],
    line: &str,
) {
    let point = Vec3::new(single(said[3]), single(said[4]), single(said[5]));
    let expected = numbers(said, 6, 7);
    let current = currents.at(pose, point);
    tally.hold_all(
        "water",
        &[
            pose.world_height(point),
            pose.water_level(point),
            pose.water_height(point),
            pose.above_water(point),
            pose.above_water_held(point),
        ],
        &expected[..5],
        line,
    );
    tally.hold_all("current", &[current.x, current.y], &expected[5..7], line);
    assert_eq!(
        pose.in_pocket(point),
        said[13] == "1",
        "in a pocket: {line}"
    );
    assert_eq!(pose.cell_at(point), int(said[14]), "its cell: {line}");
    assert_eq!(pose.lit_at(point), int(said[15]), "its light: {line}");
    assert_eq!(surfaces.wet(point, pose), said[16] == "1", "wet: {line}");
    let climb = surfaces.nearest_climb(point, pose, rules, 8.0, rules.climb_reach, 0.0);
    if said[17] == "-" {
        assert!(climb.is_none(), "no way out: {line}");
    } else {
        let climb = climb.unwrap_or_else(|| panic!("a way out: {line}"));
        assert_eq!(climb.surface, int(said[17]), "the way out: {line}");
        tally.hold_all(
            "climb",
            &[
                climb.stand.x,
                climb.stand.y,
                climb.stand.z,
                climb.aim.x,
                climb.aim.y,
                climb.aim.z,
            ],
            &numbers(said, 18, 6),
            line,
        );
    }
}

/// The way a cell's air goes out against Godot's: the same opening, or one whose top stands
/// as high to within TIED — the first of those as high goes, and which are as high is the last
/// digit of a 32-bit transform there. 1 where it is another.
fn hold_way_out(
    vents: &AirVents,
    cell: i32,
    pose: &Arc<ShipPose>,
    expected: i32,
    line: &str,
) -> i32 {
    let way = vents.way_out(cell, pose);
    if way == expected {
        return 0;
    }

    assert!(way != -1 && expected != -1, "cell {cell}: {line}");
    let ours = AirVents::top_of(pose.transform, vents.span(way));
    let godots = AirVents::top_of(pose.transform, vents.span(expected));
    assert!(
        (ours - godots).abs() <= TIED,
        "cell {cell}: {ours} against {godots}: {line}"
    );
    1
}

/// The numbers of a line from a word on, none where it says "-".
fn rest(said: &[&str], from: usize) -> Vec<f64> {
    if said[from] == "-" {
        Vec::new()
    } else {
        numbers(said, from, said.len() - from)
    }
}

fn word(named: &str) -> String {
    if named.is_empty() {
        "-".to_string()
    } else {
        named.replace(' ', "_")
    }
}

fn names(named: &[String]) -> String {
    if named.is_empty() {
        "-".to_string()
    } else {
        named
            .iter()
            .map(|name| word(name))
            .collect::<Vec<_>>()
            .join(",")
    }
}

fn ints(values: &[i32]) -> String {
    if values.is_empty() {
        "-".to_string()
    } else {
        joined(values)
    }
}

fn digits(values: &[u8]) -> String {
    if values.is_empty() {
        "-".to_string()
    } else {
        values.iter().map(u8::to_string).collect()
    }
}

fn int(word: &str) -> i32 {
    word.parse()
        .unwrap_or_else(|_| panic!("a whole number: {word}"))
}

/// A number printed as the 32 bits of a Godot vector's component.
fn single(word: &str) -> f64 {
    f64::from(f32::from_bits(u32::from_str_radix(word, 16).expect(word)))
}

fn sha(bytes: &[u8]) -> String {
    sha256(bytes)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

/// The worst a number of each kind stood from Godot's, as a share of its size, of 1 at least.
#[derive(Default)]
struct Tally {
    worst: BTreeMap<String, f64>,
    place: BTreeMap<String, String>,
}

impl Tally {
    fn hold(&mut self, kind: &str, actual: f64, expected: f64, line: &str) {
        if !expected.is_finite() || !actual.is_finite() {
            same(actual, expected, &format!("{kind}: {line}"));
            return;
        }

        let off = (actual - expected).abs() / expected.abs().max(1.0);
        if self.worst.get(kind).is_none_or(|&worst| off > worst) {
            self.worst.insert(kind.to_string(), off);
            self.place
                .insert(kind.to_string(), line.chars().take(160).collect());
        }
    }

    fn hold_all(&mut self, kind: &str, actual: &[f64], expected: &[f64], line: &str) {
        assert_eq!(actual.len(), expected.len(), "{kind}: {line}");
        for (&a, &e) in actual.iter().zip(expected) {
            self.hold(kind, a, e, line);
        }
    }
}

impl std::fmt::Display for Tally {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let told: Vec<String> = self
            .worst
            .iter()
            .map(|(kind, worst)| format!("{kind} {worst:.1e}"))
            .collect();
        write!(f, "{}", told.join(", "))
    }
}
