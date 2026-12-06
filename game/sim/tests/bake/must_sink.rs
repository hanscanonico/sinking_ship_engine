//! MustSinkTests: every match's hit sinks her (§5b.1, Q18): the must-sink rule draws,
//! quick-checks, bakes, draws again within its bounds and falls back on heavier hits and her
//! sure hit — bakes alone, no match played (§5b.4). Explicit hits bypass it. On the steamer as
//! the sim loads her.
//!
//! Not here: AHullAfloatUpsideDownAtTheCapIsDrawnAgain, which bakes the Sewol from C#'s
//! WreckHull test helper (P1's wrecks, not yet in tests/); MustSink::played's cases of it are
//! held below.

use std::sync::{Arc, OnceLock};

use crate::common::flooding;
use crate::common::sinking as data;
use sim::shared::Shared;
use sim::sinking::must_sink::{Choice, MustSink, Origin};
use sim::sinking::sink_timeline::{EventKind, TimelineEnd};
use sim::sinking::{HitDamage, HitMapper, IcebergHit, LevelHull, SeaPhysics, ShipStructure};
use sim::sinking::{SinkStepper, SinkTimeline};
use sim::{SeedStreams, SimText, SinkScenario, SinkSchedule};

/// The match hits the gate bakes.
const SEEDS: i64 = 40;

/// The raw census's seeds the quick check is held to: each hit it throws out is baked to show
/// she floats on it.
const RAW_SEEDS: i64 = 60;

/// A seed whose first draw the quick check throws out: with one throw allowed the rule goes
/// straight to the fallback — a rung it takes, or with no rung the sure hit.
const SURE_SEED: i64 = 39;

/// Raw seeds whose first draw the quick check keeps for the list toward its gash she takes on
/// the way alone: level at the end of the spread, with deck to spare.
const LISTING_SEEDS: [i64; 3] = [193, 218, 277];

/// The steamer as the sim loads her, her scenario, the sea and her level hull.
struct Steamer {
    structure: Arc<ShipStructure>,
    scenario: Arc<SinkScenario>,
    sea: Arc<SeaPhysics>,
    hull: Arc<LevelHull>,
}

impl Steamer {
    fn new() -> Self {
        let structure = Arc::new(flooding::structure("steamer"));
        let hull = Arc::new(LevelHull::new(&structure.sections));
        Steamer {
            structure,
            scenario: Arc::new(data::scenario("steamer_open_sea")),
            sea: Arc::new(data::sea()),
            hull,
        }
    }

    fn founders(&self, damage: &Arc<HitDamage>) -> bool {
        MustSink::founders(
            &self.structure,
            damage,
            &self.hull,
            &self.sea,
            self.scenario.spare_deck,
            self.scenario.quick_failing,
            None,
        )
    }

    /// A raw draw on a seed and its damage, as the rule draws its first.
    fn drawn(&self, seed: i64) -> Arc<HitDamage> {
        let mut stream = SeedStreams::derive(seed, "sink");
        let bands = self.scenario.hit.as_ref().expect("her bands");
        let hit = Arc::new(IcebergHit::draw(bands, &mut stream));
        HitMapper::map(&hit, &self.structure, bands, &mut stream)
    }
}

/// A light hit: a short slit into the hold's starboard side void alone.
fn light() -> IcebergHit {
    data::explicit_hit(1, 6.0, 9.0, 0.5, 0.01, 0.4)
}

/// The steamer's scenario with one throw allowed.
fn one_throw() -> SinkScenario {
    let mut scenario = data::scenario("steamer_open_sea");
    scenario.quick_redraws = 1;
    scenario
}

/// SURE_SEED's choice with one throw allowed: its first draw thrown out, a rung of the fallback
/// taken.
fn fallen_back() -> Arc<Choice> {
    static FALLEN: OnceLock<Arc<Choice>> = OnceLock::new();
    Arc::clone(FALLEN.get_or_init(|| {
        let steamer = Steamer::new();
        MustSink::choose(
            &steamer.structure,
            &Arc::new(one_throw()),
            &SeedStreams::derive(SURE_SEED, "sink"),
            &steamer.sea,
        )
    }))
}

fn match_hits() -> Vec<Arc<Choice>> {
    (1..=SEEDS).map(data::match_hit).collect()
}

