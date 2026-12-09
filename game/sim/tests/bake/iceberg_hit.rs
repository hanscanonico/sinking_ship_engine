//! IcebergHitTests (from the Godot tests/unit/core/test_iceberg_hit.gd, test for test). The
//! match's iceberg hit (§5b.1, D4): drawn first off the sinking stream from its scenario's bands,
//! a pure function of (ship, scenario, seed); its gash one opening per cell of the steamer it
//! crosses within its bite, where it crosses — to the sea from the cell at her shell, into that
//! cell from one behind it; and the doors that jam and the portholes left open drawn at their
//! rates. Each seed's first draw, as a match draws it before the must-sink rule (MustSinkTests)
//! has its say. The drawn values are also held to what Godot 4.7.1 drew
//! (tests/golden/ship_structure.txt, its `hit` and `log_even` lines), and the sea's data to
//! its `sea` line.

use indexmap::{IndexMap, IndexSet};
use std::sync::Arc;

use crate::common::flooding;
use crate::common::sinking as data;
use sim::player_state::Cause;
use sim::sinking::flood_cell::CellKind;
use sim::sinking::sea_physics::SeaPhysics;
use sim::sinking::ship_opening::{OpeningKind, OpeningStart};
use sim::sinking::{HitDamage, HitMapper, IcebergHit, ShipOpening, ShipStructure};
use sim::{MatchSim, MatchTranscript, Rect2, SeedStreams, ShipLayout, SimEvent, SimMath};
use sim::{SimText, SinkScenario, SinkSchedule, Ticks, Vec2};

const SEED: i64 = 1701;
const SPREAD_SEEDS: i64 = 200;
const RATE_SEEDS: i64 = 1000;

/// How many standard deviations a count of a binomial's successes may stray from its mean, at
/// most.
const DEVIATIONS: f64 = 4.0;

/// Metres the gash's openings may stand off what they are checked against: the floats of a
/// Vector3.
const EPSILON: f64 = 0.001;

const SCENARIO: &str = "steamer_open_sea";

/// The steamer, her layout and her open sea's scenario.
struct Steamer {
    structure: Arc<ShipStructure>,
    layout: ShipLayout,
    sinking: SinkScenario,
}

fn steamer() -> Steamer {
    Steamer {
        structure: Arc::new(flooding::structure("steamer")),
        layout: data::layout("steamer"),
        sinking: data::scenario(SCENARIO),
    }
}

/// The first hit her match on a seed draws, and what it does to her.
struct Struck {
    hit: Arc<IcebergHit>,
    damage: Arc<HitDamage>,
    hit_tick: i32,
}

impl Steamer {
    /// The steamer's first draw on a seed.
    fn schedule(&self, seed_value: i64) -> Struck {
        let mut stream = SeedStreams::derive(seed_value, "sink");
        let bands = self.sinking.hit.as_ref().expect("her bands");
        let hit = Arc::new(IcebergHit::draw(bands, &mut stream));
        let damage = HitMapper::map(&hit, &self.structure, bands, &mut stream);
        let hit_tick = Ticks::from_seconds(self.sinking.starts_at + hit.moment);
        Struck {
            hit,
            damage,
            hit_tick,
        }
    }

    fn mapped(&self, hit: IcebergHit) -> Arc<HitDamage> {
        HitMapper::map(
            &Arc::new(hit),
            &self.structure,
            self.sinking.hit.as_ref().expect("her bands"),
            &mut SeedStreams::derive(1, "sink"),
        )
    }
}

/// A hit given by hand on the steamer's side from one x to another along her, a depth under
/// her waterline at both ends — or depth_end at its forward end — 50 mm wide, biting inboard.
fn hit_at(
    side: i32,
    from: f64,
    to: f64,
    depth: f64,
    bite: f64,
    depth_end: Option<f64>,
) -> IcebergHit {
    IcebergHit {
        side,
        start_x: from,
        length: to - from,
        depth_start: depth,
        depth_end: depth_end.unwrap_or(depth),
        width: 0.05,
        bite,
        ..Default::default()
    }
}

