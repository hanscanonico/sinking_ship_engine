//! SinkBakeGoldenTests: HitMapper, MustSink, SinkBake with BakePiece and HullBreak, and
//! SinkTimeline, held to what the Godot game chooses and bakes (`golden/sink_bake.txt`, moved
//! from SinkBakeGoldens by `tools/cs_goldens.py`, printed by tools/godot_goldens/sink_bake.gd):
//! every ship and scenario under data/sinking at seed 1701, and the steamer's at 7 and 4242.
//!
//! The rule is run as a match runs it, and its hit, the walls it weakens, the doors that jam and
//! each gash's area are Godot's to the last bit, each gash's centre, size and trace once cast to
//! 32-bit floats. That damage, so cast, is baked again on the ship as Godot steps her: every
//! step's second and her water go into a running SHA-256 held to Godot's every 200 steps, and
//! how she ends, her events, every number the timeline keeps and the timeline read between its
//! states are Godot's to the last bit — until her hull parts, from where she is held to her
//! outcome (PARTED_SHARE). A funnel's fall's way (ALONG_WITHIN) and the second a cell's lamps
//! short (SHORT_WITHIN) are not Godot's bits.
//!
//! The bake the rule itself kept, on gashes where the sim works them out, must still be
//! Godot's hit to the last bit, every gash within LOADED_GASH, and come to the same end, gone
//! within GONE_SHARE of Godot's second and its samples within LOADED_LEVEL before anything
//! else gives way in her than in Godot's.
//!
//! C# runs the Titanics in its Slow category; here every run is a test of its own.

mod common;

use indexmap::IndexMap;
use std::sync::Arc;

use common::golden_text::{self, number, numbers, same, words};
use common::{flooding, sha256};
use sim::shared::Shared;
use sim::sinking::must_sink::{Choice, MustSink};
use sim::sinking::sink_timeline::{Event, EventKind, SinkTimeline};
use sim::sinking::{HitDamage, HullBreak, SinkBake, SinkStepper};
use sim::{SeedStreams, SimMath, Vec3};

/// The way a funnel falls may differ by this, each component.
const ALONG_WITHIN: f64 = 2e-6;

/// The seconds a cell's lamps may short sooner or later by.
const SHORT_WITHIN: f64 = 1e-4;

/// The share of the second Godot's ship is gone that a ship that parted may be gone by.
const PARTED_SHARE: f64 = 0.05;

/// The share of the second Godot's ship is gone that the bake the rule kept may be gone by.
const GONE_SHARE: f64 = 5e-3;

/// How far, in metres, the sea and a cell's head may stand from Godot's at a sample of the
/// timeline the rule kept, before anything has given way in her that had not in Godot's.
const LOADED_LEVEL: f64 = 0.2;

/// How far, in metres, a gash's centre or size may stand from Godot's in the damage the rule
/// kept.
const LOADED_GASH: f64 = 1e-5;

/// The words of a told line: its kind, its run, the event's kind, name and piece, and six
/// numbers.
const TOLD_WORDS: usize = 11;

/// The kinds of event that tell one sinking from another.
const TOLD_KINDS: [EventKind; 12] = [
    EventKind::Gone,
    EventKind::Plunging,
    EventKind::Lurched,
    EventKind::BoatsUseless,
    EventKind::GaveWay,
    EventKind::FunnelFalling,
    EventKind::PowerLost,
    EventKind::LightsOut,
    EventKind::HullStressed,
    EventKind::Grounded,
    EventKind::Hinging,
    EventKind::Parted,
];

macro_rules! runs {
    ($($exact:ident, $loaded:ident, $run:literal;)*) => {
        $(
            #[test]
            fn $exact() {
                the_rule_chooses_godots_hit_and_bakes_it_to_the_last_bit($run);
            }

            #[test]
            fn $loaded() {
                the_bake_the_rule_keeps_is_godots_hit_to_the_same_end($run);
            }
        )*

        #[test]
        fn every_run_of_the_golden_is_a_test() {
            let ours: Vec<&str> = vec![$($run),*];
            let given: Vec<String> = golden_text::lines("sink_bake")
                .iter()
                .filter(|line| line.starts_with("choice "))
                .map(|line| words(line)[1].to_string())
                .collect();
            assert_eq!(ours, given);
        }
    };
}