fn text(value: f64) -> String {
    SimText::round_trip(value)
}

/// A choice's hit and damage as a client compares them: where, how wide, how hard, and which
/// doors jam and which ports stand open.
fn struck(choice: &Choice) -> String {
    let hit = choice.hit.as_ref().expect("its hit");
    let damage = choice.damage.as_ref().expect("its damage");
    format!(
        "{} {} {} {} {} {} [{}] [{}] {} {}",
        text(hit.moment),
        hit.side,
        text(hit.start_x),
        text(hit.length),
        text(hit.width),
        text(damage.area()),
        damage.jammed.join(","),
        damage.left_open.join(","),
        choice.rung,
        if choice.sure { "True" } else { "False" }
    )
}

#[test]
fn every_match_hit_founders_within_the_cap() {
    let cap = data::scenario("steamer_open_sea").bake_cap;
    let afloat: Vec<String> = (1..=SEEDS)
        .filter_map(|seed| {
            let timeline = data::match_hit(seed)
                .timeline
                .clone()
                .expect("its timeline");
            (!timeline.is_gone() || timeline.gone_at > cap)
                .then(|| format!("seed {seed}: {:?}", timeline.end))
        })
        .collect();
    assert!(
        afloat.is_empty(),
        "every match hit of {SEEDS} sinks her: {afloat:?}"
    );
}

#[test]
fn quick_check_throws_out_a_hit_she_floats_on() {
    let steamer = Steamer::new();
    let damage = HitMapper::map_explicit(
        &Arc::new(light()),
        &steamer.structure,
        steamer.scenario.hit.as_ref().expect("her bands"),
    );
    assert!(!damage.openings.is_empty(), "the light hit holes her");
    assert!(!steamer.founders(&damage), "thrown out at once");
    assert_eq!(
        data::bake(&light(), 1.0).end,
        TimelineEnd::Afloat,
        "and she floats on it"
    );
}

#[test]
fn quick_check_keeps_a_hit_she_lists_toward_until_she_founders() {
    // Raw draws whose gash floods her starboard after and engine bilges alone: the rest waits
    // on its leaks while she lies listed toward the gash, her deck short of its spare. The
    // quick check keeps them all the same: the bake, not the quick check, finds she floats.
    let steamer = Steamer::new();
    for seed in LISTING_SEEDS {
        assert!(steamer.founders(&steamer.drawn(seed)), "seed {seed}: kept");
    }
}

#[test]
fn quick_check_never_throws_out_a_hit_the_bake_sinks() {
    let steamer = Steamer::new();
    let mut thrown = 0;
    let mut sunk = Vec::new();
    for seed in 1..=RAW_SEEDS {
        let damage = steamer.drawn(seed);
        if steamer.founders(&damage) {
            continue;
        }

        thrown += 1;
        let stepper = SinkStepper::new(
            Arc::clone(&steamer.structure),
            damage,
            Arc::clone(&steamer.sea),
        );
        if SinkTimeline::bake(
            Shared::new(stepper),
            &steamer.sea,
            steamer.scenario.bake_cap,
        )
        .is_gone()
        {
            sunk.push(format!("seed {seed}"));
        }
    }

    assert!(thrown > 0, "the quick check throws hits out");
    assert!(sunk.is_empty(), "and never one the bake sinks: {sunk:?}");

    // A level ship sinks on almost no raw draw, so the census alone would pass a quick check
    // that threw out every hit: hits the bake is known to sink must pass it too. Her sure hit
    // and the fixtures' fast, show and late.
    let sinking = [
        (
            "her sure hit",
            (**steamer.structure.sure_hit.as_ref().expect("her sure hit")).clone(),
        ),
        ("fast", data::hit("fast")),
        ("show", data::hit("show")),
        ("late", data::hit("late")),
    ];
    for (name, hit) in sinking {
        assert!(
            data::bake(&hit, 1.0).is_gone(),
            "{name}: the bake sinks her"
        );
        let damage = HitMapper::map_explicit(
            &Arc::new(hit),
            &steamer.structure,
            steamer.scenario.hit.as_ref().expect("her bands"),
        );
        assert!(
            steamer.founders(&damage),
            "{name}: and the quick check keeps it"
        );
    }
}