fn hit(side: i32, from: f64, to: f64, depth: f64, bite: f64) -> IcebergHit {
    hit_at(side, from, to, depth, bite, None)
}

/// The cells a damage's gash opens, in her cells' order.
fn opened(damage: &HitDamage) -> Vec<String> {
    damage
        .openings
        .iter()
        .map(|opening| opening.joins[0].clone())
        .collect()
}

fn text(value: f64) -> String {
    SimText::round_trip(value)
}

/// Everything the hit and its damage hold — a first draw's — as one line.
fn told(hit: &IcebergHit, damage: &HitDamage, hit_tick: i32) -> String {
    let mut told = vec![
        hit_tick.to_string(),
        text(hit.moment),
        hit.side.to_string(),
        text(hit.start_x),
        text(hit.length),
        text(hit.depth_start),
        text(hit.depth_end),
        text(hit.width),
        text(hit.bite),
        text(damage.from_x),
        text(damage.to_x),
    ];
    for point in &damage.trace {
        told.push(format!(
            "{},{},{}",
            text(point.x),
            text(point.y),
            text(point.z)
        ));
    }

    told.push(format!("[{}]", damage.weakened.join(",")));
    told.push(format!("[{}]", damage.jammed.join(",")));
    told.push(format!("[{}]", damage.left_open.join(",")));
    for opening in &damage.openings {
        told.push(format!(
            "{} {},{},{} {},{},{} {}",
            opening.name,
            text(opening.centre.x),
            text(opening.centre.y),
            text(opening.centre.z),
            text(opening.size.x),
            text(opening.size.y),
            text(opening.size.z),
            text(opening.area)
        ));
    }

    told.join(" ")
}

fn told_struck(struck: &Struck) -> String {
    told(&struck.hit, &struck.damage, struck.hit_tick)
}

/// Everything a match's schedule holds of its hit and its damage, as one line.
fn told_schedule(schedule: &SinkSchedule) -> String {
    told(
        &schedule.hit().expect("a hit"),
        &schedule.damage().expect("its damage"),
        schedule.hit_tick(),
    )
}

fn sign(value: f64) -> i32 {
    SimMath::sign(value) as i32
}

#[test]
fn hit_is_pure_in_ship_scenario_and_seed() {
    let steamer = steamer();
    let mut seen = IndexSet::new();
    for seed_value in [1, 2, 3, SEED] {
        let first = told_struck(&steamer.schedule(seed_value));
        assert_eq!(
            told_struck(&steamer.schedule(seed_value)),
            first,
            "seed {seed_value} again"
        );
        seen.insert(first);
    }

    assert_eq!(seen.len(), 4, "every seed strikes her somewhere of its own");
    for seed_value in [2, SEED] {
        let config = Arc::new(data::config(
            8,
            Some(steamer.sinking.clone()),
            seed_value,
            Some(steamer.layout.clone()),
        ));
        let mut sim = MatchSim::create(&config);
        let again = Arc::new(data::config(
            8,
            Some(steamer.sinking.clone()),
            seed_value,
            Some(steamer.layout.clone()),
        ));
        let played = told_schedule(&sim.schedule);
        assert_eq!(
            told_schedule(&MatchSim::create(&again).schedule),
            played,
            "seed {seed_value}'s match"
        );

        // Restoring takes the hit as it was; continuing from a snapshot strikes it alike.
        let struck = sim.schedule.hit().expect("a hit");
        let snapshot = sim.snapshot();
        sim.restore(&snapshot);
        assert!(
            Arc::ptr_eq(&sim.schedule.hit().expect("a hit"), &struck),
            "seed {seed_value}: restoring draws nothing"
        );
        let snapshot = sim.snapshot();
        let continued = MatchSim::from_snapshot(&snapshot, &config);
        assert!(
            Arc::ptr_eq(&continued.schedule, &sim.schedule),
            "seed {seed_value} continued, unbaked"
        );
    }

    // Without a hit in the scenario, or a ship to strike, nothing is struck.
    let layout = &steamer.layout;
    let unstruck = data::fixture_scenario("steamer");
    for schedule in [
        SinkSchedule::new(
            Arc::new(unstruck),
            layout.freeboard,
            Some(SeedStreams::derive(SEED, "sink")),
            layout.structure.clone(),
            None,
            None,
            Some(data::root()),
        ),
        SinkSchedule::new(
            Arc::new(data::scenario("steamer_open_sea")),
            layout.freeboard,
            Some(SeedStreams::derive(SEED, "sink")),
            None,
            None,
            None,
            Some(data::root()),
        ),
    ] {
        assert!(schedule.hit().is_none());
        assert!(schedule.damage().is_none());
        assert_eq!(schedule.hit_tick(), -1);
    }
}