runs! {
    barque_coast_1701_to_the_last_bit, barque_coast_1701_to_the_same_end, "barque_coast:1701";
    barque_open_sea_1701_to_the_last_bit, barque_open_sea_1701_to_the_same_end, "barque_open_sea:1701";
    ferry_coast_1701_to_the_last_bit, ferry_coast_1701_to_the_same_end, "ferry_coast:1701";
    ferry_open_sea_1701_to_the_last_bit, ferry_open_sea_1701_to_the_same_end, "ferry_open_sea:1701";
    freighter_coast_1701_to_the_last_bit, freighter_coast_1701_to_the_same_end, "freighter_coast:1701";
    freighter_open_sea_1701_to_the_last_bit, freighter_open_sea_1701_to_the_same_end, "freighter_open_sea:1701";
    steamer_coast_1701_to_the_last_bit, steamer_coast_1701_to_the_same_end, "steamer_coast:1701";
    steamer_coast_7_to_the_last_bit, steamer_coast_7_to_the_same_end, "steamer_coast:7";
    steamer_coast_4242_to_the_last_bit, steamer_coast_4242_to_the_same_end, "steamer_coast:4242";
    steamer_open_sea_1701_to_the_last_bit, steamer_open_sea_1701_to_the_same_end, "steamer_open_sea:1701";
    steamer_open_sea_7_to_the_last_bit, steamer_open_sea_7_to_the_same_end, "steamer_open_sea:7";
    steamer_open_sea_4242_to_the_last_bit, steamer_open_sea_4242_to_the_same_end, "steamer_open_sea:4242";
    trawler_coast_1701_to_the_last_bit, trawler_coast_1701_to_the_same_end, "trawler_coast:1701";
    trawler_open_sea_1701_to_the_last_bit, trawler_open_sea_1701_to_the_same_end, "trawler_open_sea:1701";
    tug_coast_1701_to_the_last_bit, tug_coast_1701_to_the_same_end, "tug_coast:1701";
    tug_open_sea_1701_to_the_last_bit, tug_open_sea_1701_to_the_same_end, "tug_open_sea:1701";
    small_titanic_open_sea_1701_to_the_last_bit, small_titanic_open_sea_1701_to_the_same_end, "small_titanic_open_sea:1701";
    titanic_open_sea_1701_to_the_last_bit, titanic_open_sea_1701_to_the_same_end, "titanic_open_sea:1701";
}

fn choose(golden: &Golden) -> Arc<Choice> {
    let sea = Arc::new(flooding::sea());
    let scenario = Arc::new(common::sinking::scenario(&golden.scenario));
    let structure = Arc::new(flooding::structure(&golden.ship));
    MustSink::choose(
        &structure,
        &scenario,
        &SeedStreams::derive(golden.seed, "sink"),
        &sea,
    )
}

fn the_rule_chooses_godots_hit_and_bakes_it_to_the_last_bit(run: &str) {
    let mut golden = Golden::new(run);
    let sea = Arc::new(flooding::sea());
    let structure = Arc::new(flooding::structure(&golden.ship));
    let choice = choose(&golden);
    golden.holds_choice(&choice, true);

    // Baked again as the rule baked it, on the bits Godot steps.
    let damage = damage_as_godot_holds(choice.damage.as_ref().expect("its damage"));
    let stepper = SinkStepper::new(
        Arc::new(flooding::structure_as_godot_steps(&golden.ship)),
        Arc::clone(&damage),
        Arc::clone(&sea),
    );
    let mut bake = SinkBake::new(
        Shared::new(stepper),
        Arc::clone(&sea),
        golden.cap,
        HullBreak::of(&structure, &damage, &sea),
    );
    bake.run(SinkBake::EVERY_STEP);
    let timeline = bake.timeline();
    golden.holds_marks(&bake);
    if golden.broke == -1 {
        golden.holds_outcome(&bake, &timeline);
        golden.holds_events(&timeline);
        golden.holds_timeline(&timeline);
    } else {
        golden.holds_parting(&timeline);
    }
}