#[test]
fn redraws_stay_within_their_bound() {
    let scenario = data::scenario("steamer_open_sea");
    let most = scenario.bakes + 2;
    let mut strays = Vec::new();
    for seed in 1..=SEEDS {
        let choice = data::match_hit(seed);
        if choice.thrown > scenario.quick_redraws || choice.bakes > most {
            strays.push(format!(
                "seed {seed}: {} thrown, {} bakes",
                choice.thrown, choice.bakes
            ));
        }

        if choice.rung > scenario.rungs {
            strays.push(format!("seed {seed}: rung {}", choice.rung));
        }
    }

    assert!(
        strays.is_empty(),
        "at most 8 thrown out and five bakes in all: {strays:?}"
    );
}

#[test]
fn fallback_makes_the_last_hit_heavier_until_she_founders() {
    // The match hits that took a rung, and a seed made to take one: a quick check that keeps
    // every hit the bake may sink leaves the fallback few to take.
    let steamer = Steamer::new();
    let bands = steamer.scenario.hit.as_ref().expect("her bands");
    let mut chosen = match_hits();
    let mut seeds: Vec<i64> = (1..=SEEDS).collect();
    chosen.push(fallen_back());
    seeds.push(SURE_SEED);
    let mut found = 0;
    for (choice, &seed) in chosen.iter().zip(&seeds) {
        if choice.rung == 0 {
            continue;
        }

        found += 1;

        // Its last draw, as drawn, then heavier rung by rung: twice the width each, its reach
        // one cell further, and only the rung it took passes the quick check.
        let mut stream = SeedStreams::derive(seed, "sink");
        let mut drawn = None;
        for _ in 0..choice.draws {
            let hit = Arc::new(IcebergHit::draw(bands, &mut stream));
            HitMapper::map(&hit, &steamer.structure, bands, &mut stream);
            drawn = Some(hit);
        }

        let mut heavier = drawn.expect("a draw");
        let damage_of = choice.damage.as_ref().expect("its damage");
        for rung in 1..=choice.rung {
            let next = MustSink::heavier(&heavier, &steamer.structure, rung);
            assert!(
                (next.width - heavier.width * 2.0).abs() <= 1e-12,
                "twice as wide"
            );
            assert!(next.length > heavier.length, "and longer");
            let mut next = (*next).clone();
            next.jammed = damage_of.jammed.clone();
            next.left_open = damage_of.left_open.clone();
            heavier = Arc::new(next);
            let damage = HitMapper::map_explicit(&heavier, &steamer.structure, bands);
            assert_eq!(
                steamer.founders(&damage),
                rung == choice.rung,
                "seed {seed} rung {rung}"
            );
        }

        assert!(
            (choice.hit.as_ref().expect("its hit").width - heavier.width).abs() <= 1e-12,
            "the rung it took is baked"
        );
        if found >= 3 {
            break;
        }
    }

    assert!(found > 0, "some match leans on the fallback");
}

#[test]
fn sure_hit_sinks_her() {
    let steamer = Steamer::new();
    let sure = steamer.structure.sure_hit.as_ref().expect("her sure hit");
    assert!(
        sure.jammed.is_empty() && sure.left_open.is_empty(),
        "every door and port shut"
    );
    let timeline = data::bake(sure, 1.0);
    assert!(timeline.is_gone(), "she founders on her sure hit");
    assert!(
        timeline.gone_at <= steamer.scenario.bake_cap,
        "within the cap"
    );
}

#[test]
fn explicit_hits_bypass_the_rule() {
    let steamer = Steamer::new();
    let mut given = data::scenario("steamer_open_sea");
    let hit = Arc::new(light());
    given.explicit_hit = Some(Arc::clone(&hit));
    let layout = data::layout("steamer");
    let schedule = SinkSchedule::new(
        Arc::new(given),
        layout.freeboard,
        Some(SeedStreams::derive(1, "sink")),
        Some(Arc::clone(&steamer.structure)),
        None,
        None,
        Some(data::root()),
    );
    assert!(
        Arc::ptr_eq(&schedule.hit().expect("its hit"), &hit),
        "struck as given"
    );
    let choice = schedule.choice().expect("its choice");
    assert_eq!(choice.thrown, 0, "nothing drawn");
    assert_eq!(choice.bakes, 1, "baked once");
    assert_eq!(
        schedule.timeline().expect("its timeline").end,
        TimelineEnd::Afloat,
        "and she stays afloat"
    );
    assert_eq!(schedule.gone_tick(), -1, "never gone");
}