#[test]
fn hit_stays_inside_its_bands() {
    let steamer = steamer();
    let bands = steamer.sinking.hit.as_ref().expect("her bands");
    let structure = &steamer.structure;
    let zone = Rect2::new(
        Vec2::new(structure.hit_zone_x.x, structure.hit_zone_y.x),
        Vec2::new(
            structure.hit_zone_x.y - structure.hit_zone_x.x,
            structure.hit_zone_y.y - structure.hit_zone_y.x,
        ),
    );
    let starts_at = steamer.sinking.starts_at;

    // Every stray, one line each: 200 seeds would be thousands of asserts.
    let mut strays = Vec::new();
    for seed_value in 1..SPREAD_SEEDS + 1 {
        let schedule = steamer.schedule(seed_value);
        let hit = &schedule.hit;
        let damage = &schedule.damage;
        let what = [
            "moment",
            "start",
            "length",
            "depth at its start",
            "depth at its end",
            "width",
            "bite",
        ];
        let values = [
            hit.moment,
            hit.start_x,
            hit.length,
            hit.depth_start,
            hit.depth_end,
            hit.width,
            hit.bite,
        ];
        let drawn_from = [
            bands.moment,
            bands.start_x,
            bands.length,
            bands.depth,
            bands.depth,
            bands.width,
            bands.bite,
        ];
        for index in 0..what.len() {
            let value = values[index];
            let band = drawn_from[index];
            if value < band.x * (1.0 - EPSILON) || value > band.y {
                strays.push(format!(
                    "seed {seed_value}: {} {value} outside {band}",
                    what[index]
                ));
            }
        }

        if hit.side != 1 && hit.side != -1 {
            strays.push(format!("seed {seed_value}: side {}", hit.side));
        }

        if schedule.hit_tick != Ticks::from_seconds(starts_at + hit.moment) {
            strays.push(format!(
                "seed {seed_value}: struck at tick {}",
                schedule.hit_tick
            ));
        }

        for point in &damage.trace {
            if !zone.grow(EPSILON).has_point(Vec2::new(point.x, point.y)) {
                strays.push(format!(
                    "seed {seed_value}: the gash runs out of her hit zone"
                ));
            }

            if sign(point.z) != hit.side {
                strays.push(format!(
                    "seed {seed_value}: the gash runs on her other side"
                ));
            }
        }

        for opening in &damage.openings {
            let most = hit.width * (opening.size.x + EPSILON) * bands.unevenness.y;
            if !zone.has_point(Vec2::new(opening.centre.x, opening.centre.y)) {
                strays.push(format!(
                    "seed {seed_value}: {} out of her hit zone",
                    opening.name
                ));
            }

            if opening.area <= 0.0 || opening.area > most {
                strays.push(format!(
                    "seed {seed_value}: {} more than its share",
                    opening.name
                ));
            }

            let into = &opening.joins[1];
            if opening.kind != OpeningKind::Gash || *into == opening.joins[0] {
                strays.push(format!("seed {seed_value}: {} is no gash", opening.name));
            } else if into != ShipOpening::SEA && structure.cell_named(into) == -1 {
                strays.push(format!(
                    "seed {seed_value}: {} opens into nothing",
                    opening.name
                ));
            }
        }
    }

    assert!(strays.is_empty(), "{strays:#?}");
}