fn the_bake_the_rule_keeps_is_godots_hit_to_the_same_end(run: &str) {
    let mut golden = Golden::new(run);
    let choice = choose(&golden);
    golden.holds_choice(&choice, false);
    assert!(
        golden.gash_off < LOADED_GASH,
        "{run}: where her gashes lie, {}",
        golden.gash_off
    );
    assert_eq!(golden.area_off, 0.0, "{run}: her gashes' areas");
    let timeline = choice.timeline.as_ref().expect("its timeline");
    assert_eq!(timeline.end as i32, golden.end, "{run}: how she ends");
    let same_told = golden.tells_apart(timeline);
    if golden.gone_at >= 0.0 {
        assert!(timeline.gone_at >= 0.0, "{run}: she goes, as Godot's does");
        let gone_off = (timeline.gone_at - golden.gone_at).abs() / golden.gone_at;
        assert!(
            gone_off < GONE_SHARE,
            "{run}: gone when Godot's is, off by {gone_off}"
        );
    } else {
        assert_eq!(
            timeline.gone_at, -1.0,
            "{run}: she never goes, as Godot's does not"
        );
    }

    let worst = golden.samples_off(timeline, same_told);
    assert!(
        worst < LOADED_LEVEL,
        "{run}: her samples before anything else gives way, off by {worst}"
    );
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

struct Golden {
    run: String,
    scenario: String,
    ship: String,
    seed: i64,
    end: i32,
    steps: i32,
    broke: i32,
    cap: f64,
    gone_at: f64,
    gash_off: f64,
    area_off: f64,
    lines: IndexMap<String, Vec<Vec<String>>>,
}

impl Golden {
    fn new(run: &str) -> Self {
        let (scenario, seed) = run.split_once(':').expect("a run");
        let ship = scenario
            .strip_suffix("_coast")
            .or_else(|| scenario.strip_suffix("_open_sea"))
            .expect("a ship's scenario");
        let mut lines: IndexMap<String, Vec<Vec<String>>> = IndexMap::new();
        for line in golden_text::lines("sink_bake") {
            let mut said: Vec<String> = words(&line).iter().map(|word| word.to_string()).collect();
            if said[1] != run {
                continue;
            }

            if said[0] == "told" && said.len() > TOLD_WORDS {
                // A name of several words ("piece 1"): one word again, the rest as they stand.
                let extra = said.len() - TOLD_WORDS;
                let name = said[3..4 + extra].join(" ");
                let mut joined: Vec<String> = said[..3].to_vec();
                joined.push(name);
                joined.extend(said[4 + extra..].iter().cloned());
                said = joined;
            }

            lines.entry(said[0].clone()).or_default().push(said);
        }

        let mut golden = Golden {
            run: run.to_string(),
            scenario: scenario.to_string(),
            ship: ship.to_string(),
            seed: seed.parse().expect("a seed"),
            end: 0,
            steps: 0,
            broke: 0,
            cap: 0.0,
            gone_at: 0.0,
            gash_off: 0.0,
            area_off: 0.0,
            lines,
        };
        let outcome = golden.one("outcome");
        golden.end = whole(&outcome[2]);
        golden.steps = whole(&outcome[3]);
        golden.broke = whole(&outcome[8]);
        golden.cap = number(&outcome[9]);
        golden.gone_at = number(&outcome[10]);
        golden
    }

    fn holds_choice(&mut self, choice: &Choice, exact: bool) {
        let run = self.run.clone();
        let chosen = self.one("choice");
        assert_eq!(choice.draws, whole(&chosen[2]), "{run}: hits drawn");
        assert_eq!(choice.thrown, whole(&chosen[3]), "{run}: hits thrown out");
        assert_eq!(choice.bakes, whole(&chosen[4]), "{run}: bakes");
        assert_eq!(choice.rung, whole(&chosen[5]), "{run}: the fallback's rung");
        assert_eq!(
            i32::from(choice.sure),
            whole(&chosen[6]),
            "{run}: her sure hit"
        );
        let origin = &choice.timeline.as_ref().expect("its timeline").origin;
        assert_eq!(origin.len(), chosen.len() - 7, "{run}: the origin's length");
        for (index, &bits) in origin.iter().enumerate() {
            let given: i64 = chosen[7 + index].parse().expect("a whole number");
            assert_eq!(bits, given, "{run}: origin [{index}]");
        }

        let hit = choice.hit.as_ref().expect("its hit");
        let struck = self.one("hit");
        assert_eq!(hit.side, whole(&struck[2]), "{run}: her side");
        let drawn = [
            hit.moment,
            hit.start_x,
            hit.length,
            hit.depth_start,
            hit.depth_end,
            hit.width,
            hit.bite,
        ];
        let damage = choice.damage.as_ref().expect("its damage");
        let done = self.one("damage");
        let did = [
            damage.from_x,
            damage.to_x,
            damage.weakened_to,
            damage.wave_height,
            damage.sea_depth,
        ];
        same_all(
            &drawn,
            &numbers(&refs(&struck), 3, 7),
            &format!("{run}: the hit"),
        );
        same_all(
            &did,
            &numbers(&refs(&done), 2, 5),
            &format!("{run}: the damage"),
        );
        assert_eq!(
            names(&damage.weakened),
            done[7],
            "{run}: the walls weakened"
        );
        assert_eq!(names(&damage.jammed), done[8], "{run}: the doors jammed");
        assert_eq!(
            names(&damage.left_open),
            done[9],
            "{run}: the openings left open"
        );
        let gashes = self.many("gash");
        assert_eq!(
            damage.openings.len(),
            gashes.len(),
            "{run}: the cells gashed"
        );
        for (gash, given) in damage.openings.iter().zip(&gashes) {
            let what = format!("{run}: {}", given[2]);
            assert_eq!(gash.name, given[2], "{what}");
            assert_eq!(gash.joins.join(","), given[3], "{what}");
            assert_eq!(
                gash.kind,
                sim::sinking::ship_opening::OpeningKind::Gash,
                "{what}"
            );
            let placed = numbers(&refs(given), 4, 7);
            let own = [
                gash.centre.x,
                gash.centre.y,
                gash.centre.z,
                gash.size.x,
                gash.size.y,
                gash.size.z,
            ];
            for at in 0..6 {
                if exact {
                    // Godot keeps a gash's centre and size as 32-bit floats; the sim as it works them out.
                    same(
                        f64::from(own[at] as f32),
                        placed[at],
                        &format!("{what} [{at}]"),
                    );
                } else {
                    self.gash_off = SimMath::max(self.gash_off, (own[at] - placed[at]).abs());
                }
            }

            if exact {
                same(gash.area, placed[6], &format!("{what}: its area"));
            } else {
                self.area_off =
                    SimMath::max(self.area_off, (gash.area - placed[6]).abs() / placed[6]);
            }
        }

        let traced = self.one("trace");
        if exact {
            assert_eq!(
                damage.trace.len() as i32,
                whole(&traced[2]),
                "{run}: the trace's points"
            );
            let mut trace = Vec::with_capacity(damage.trace.len() * 3);
            for point in &damage.trace {
                trace.push(f64::from(point.x as f32));
                trace.push(f64::from(point.y as f32));
                trace.push(f64::from(point.z as f32));
            }

            assert_eq!(sha(&trace), traced[3], "{run}: the trace");
        }
    }

    fn holds_marks(&self, bake: &SinkBake) {
        let run = &self.run;
        let times = bake.times();
        let marks: IndexMap<i32, String> = self
            .many("mark")
            .iter()
            .map(|mark| (whole(&mark[2]), mark[3].clone()))
            .collect();
        let mut digest: Vec<u8> = Vec::new();
        let mut held = 0;
        for state in 0..times.len() {
            if self.broke != -1 && state as i32 > self.broke {
                break;
            }

            let mut taken = digest.clone();
            taken.extend(bytes(&[times[state], bake.water_held[state]]));
            digest = sha256(&taken).to_vec();
            if let Some(expected) = marks.get(&(state as i32)) {
                assert_eq!(&hex(&digest), expected, "{run}: the bake at step {state}");
                held = state as i32;
            }
        }

        if self.broke == -1 {
            assert_eq!(
                times.len() as i32 - 1,
                self.steps,
                "{run}: the steps her bake takes"
            );
            assert_eq!(held, self.steps, "{run}: held to her last step");
        }
    }

    fn holds_outcome(&self, bake: &SinkBake, timeline: &SinkTimeline) {
        let run = &self.run;
        let outcome = self.one("outcome");
        assert_eq!(timeline.end as i32, self.end, "{run}: how she ends");
        assert_eq!(timeline.steps, self.steps, "{run}: steps");
        assert_eq!(timeline.states, whole(&outcome[4]), "{run}: states");
        assert_eq!(timeline.total(), whole(&outcome[5]), "{run}: states kept");
        assert_eq!(timeline.cells, whole(&outcome[6]), "{run}: cells");
        assert_eq!(
            timeline.passages.len() as i32,
            whole(&outcome[7]),
            "{run}: passages"
        );
        same_all(
            &[
                timeline.gone_at,
                timeline.rest,
                timeline.length(),
                timeline.bending,
                timeline.bending_x,
                bake.seconds(),
            ],
            &numbers(&refs(&outcome), 10, 6),
            &format!("{run}: the outcome"),
        );
        let sunk = self.one("sunk");
        let given = if sunk[2] == "-" {
            Vec::new()
        } else {
            numbers(&refs(&sunk), 2, sunk.len() - 2)
        };
        same_all(&timeline.sunk, &given, &format!("{run}: sunk"));
        assert_eq!(timeline.parents, vec![-1], "{run}: one piece");
        assert_eq!(timeline.leaves, vec![0], "{run}: one leaf");
        assert_eq!(
            timeline.leaf_cells,
            vec![timeline.cells],
            "{run}: its cells"
        );
    }

    fn holds_events(&self, timeline: &SinkTimeline) {
        let run = &self.run;
        let events = self.one("events");
        assert_eq!(
            timeline.events.len() as i32,
            whole(&events[2]),
            "{run}: events"
        );
        let mut kinds = vec![0; SinkTimeline::KIND_COUNT as usize];
        let mut said = Vec::new();
        let mut told: Vec<&Event> = Vec::new();
        let mut shorts: Vec<&Event> = Vec::new();
        for happened in &timeline.events {
            kinds[happened.kind as usize] += 1;
            if happened.kind == EventKind::Shorted {
                said.push(format!(
                    "{} {} {}",
                    happened.kind as i32, happened.name, happened.piece
                ));
                shorts.push(happened);
                continue;
            }

            said.push(format!(
                "{} {} {} {} {} {} {}",
                happened.kind as i32,
                happened.name,
                bits(happened.seconds),
                bits(happened.heel_deg),
                bits(happened.lasts),
                bits(happened.warned),
                happened.piece
            ));
            if TOLD_KINDS.contains(&happened.kind) {
                told.push(happened);
            }
        }

        let counted: Vec<String> = kinds.iter().map(|count| count.to_string()).collect();
        assert_eq!(counted.join(","), events[3], "{run}: events of each kind");
        assert_eq!(
            hex(&sha256(said.join("\n").as_bytes())),
            events[4],
            "{run}: every event"
        );
        let shorted = self.lines.get("short").cloned().unwrap_or_default();
        assert_eq!(
            shorts.len(),
            shorted.len(),
            "{run}: the cells whose lamps short"
        );
        for (short, given) in shorts.iter().zip(&shorted) {
            assert_eq!(short.name, given[2], "{run}: a short");
            let at = number(&given[3]);
            assert!(
                (short.seconds - at).abs() <= SHORT_WITHIN,
                "{run}: the second {}'s lamps short: {} against {at}",
                given[2],
                short.seconds
            );
        }

        let given = self.lines.get("told").cloned().unwrap_or_default();
        assert_eq!(
            told.len(),
            given.len(),
            "{run}: the events that tell her sinking apart"
        );
        for (happened, words) in told.iter().zip(&given) {
            let numbers = numbers(&refs(words), 5, 6);
            assert!(
                (happened.along.x - numbers[4]).abs() <= ALONG_WITHIN,
                "{run}: a fall's way"
            );
            assert!(
                (happened.along.y - numbers[5]).abs() <= ALONG_WITHIN,
                "{run}: a fall's way"
            );
        }
    }

    fn holds_timeline(&self, timeline: &SinkTimeline) {
        let run = &self.run;
        let kept = self.one("timeline");
        assert_eq!(timeline.count(), whole(&kept[2]), "{run}: states kept");
        let mut numbers = Vec::new();
        numbers.extend_from_slice(&timeline.times);
        numbers.extend_from_slice(&timeline.seas);
        numbers.extend_from_slice(&timeline.rotations);
        numbers.extend_from_slice(&timeline.heads);
        numbers.extend_from_slice(&timeline.pockets);
        numbers.extend(timeline.lits.iter().map(|&lit| f64::from(lit)));
        numbers.extend_from_slice(&timeline.flows);
        assert_eq!(
            sha(&numbers),
            kept[3],
            "{run}: every number the timeline keeps"
        );
        for sample in self.many("sample") {
            let seconds = number(&sample[2]);
            let read = Sampled::read(timeline, seconds);
            let given = Sampled::given(&sample);
            same_all(
                &read.poses,
                &given.poses,
                &format!("{run}: her pose at {seconds}"),
            );
            same_all(
                &read.heads,
                &given.heads,
                &format!("{run}: her heads at {seconds}"),
            );
        }

        // And what travels reads back as it was baked.
        let back =
            SinkTimeline::from_bytes(&timeline.to_bytes()).expect("her bytes are a timeline");
        assert_eq!(back.digest(), timeline.digest(), "{run}: the same digest");
        assert_eq!(back.heads, timeline.heads, "{run}: the same heads");
    }

    fn holds_parting(&self, timeline: &SinkTimeline) {
        let run = &self.run;
        let pieces = self.one("pieces");
        let bar = pieces.iter().position(|word| word == "|").expect("a bar");
        let spans = numbers(&refs(&pieces), 2, bar - 2);
        assert!(
            timeline.parents.len() > 1,
            "{run}: she parts, as Godot's does"
        );
        same(
            timeline.spans[0],
            spans[0],
            &format!("{run}: where her first piece starts"),
        );
        same(
            timeline.spans[1],
            spans[1],
            &format!("{run}: where she first parts"),
        );
        let second_bar = bar
            + 1
            + pieces[bar + 1..]
                .iter()
                .position(|word| word == "|")
                .expect("a bar");
        let third_bar = second_bar
            + 1
            + pieces[second_bar + 1..]
                .iter()
                .position(|word| word == "|")
                .expect("a bar");
        let born = numbers(&refs(&pieces), second_bar + 1, third_bar - second_bar - 1);
        same(
            timeline.born[1],
            born[1],
            &format!("{run}: the second she first parts"),
        );
        assert_eq!(timeline.end as i32, self.end, "{run}: how she ends");
        if self.gone_at >= 0.0 {
            assert!(timeline.gone_at >= 0.0, "{run}: she goes");
            assert!(
                (timeline.gone_at - self.gone_at).abs() / self.gone_at < PARTED_SHARE,
                "{run}: gone when Godot's is"
            );
        }
    }

    /// How many of Godot's telling events hers come to the same, in its order.
    fn tells_apart(&self, timeline: &SinkTimeline) -> usize {
        let given = self.lines.get("told").cloned().unwrap_or_default();
        let told: Vec<&Event> = timeline
            .events
            .iter()
            .filter(|happened| TOLD_KINDS.contains(&happened.kind))
            .collect();
        let mut same = 0;
        while same < given.len() && same < told.len() {
            let words = &given[same];
            let happened = told[same];
            let named = if happened.name.is_empty() {
                "-"
            } else {
                &happened.name
            };
            if whole(&words[2]) != happened.kind as i32 || words[3] != named {
                break;
            }

            same += 1;
        }

        same
    }

    /// The worst a sea or a head of the timeline stands from Godot's at its samples, before the
    /// first telling event that differs.
    fn samples_off(&self, timeline: &SinkTimeline, same_told: usize) -> f64 {
        let given = self.lines.get("told").cloned().unwrap_or_default();
        let until = if same_told < given.len() {
            number(&given[same_told][5])
        } else {
            f64::INFINITY
        };
        let mut worst: f64 = 0.0;
        for sample in self.many("sample") {
            let seconds = number(&sample[2]);
            let theirs = Sampled::given(&sample);
            if seconds >= until || timeline.leaves.len() != theirs.leaves {
                continue;
            }

            let read = Sampled::read(timeline, seconds);
            if read.heads.len() != theirs.heads.len() {
                continue;
            }

            for leaf in 0..theirs.leaves {
                worst = SimMath::max(worst, (read.poses[leaf * 5] - theirs.poses[leaf * 5]).abs());
            }

            for cell in 0..theirs.heads.len() {
                worst = SimMath::max(worst, (read.heads[cell] - theirs.heads[cell]).abs());
            }
        }

        worst
    }

    fn one(&self, kind: &str) -> Vec<String> {
        let found = self.many(kind);
        assert_eq!(found.len(), 1, "{}: one {kind} line", self.run);
        found[0].clone()
    }

    fn many(&self, kind: &str) -> Vec<Vec<String>> {
        self.lines
            .get(kind)
            .unwrap_or_else(|| panic!("{}: a {kind} line", self.run))
            .clone()
    }
}

struct Sampled {
    leaves: usize,
    poses: Vec<f64>,
    heads: Vec<f64>,
}

impl Sampled {
    fn read(timeline: &SinkTimeline, seconds: f64) -> Self {
        let frame = timeline.frame_at(seconds);
        let next = (frame + 1).min(timeline.count() - 1);
        let span = timeline.times[next as usize] - timeline.times[frame as usize];
        let weight = if span > 0.0 {
            SimMath::clamp((seconds - timeline.times[frame as usize]) / span, 0.0, 1.0)
        } else {
            0.0
        };
        let leaves = timeline.leaves.len();
        let mut poses = vec![0.0; leaves * 5];
        for leaf in 0..leaves {
            let a = timeline.sea_of(frame, leaf as i32);
            poses[leaf * 5] = a + ((timeline.sea_of(next, leaf as i32) - a) * weight);
            let q = timeline.blended(frame, next, weight, leaf as i32);
            poses[(leaf * 5) + 1..(leaf * 5) + 5].copy_from_slice(&q[..4]);
        }

        let cells = timeline.cells as usize;
        let heads = (0..cells)
            .map(|cell| {
                let a = timeline.heads[(frame as usize * cells) + cell];
                a + ((timeline.heads[(next as usize * cells) + cell] - a) * weight)
            })
            .collect();
        Sampled {
            leaves,
            poses,
            heads,
        }
    }

    fn given(words: &[String]) -> Self {
        let leaves: usize = words[3].parse().expect("a count of leaves");
        let bar = 5 + words[5..]
            .iter()
            .position(|word| word == "|")
            .expect("a bar");
        Sampled {
            leaves,
            poses: numbers(&refs(words), 5, bar - 5),
            heads: numbers(&refs(words), bar + 1, words.len() - bar - 1),
        }
    }
}

fn refs(words: &[String]) -> Vec<&str> {
    words.iter().map(String::as_str).collect()
}

fn whole(word: &str) -> i32 {
    word.parse()
        .unwrap_or_else(|_| panic!("a whole number: {word}"))
}

fn names(names: &[String]) -> String {
    if names.is_empty() {
        "-".to_string()
    } else {
        names.join(",")
    }
}

fn same_all(actual: &[f64], expected: &[f64], what: &str) {
    assert_eq!(actual.len(), expected.len(), "{what}: how many");
    for (index, (&actual, &expected)) in actual.iter().zip(expected).enumerate() {
        same(actual, expected, &format!("{what} [{index}]"));
    }
}

fn bits(value: f64) -> String {
    format!("{:016x}", value.to_bits())
}

fn bytes(numbers: &[f64]) -> Vec<u8> {
    numbers
        .iter()
        .flat_map(|number| number.to_le_bytes())
        .collect()
}

fn sha(numbers: &[f64]) -> String {
    hex(&sha256(&bytes(numbers)))
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}