#[test]
fn a_client_counts_an_explicit_hit_s_bake_as_the_host_did() {
    let steamer = Steamer::new();
    let mut given = data::scenario("steamer_open_sea");
    let hit = Arc::new(light());
    given.explicit_hit = Some(Arc::clone(&hit));
    let given = Arc::new(given);
    let host = MustSink::choose(
        &steamer.structure,
        &given,
        &SeedStreams::derive(1, "sink"),
        &steamer.sea,
    );
    let client = MustSink::replay(
        &steamer.structure,
        &given,
        &SeedStreams::derive(1, "sink"),
        host.timeline.as_ref().expect("its timeline"),
    )
    .expect("drawn again");
    assert!(
        Arc::ptr_eq(client.hit.as_ref().expect("its hit"), &hit),
        "struck as given"
    );
    assert_eq!(
        [client.draws, client.thrown, client.bakes],
        [host.draws, host.thrown, host.bakes],
        "baked once, as the host's origin says"
    );
}

#[test]
fn the_choice_is_pure_in_ship_scenario_and_seed() {
    let steamer = Steamer::new();
    for seed in [3, 1701] {
        let mut told = Vec::new();
        for _ in 0..2 {
            // Whatever else drew first, the sinking stream is its own.
            let mut other = SeedStreams::derive(seed, "match");
            other.randf();
            let stream = SeedStreams::derive(seed, "sink");
            let choice =
                MustSink::choose(&steamer.structure, &steamer.scenario, &stream, &steamer.sea);
            let hit = choice.hit.as_ref().expect("its hit");
            told.push(format!(
                "{} {} {} {} {} {} {}",
                text(hit.start_x),
                text(hit.length),
                text(hit.width),
                choice.timeline.as_ref().expect("its timeline").digest(),
                choice.thrown,
                choice.bakes,
                choice.rung
            ));
        }

        assert_eq!(told[0], told[1], "seed {seed} chooses alike twice");
    }
}

#[test]
fn a_client_draws_the_host_s_hit_again_from_its_origin() {
    // The match hits as drawn, then a rule left a fallback's rung, then one left no draw but
    // the sure hit: each drawn again from its timeline's origin alone, never baked.
    let steamer = Steamer::new();
    let mut chosen = match_hits();
    let mut seeds: Vec<i64> = (1..=SEEDS).collect();
    let mut scenarios: Vec<Arc<SinkScenario>> = vec![Arc::clone(&steamer.scenario); SEEDS as usize];
    let mut bare = one_throw();
    bare.rungs = 0;
    let bare = Arc::new(bare);
    let sure = MustSink::choose(
        &steamer.structure,
        &bare,
        &SeedStreams::derive(SURE_SEED, "sink"),
        &steamer.sea,
    );
    assert!(
        sure.sure,
        "seed {SURE_SEED}: the sure hit, with no rung to take"
    );
    chosen.push(fallen_back());
    chosen.push(sure);
    seeds.push(SURE_SEED);
    seeds.push(SURE_SEED);
    scenarios.push(Arc::new(one_throw()));
    scenarios.push(bare);
    let mut rungs = 0;
    for ((host, &seed), scenario) in chosen.iter().zip(&seeds).zip(&scenarios) {
        let host_timeline = host.timeline.as_ref().expect("its timeline");
        let client = MustSink::replay(
            &steamer.structure,
            scenario,
            &SeedStreams::derive(seed, "sink"),
            host_timeline,
        )
        .unwrap_or_else(|| panic!("seed {seed}: drawn again"));
        assert!(client.received, "received, not baked");
        assert!(
            Arc::ptr_eq(client.timeline.as_ref().expect("a timeline"), host_timeline),
            "playing the host's timeline"
        );
        assert_eq!(struck(&client), struck(host), "seed {seed}: the host's hit");
        rungs += i32::from(host.rung > 0);
    }

    assert!(rungs > 0, "a fallback's rung among them");

    // A timeline whose origin names a hit this end does not draw is refused.
    let mut forged = SinkTimeline::from_bytes(
        &chosen[0]
            .timeline
            .as_ref()
            .expect("its timeline")
            .to_bytes(),
    )
    .expect("read back");
    forged.origin[Origin::Draws as usize] += 1;
    assert!(
        MustSink::replay(
            &steamer.structure,
            &steamer.scenario,
            &SeedStreams::derive(seeds[0], "sink"),
            &Arc::new(forged)
        )
        .is_none(),
        "another hit: refused"
    );
}