#[test]
fn both_sides_and_both_ends_are_drawn() {
    let steamer = steamer();
    let mut starboard = 0;
    let mut port = 0;
    let mut opened_cells = IndexSet::new();
    for seed_value in 1..SPREAD_SEEDS + 1 {
        let schedule = steamer.schedule(seed_value);
        if schedule.hit.side == 1 {
            starboard += 1;
        } else {
            port += 1;
        }

        for cell in opened(&schedule.damage) {
            opened_cells.insert(cell);
        }
    }

    // Even odds on 200 seeds: each side well within 70…130.
    assert!((70..=130).contains(&starboard), "starboard {starboard}");
    assert!((70..=130).contains(&port), "port {port}");
    for end in ["aft_peak", "forepeak"] {
        assert!(opened_cells.contains(end), "a gash reaches {end}");
    }
}

#[test]
fn gash_opens_only_the_cells_it_crosses() {
    let steamer = steamer();
    let structure = &steamer.structure;

    // Along the starboard side void of the hold, shallow enough in: the void alone.
    assert_eq!(
        opened(&steamer.mapped(hit(1, 6.0, 10.0, 0.3, 0.3))),
        ["hold_wing_s"]
    );

    // The port side is the port side's.
    assert_eq!(
        opened(&steamer.mapped(hit(-1, 6.0, 10.0, 0.3, 0.3))),
        ["hold_wing_p"]
    );

    // Aft, under the cabins' floor: the bilge's starboard half, never the cabins over it nor
    // the half across the centre girder.
    assert_eq!(
        opened(&steamer.mapped(hit(1, -10.0, -5.0, 1.0, 1.0))),
        ["aft_bilge_s"]
    );
    assert_eq!(
        opened(&steamer.mapped(hit(-1, -10.0, -5.0, 1.0, 1.0))),
        ["aft_bilge_p"]
    );

    // Across the engine room's after bulkhead: the bilge aft of it, and the stokehold forward
    // of it, its floor down on her tank top (#74).
    let across = steamer.mapped(hit(1, -6.0, -1.0, 1.0, 1.0));
    assert_eq!(opened(&across), ["aft_bilge_s", "engine_room"]);
    assert!(
        across.weakened.is_empty(),
        "both its ends stand clear of a wall"
    );

    // Ending just short of the hold's after bulkhead weakens it, and nothing else.
    let short_of = steamer.mapped(hit(1, -1.0, 3.5, 1.0, 1.0));
    assert_eq!(short_of.weakened, ["bulkhead_hold"]);
    for damage in [&across, &short_of] {
        let mut crossed = 0.0;
        for opening in &damage.openings {
            let cell = &structure.cells[structure.cell_named(&opening.joins[0]) as usize];
            let what = format!("{} within its cell", opening.name);
            let aft = opening.centre.x - (opening.size.x * 0.5);
            assert!(
                aft >= cell.low.x - EPSILON && aft <= cell.high.x,
                "{what}: {aft}"
            );
            let fore = opening.centre.x + (opening.size.x * 0.5);
            assert!(
                fore >= cell.low.x && fore <= cell.high.x + EPSILON,
                "{what}: {fore}"
            );
            assert!(
                opening.centre.y >= cell.low.y && opening.centre.y <= cell.high.y,
                "{what}: {}",
                opening.centre.y
            );
            crossed += opening.size.x;
        }

        assert!(
            (crossed - (damage.to_x - damage.from_x)).abs() <= EPSILON,
            "the gash's length: {crossed}"
        );
    }
}

#[test]
fn a_gash_along_her_middle_opens_the_stokehold_to_the_sea() {
    let steamer = steamer();

    // Along the engine room's run 1 m under her waterline: through her own shell into the
    // stokehold, a room people walk in, with no wing void between (#74).
    let middle = steamer.mapped(hit(1, -2.0, 3.0, 1.0, 0.3));
    assert_eq!(opened(&middle), ["engine_room"]);
    assert_eq!(
        middle.openings[0].joins[1],
        ShipOpening::SEA,
        "straight to the sea"
    );

    // Wholly under her tank top: the double bottom's starboard half alone.
    let low = steamer.mapped(hit(1, -2.0, 3.0, 1.6, 1.5));
    assert_eq!(opened(&low), ["engine_bilge_s"]);
}

#[test]
fn shallow_bite_opens_the_wing_not_the_lower_hold() {
    let steamer = steamer();

    // Low along her hold the wing is a wedge between her shell and the hold's wall, too narrow
    // for a body under its passage (#148): a bite no deeper than it opens the wing alone, and
    // nowhere anyone can be; a deeper one holes the lower hold behind it too.
    let shallow = steamer.mapped(hit(1, 6.0, 10.0, 0.3, 0.3));
    assert_eq!(opened(&shallow), ["hold_wing_s"]);
    assert!(
        !steamer.layout.opens_place(&shallow.openings[0]),
        "under the wing's passage"
    );
    let deep = steamer.mapped(hit(1, 6.0, 10.0, 0.3, 1.5));
    assert_eq!(
        opened(&deep),
        ["hold_bilge", "hold_wing_s"],
        "through the wing"
    );

    // The lower hold's hole is in the wing's inner wall: it opens into the wing, not the sea.
    assert_eq!(
        deep.openings[0].joins[1], "hold_wing_s",
        "the lower hold holed into the wing"
    );
    assert_eq!(
        deep.openings[1].joins[1],
        ShipOpening::SEA,
        "the wing holed to the sea"
    );
    assert!(
        steamer.layout.opens_place(&deep.openings[0]),
        "the lower hold is a place"
    );
}

#[test]
fn a_gash_along_each_old_void_opens_a_place_people_can_be() {
    let steamer = steamer();

    // Every cell of hers that was a void is a place a body can be (#148): a gash along each,
    // where gashes run, opens a room in it — over its floor — for someone there to see the sea
    // come in. The wing's passage stands under her main deck, high in it.
    let gashes = [
        ("aft_peak", hit(1, -17.0, -14.0, 1.6, 0.5)),
        ("aft_bilge_p", hit(-1, -11.0, -6.0, 1.2, 0.5)),
        ("aft_bilge_s", hit(1, -11.0, -6.0, 1.7, 0.5)),
        ("engine_bilge_p", hit(-1, -2.0, 3.0, 1.7, 0.5)),
        ("engine_bilge_s", hit(1, -2.0, 3.0, 1.6, 1.5)),
        ("hold_bilge", hit(-1, 6.0, 12.0, 1.5, 1.5)),
        ("hold_wing_p", hit(-1, 4.5, 6.5, -2.8, 0.3)),
        ("hold_wing_s", hit(1, 4.5, 6.5, -2.8, 0.3)),
        ("forepeak", hit(1, 15.5, 18.5, 0.9, 0.5)),
    ];
    for (cell, gash) in gashes {
        let damage = steamer.mapped(gash);
        let into = damage
            .openings
            .iter()
            .rfind(|opening| opening.joins[0] == cell);
        let into = into.unwrap_or_else(|| panic!("the gash opens the {cell}"));
        assert!(
            steamer.layout.opens_place(into),
            "into a place people can be in the {cell}"
        );
    }
}

/// A cell the gash runs through for less than the bands' least run is not holed.
#[test]
fn a_sliver_of_a_run_opens_nothing() {
    let steamer = steamer();
    let bands = steamer.sinking.hit.as_ref().expect("her bands");
    assert!(bands.least_run > 0.0, "the bands keep slivers out");

    // Into the stokehold for 5 cm past the hold's after bulkhead.
    let sliver = steamer.mapped(hit(1, 4.0 - 0.05, 10.0, 1.0, 1.0));
    assert!(
        !opened(&sliver).iter().any(|cell| cell == "engine_room"),
        "5 cm into a cell holes nothing"
    );
    let run = steamer.mapped(hit(1, 4.0 - 0.5, 10.0, 1.0, 1.0));
    assert!(
        opened(&run).iter().any(|cell| cell == "engine_room"),
        "half a metre does"
    );
}