#[test]
fn a_coast_match_hit_brings_her_to_rest_on_the_bottom() {
    // In a coast's shallow water (SH32) a match's hit sinks her onto the bottom: gone there, or
    // aground with part of her dry — a wreck the match plays on (Q21).
    let steamer = Steamer::new();
    let scenario = Arc::new(data::scenario("steamer_coast"));
    let mut aground = 0;
    for seed in 1..6 {
        let choice = MustSink::choose(
            &steamer.structure,
            &scenario,
            &SeedStreams::derive(seed, "sink"),
            &steamer.sea,
        );
        let timeline = choice.timeline.as_ref().expect("its timeline");
        assert!(MustSink::played(timeline.end), "seed {seed}: played");
        assert!(
            timeline
                .events
                .iter()
                .any(|happened| happened.kind == EventKind::Grounded),
            "seed {seed}: on the bottom"
        );
        aground += i32::from(timeline.end == TimelineEnd::Aground);
    }

    assert!(aground > 0, "some of her rest with part of her dry");
}

#[test]
fn a_match_hit_sinks_her_within_its_bound() {
    // The paced clock fits a sinking into a match within its limits (Q20), so a match draws
    // again a hit she is still afloat on at sinks_within — seeds whose first hits leave her
    // settling an hour and three-quarters and more — and every hit stays the physics'.
    let steamer = Steamer::new();
    let bound = steamer.scenario.sinks_within;
    assert_eq!(bound, 5400.0, "an hour and a half");
    for seed in [29, 47] {
        let choice = MustSink::choose(
            &steamer.structure,
            &steamer.scenario,
            &SeedStreams::derive(seed, "sink"),
            &steamer.sea,
        );
        let timeline = choice.timeline.as_ref().expect("its timeline");
        assert_eq!(timeline.end, TimelineEnd::Gone, "seed {seed}: gone");
        assert!(timeline.gone_at <= bound, "seed {seed}: within the bound");
        assert!(choice.bakes > 1, "seed {seed}: a slow hit drawn again");
    }
}

#[test]
fn the_bound_holds_drawn_hits_alone() {
    // An explicit hit is baked as given, to the bake's cap; and where no drawn hit can sink her
    // within the bound, her sure hit is baked to the cap too.
    let steamer = Steamer::new();
    let mut scenario = data::scenario("steamer_open_sea");
    scenario.sinks_within = 60.0;
    let drawn = MustSink::choose(
        &steamer.structure,
        &Arc::new(scenario.clone()),
        &SeedStreams::derive(1, "sink"),
        &steamer.sea,
    );
    assert!(drawn.sure, "no drawn hit sinks her in a minute");
    assert_eq!(
        drawn.timeline.as_ref().expect("its timeline").end,
        TimelineEnd::Gone,
        "her sure hit does, given the cap"
    );
    scenario.explicit_hit = Some(Arc::new(data::hit("fast")));
    let given = MustSink::given(&steamer.structure, &Arc::new(scenario), &steamer.sea);
    let timeline = given.timeline.as_ref().expect("its timeline");
    assert_eq!(timeline.end, TimelineEnd::Gone, "the fast hit, as given");
    assert!(timeline.gone_at > 60.0, "past the bound");
}

#[test]
fn only_a_hull_gone_or_aground_is_played() {
    // AHullAfloatUpsideDownAtTheCapIsDrawnAgain's cases of MustSink.Played.
    assert!(
        !MustSink::played(TimelineEnd::Capped),
        "capped: drawn again"
    );
    assert!(
        !MustSink::played(TimelineEnd::Afloat),
        "as afloat upright is"
    );
    assert!(MustSink::played(TimelineEnd::Gone), "gone, she is played");
    assert!(
        MustSink::played(TimelineEnd::Aground),
        "and aground on a coast (Q21)"
    );
}