#[test]
fn hit_above_the_waterline_opens_nothing_below_it() {
    let steamer = steamer();
    let waterline = steamer.structure.waterline_y;
    let above = steamer.mapped(hit_at(1, -12.0, 12.0, -0.5, 2.0, Some(-0.3)));
    assert!(!above.openings.is_empty(), "it opens what it crosses");
    for opening in &above.openings {
        let lowest = opening.centre.y - (opening.size.y * 0.5);
        assert!(
            lowest > waterline,
            "{} stands over the sea: {lowest}",
            opening.name
        );
    }
}

#[test]
fn jam_and_open_chances_match_their_rates() {
    let steamer = steamer();
    let structure = &steamer.structure;
    let mut jammed: IndexMap<String, i32> = IndexMap::new();
    let mut left_open: IndexMap<String, i32> = IndexMap::new();
    for seed_value in 1..RATE_SEEDS + 1 {
        let damage = steamer.schedule(seed_value).damage;
        for door in &damage.jammed {
            *jammed.entry(door.clone()).or_insert(0) += 1;
        }

        for opening in &damage.left_open {
            *left_open.entry(opening.clone()).or_insert(0) += 1;
        }
    }

    // Each door on its own; the portholes together, as one binomial's mean and variance.
    let rate_seeds = RATE_SEEDS as f64;
    let mut doors = 0;
    let mut ports = 0;
    let mut ports_open = 0;
    let mut mean = 0.0;
    let mut variance = 0.0;
    for opening in &structure.openings {
        let chance = opening.flip_chance;
        if opening.shuts_at_hit {
            doors += 1;
            let count = jammed.get(&opening.name).copied().unwrap_or(0);
            let spread = rate_seeds * chance * (1.0 - chance);
            assert_binomial(
                count,
                rate_seeds * chance,
                spread,
                &format!("{} jammed", opening.name),
            );
        } else if opening.starts == OpeningStart::Shut && chance > 0.0 {
            ports += 1;
            ports_open += left_open.get(&opening.name).copied().unwrap_or(0);
            mean += rate_seeds * chance;
            variance += rate_seeds * chance * (1.0 - chance);
        } else {
            assert!(
                !left_open.contains_key(&opening.name),
                "{} has no chance to flip",
                opening.name
            );
        }
    }

    assert!(doors > 0, "watertight doors are drawn");
    assert!(ports > 0, "portholes are drawn");
    assert_binomial(ports_open, mean, variance, "portholes left open");
}

fn assert_binomial(count: i32, mean: f64, variance: f64, what: &str) {
    let band = DEVIATIONS * variance.sqrt();
    let count = f64::from(count);
    assert!(
        count >= mean - band && count <= mean + band,
        "{what}: {count}, expected {}",
        SimText::fixed(mean, 1)
    );
}

#[test]
fn a_hit_is_drawn_as_the_godot_game_draws_it() {
    let steamer = steamer();
    let bands = steamer.sinking.hit.as_ref().expect("her bands");
    let golden = std::fs::read_to_string(
        crate::common::manifest_dir().join("tests/golden/ship_structure.txt"),
    )
    .expect("the ship_structure golden");
    let number = |text: &str| -> f64 { text.parse().expect("a number") };
    let mut hits = 0;
    let mut scales = 0;
    let mut seas = 0;
    for line in golden.lines() {
        let told: Vec<&str> = line.split(' ').collect();
        if told[0] == "hit" {
            hits += 1;
            let seed_value: i64 = told[1].parse().expect("a seed");
            let hit = IcebergHit::draw(bands, &mut SeedStreams::derive(seed_value, "sink"));
            assert_eq!(hit.side, told[3].parse::<i32>().expect("a side"), "{line}");

            // The bands are 32-bit in Godot and here (DataReader), and so is what its
            // randf_range gives back: Godot's draws, to the last bit.
            let drawn = [
                hit.moment,
                hit.start_x,
                hit.length,
                hit.depth_start,
                hit.depth_end,
                hit.width,
                hit.bite,
            ];
            let at = [2, 4, 5, 6, 7, 8, 9];
            for index in 0..drawn.len() {
                let expected = number(told[at[index]]);

                // Her width is worked out in doubles and written at full precision; the others
                // are 32-bit floats, written as their short text.
                let expected = if index == 5 {
                    expected
                } else {
                    SimMath::round_to_single(expected)
                };
                assert_eq!(
                    drawn[index].to_bits(),
                    expected.to_bits(),
                    "{line} value {index}: {} not {expected}",
                    drawn[index]
                );
            }

            assert_eq!(hit.end_x(), hit.start_x + hit.length);
            assert_eq!(hit.depth_at(hit.start_x), hit.depth_start);
            assert!((hit.depth_at(hit.end_x()) - hit.depth_end).abs() <= 1e-12);
            assert_eq!(
                hit.side_name(),
                if hit.side == 1 { "starboard" } else { "port" }
            );
        } else if told[0] == "sea" {
            // `sea problems N cargo P open_well Q`: the data's sea, read as Godot read it.
            seas += 1;
            let sea = SeaPhysics::load_default(&flooding::root()).expect("the sea's data");
            assert_eq!(
                sea.problems().len().to_string(),
                told[2],
                "{line}: {:?}",
                sea.problems()
            );
            assert_eq!(sea.permeability(CellKind::Cargo), number(told[4]), "{line}");
            assert_eq!(
                sea.permeability(CellKind::OpenWell),
                number(told[6]),
                "{line}"
            );
        } else if told[0] == "log_even" {
            scales += 1;
            let bits: i64 = told[1].parse().expect("bits");
            let expected = number(told[2]);
            let scaled =
                IcebergHit::log_even(Vec2::new(f64::from(0.005f32), f64::from(0.1f32)), bits);
            assert!(
                (scaled - expected).abs() <= expected * 1e-7,
                "{line}: the band's ends are 32-bit floats, which the script wrote as their \
                 short text: {scaled}"
            );
        }
    }

    assert_eq!(hits, 4);
    assert_eq!(scales, 5);
    assert_eq!(seas, 1);
}

#[test]
fn the_transcript_tells_the_hit_first() {
    let steamer = steamer();
    let schedule = data::config(
        8,
        Some(steamer.sinking.clone()),
        SEED,
        Some(steamer.layout.clone()),
    )
    .schedule();
    let mut told = MatchTranscript::new();
    told.add(&[SimEvent::seat_out(Ticks::RATE, 3, 8, Cause::Cold, -1, -1)]);
    told.hit(&schedule);
    let text = told.text();
    let lines: Vec<&str> = text.split('\n').collect();
    let hit = schedule.hit().expect("a hit");
    let expected = format!(
        "hit {} · {} · x ",
        MatchTranscript::clock(schedule.hit_tick()),
        hit.side_name()
    );
    assert!(
        lines[0].starts_with(&expected),
        "the hit first, whenever it is told: {}",
        lines[0]
    );
    let area = SimText::fixed(schedule.damage().expect("its damage").area(), 3);
    assert!(lines[0].ends_with(&format!("{area} m²")), "{}", lines[0]);
    let choice = schedule.choice().expect("its choice");
    assert!(
        lines[1].starts_with(&format!(
            "must {} thrown · {} bakes · ",
            choice.thrown, choice.bakes
        )),
        "then the rule: {}",
        lines[1]
    );
    assert!(lines[2].starts_with("00:01.0 seat 3 out"), "{}", lines[2]);
    let mut unstruck = MatchTranscript::new();
    unstruck.hit(&Arc::new(SinkSchedule::new(
        Arc::new(steamer.sinking.clone()),
        steamer.layout.freeboard,
        Some(SeedStreams::derive(1, "sink")),
        None,
        None,
        None,
        Some(data::root()),
    )));
    assert_eq!(unstruck.text(), "\n", "a match without a hit tells none");
}
