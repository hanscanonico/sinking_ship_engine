//! MatchConfigTests: a match from the rules alone (FromRules), its problems, its data hash
//! and its pace.
//!
//! As in C#, a file loaded twice is two ships, so the tests that ask whether two configs
//! share a ship make both from one MatchRules, loaded once; whether a config's ship is a
//! file's is asked by her name and her numbers (MatchConfig::describe).
//!
//! The `problems()` lines of AShipIsNamed… and TheWeakHull… are a test of their own here
//! (a_named_ship_and_the_weak_hull_have_no_problems). C#'s APropKindsNumbersAreInTheDataHash
//! changes a kind in place, which an `Arc`'s shared data cannot be: here two ships carry kinds
//! of other numbers; and ARunnersLogTakesTheDataHashKeptAhead's bonus rules changed in place
//! after the hash is kept is left out of it, for the same reason.

mod common;

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

use common::sinking as data;
use common::{matches, sims};
use sim::ai::{BotInputSource, BotProfile};
use sim::sink_schedule::{Maker, SinkScheduleHooks};
use sim::sinking::IcebergHit;
use sim::{
    Fleet, InputLog, MatchConfig, MatchRules, MatchRunner, MatchSim, PropKinds, ShipProp,
    SinkScenario, SinkSchedule, Ticks, Vec3,
};

fn rules() -> Arc<MatchRules> {
    Arc::new(data::match_rules("default"))
}

/// The default match on a seed, on the data's fast clock.
fn fast(rules: &Arc<MatchRules>, seed: i64) -> MatchConfig {
    let mut config = MatchConfig::from_rules(rules, seed, 0, "", None);
    config.scenario = MatchConfig::quickened(Some(&config.scenario), rules.fast_clock).unwrap();
    config
}

/// The steamer's match on a seed, fast when asked, struck by the fast fixture hit.
fn hit_fast(rules: &Arc<MatchRules>, seed: i64, quick: bool) -> MatchConfig {
    let mut config = MatchConfig::from_rules(rules, seed, 0, "", None);
    let mut struck = SinkScenario::clone(&config.scenario);
    struck.explicit_hit = Some(Arc::new(data::hit("fast")));
    let struck = Arc::new(struck);
    config.scenario = if quick {
        MatchConfig::quickened(Some(&struck), rules.fast_clock).unwrap()
    } else {
        struck
    };
    config
}

#[test]
fn every_ship_has_a_spawn_for_every_seat() {
    let fleet = data::fleet();
    for ship_name in fleet.names() {
        let ship = fleet.layout(&ship_name).unwrap().unwrap();
        assert!(ship.min_seats >= 1, "{ship_name} takes a seat");
        assert!(
            ship.spawns.len() as i32 >= ship.max_seats,
            "{ship_name} has a spawn for every seat"
        );
    }
}

#[test]
fn a_ship_is_named_and_struck_in_her_own_sea() {
    let match_rules = rules();
    let fleet = data::fleet();
    assert_eq!(
        fleet.names(),
        vec![
            "barque",
            "ferry",
            "freighter",
            "small_titanic",
            "steamer",
            "titanic",
            "trawler",
            "tug"
        ],
        "the fleet is Data/ships/"
    );
    assert_eq!(
        Fleet::name_of(match_rules.ship.as_ref().unwrap()),
        "steamer",
        "the steamer stays the default"
    );
    let trawler = MatchConfig::from_rules(&match_rules, 1701, 0, "trawler", None);
    assert_eq!(Fleet::name_of(&trawler.ship), "trawler");
    assert_eq!(
        MatchConfig::describe(&*trawler.ship),
        MatchConfig::describe(&data::layout("trawler"))
    );
    assert_eq!(
        MatchConfig::describe(&*trawler.scenario),
        MatchConfig::describe(&data::scenario("trawler_open_sea"))
    );
    assert_eq!(
        trawler.seats, match_rules.seats,
        "the rest is the match data's"
    );
    let steamer = MatchConfig::from_rules(&match_rules, 1701, 0, "steamer", None);
    let standard = MatchConfig::from_rules(&match_rules, 1701, 0, "", None);
    assert!(
        Arc::ptr_eq(&steamer.ship, &standard.ship),
        "naming the default is the default"
    );
    assert_eq!(
        steamer.data_hash(),
        standard.data_hash(),
        "naming the default is the default"
    );
    assert_ne!(trawler.data_hash(), standard.data_hash());
}

#[test]
fn the_weak_hull_plays_by_name_and_is_never_in_the_fleet() {
    let fleet = data::fleet();
    assert!(
        !fleet.names().contains(&"steamer_weak".to_string()),
        "the fleet never lists her"
    );
    let weak = MatchConfig::from_rules(&rules(), 1701, 0, "steamer_weak", Some(&fleet));
    assert_eq!(
        MatchConfig::describe(&*weak.ship),
        MatchConfig::describe(&data::fixture_layout("steamer_weak"))
    );
    assert_eq!(
        MatchConfig::describe(&*weak.scenario),
        MatchConfig::describe(&data::scenario("steamer_open_sea")),
        "the steamer's sea"
    );
    assert_eq!(Fleet::name_of(&weak.ship), "steamer_weak");
    let strength = weak
        .ship
        .structure
        .as_ref()
        .unwrap()
        .strength
        .clone()
        .unwrap();
    let steamer = data::layout("steamer");
    let steamer_strength = steamer
        .structure
        .as_ref()
        .unwrap()
        .strength
        .clone()
        .unwrap();
    assert!(
        strength.hog < steamer_strength.hog,
        "her strength divided down"
    );
    assert!(
        !strength.weak.is_empty(),
        "with the weak spots she breaks at"
    );
    assert!(steamer_strength.weak.is_empty(), "the steamer has none");
    assert!(
        fleet.layout("trawler_weak").unwrap().is_none(),
        "no weak hull of a ship that has none"
    );
}

#[test]
fn a_physical_sinking_needs_a_sea_under_her() {
    let mut struck = data::scenario("steamer_open_sea");
    assert!(struck.problems().is_empty(), "her own sinking has a sea");
    struck.sea_depth = 0.0;
    assert_eq!(
        struck.problems(),
        vec!["sinking: the physics needs a sea deeper than 0"]
    );
    let authored = data::calm();
    assert_eq!(authored.sea_depth, 0.0, "an authored sinking has no seabed");
    assert!(authored.problems().is_empty(), "and needs none");
}

#[test]
fn fast_mode_changes_the_data_hash() {
    let match_rules = rules();
    let normal = MatchConfig::from_rules(&match_rules, 1701, 0, "", None);
    let mut quick = fast(&match_rules, 1701);
    assert_eq!(
        quick.scenario.clock, match_rules.fast_clock,
        "on the data's fast clock"
    );
    assert_ne!(
        quick.data_hash(),
        normal.data_hash(),
        "a replay refuses the other pace"
    );
    assert!(
        !quick.share_sinking(Some(&normal)),
        "nor shares a normal match's sinking"
    );
}

#[test]
fn fast_mode_leaves_the_loaded_scenario_untouched() {
    let match_rules = rules();
    let loaded = match_rules.sinking.clone().unwrap();
    let quick = fast(&match_rules, 1701);
    assert!(!Arc::ptr_eq(&quick.scenario, &loaded), "a copy");
    assert_eq!(loaded.clock, 1.0, "the shared data keeps its clock");
    assert!(
        Arc::ptr_eq(
            quick.scenario.hit.as_ref().unwrap(),
            loaded.hit.as_ref().unwrap()
        ),
        "and the copy its bands"
    );
    assert!(
        Arc::ptr_eq(
            &MatchConfig::quickened(Some(&loaded), 1.0).unwrap(),
            &loaded
        ),
        "her own clock is no copy"
    );
    assert!(MatchConfig::quickened(None, 2.0).is_none());
}

#[test]
fn a_copy_of_her_scenario_describes_as_hers_and_another_pace_does_not() {
    // The part of ACopyOfHerScenarioSharesHerSinkingAndAnotherPaceDoesNot that needs no bake:
    // no sinking under way to take, so nothing is shared, whatever the scenario.
    let match_rules = rules();
    let played = hit_fast(&match_rules, 1701, true);
    let mut again = hit_fast(&match_rules, 1701, true);
    assert!(
        !Arc::ptr_eq(&again.scenario, &played.scenario),
        "each made of the choices is a copy"
    );
    assert_eq!(
        MatchConfig::describe(&*again.scenario),
        MatchConfig::describe(&*played.scenario),
        "the same numbers"
    );
    assert_ne!(
        MatchConfig::describe(&*hit_fast(&match_rules, 1701, false).scenario),
        MatchConfig::describe(&*played.scenario),
        "never at another pace"
    );
    assert!(
        !again.share_sinking(Some(&played)),
        "nothing under way to take"
    );
    assert!(
        !again.same_sinking(Some(&played)),
        "neither has begun its bakes"
    );
}

/// A lifebuoy (#273) at a point, of its kind's size, as the ships carry them, its kinds those
/// given (TestData.Lifebuoy).
fn lifebuoy(kinds: &Arc<PropKinds>, at: Vec3) -> ShipProp {
    let kind = kinds.named("lifebuoy").unwrap();
    ShipProp {
        kinds: Some(Arc::clone(kinds)),
        kind: "lifebuoy".to_string(),
        railing: -1,
        pos: at,
        radius: kind.radius,
        height: kind.height,
        mass: 2.5,
        grip_angle_deg: 20.0,
        friction: 3.0,
        ..Default::default()
    }
}

#[test]
fn a_prop_kinds_numbers_are_in_the_data_hash() {
    let kinds = Arc::new(PropKinds::new(&data::root()));
    let mut layout = data::layout("flat_deck");
    layout.props = vec![lifebuoy(&kinds, Vec3::ZERO)];
    let before = data::config(1, None, 1701, Some(layout)).data_hash();

    // The kind's numbers are walked: another ring describes as another.
    let ring = kinds.named("lifebuoy").unwrap();
    let mut changed = (*ring).clone();
    changed.sea_cold_rate = ring.sea_cold_rate * 0.5;
    assert_ne!(
        MatchConfig::describe(&changed),
        MatchConfig::describe(&*ring),
        "another ring"
    );
    assert!(MatchConfig::describe(&*ring).contains(",SeaColdRate="));
    let bare = data::config(1, None, 1701, None).data_hash();
    assert_ne!(bare, before, "her kinds are in the hash");

    let mut again = data::layout("flat_deck");
    again.props = vec![lifebuoy(&kinds, Vec3::ZERO)];
    assert_eq!(
        data::config(1, None, 1701, Some(again)).data_hash(),
        before,
        "and its own again"
    );
}

#[test]
fn the_data_hash_kept_ahead_is_kept_while_the_config_holds_its_data() {
    // ARunnersLogTakesTheDataHashKeptAhead without the log (P4's InputLog) and without the
    // number changed in place, which an `Arc`'s data cannot be.
    let mut config = data::config(1, None, 1701, None);
    let worked = config.data_hash();
    config.keep_data_hash();
    assert_eq!(config.kept_data_hash(), worked, "as worked out");
    assert!(config.holds(&config.data_fields()));

    let mut slower = data::calm();
    slower.clock = 2.0;
    config.scenario = Arc::new(slower);
    let other = config.data_hash();
    assert_ne!(other, worked);
    assert_eq!(config.kept_data_hash(), other, "other data, its own hash");

    // A scenario of the same numbers, made again, holds the same data.
    config.keep_data_hash();
    let mut same = data::calm();
    same.clock = 2.0;
    config.scenario = Arc::new(same);
    assert_eq!(config.kept_data_hash(), other);
    let fields = config.data_fields();
    config.countdown_ticks = 3;
    assert!(!config.holds(&fields), "another countdown");
}

#[test]
fn a_hit_given_is_described_with_the_scenario() {
    let mut struck = data::scenario("steamer_open_sea");
    let plain = MatchConfig::describe(&struck);
    struck.explicit_hit = Some(Arc::new(IcebergHit::default()));
    let given = MatchConfig::describe(&struck);
    assert_ne!(plain, given);
    assert!(plain.starts_with("{BakeCap="), "{plain}");
    assert!(given.contains(",ExplicitHit={Bite="), "{given}");
    assert!(plain.contains(",ExplicitHit=null,"), "{plain}");
}

#[test]
fn seat_count_bounds() {
    // The bounds are the ship's data: a match outside them cannot start.
    let mut narrow = data::match_rules("default");
    let mut ship = (**narrow.ship.as_ref().unwrap()).clone();
    ship.min_seats = 6;
    ship.max_seats = 6;
    narrow.ship = Some(Arc::new(ship.clone()));
    narrow.seats = 7;
    assert_eq!(
        narrow.problems(),
        vec!["match: seats must be within the ship's min_seats…max_seats"]
    );
    let narrow = Arc::new(narrow);
    let config = MatchConfig::from_rules(&narrow, 1, 0, "", None);
    assert_eq!(
        config.problems(),
        vec!["ship: 7 seats, where she takes 6 to 6"],
        "a match outside its ship's bounds cannot start"
    );
    let mut inverted = (*narrow).clone();
    ship.max_seats = 3;
    inverted.ship = Some(Arc::new(ship));
    let inverted = Arc::new(inverted);
    assert!(
        MatchConfig::from_rules(&inverted, 1, 0, "", None)
            .problems()
            .contains(&"ship: min_seats must be at least 1 and at most max_seats".to_string()),
        "inverted bounds are refused"
    );
}

/// The `problems()` lines of AShipIsNamedAndStruckInHerOwnSea and
/// TheWeakHullPlaysByNameAndIsNeverInTheFleet.
#[test]
fn a_named_ship_and_the_weak_hull_have_no_problems() {
    let match_rules = rules();
    let trawler = MatchConfig::from_rules(&match_rules, 1701, 0, "trawler", None);
    assert!(trawler.problems().is_empty());
    let fleet = data::fleet();
    let weak = MatchConfig::from_rules(&match_rules, 1701, 0, "steamer_weak", Some(&fleet));
    assert!(weak.problems().is_empty());
}

#[test]
fn a_sinking_with_an_iceberg_hit_needs_a_ship_with_a_structure() {
    let struck = Arc::new(data::scenario("steamer_open_sea"));
    let brawl = Arc::new(data::rules());
    let steamer = MatchConfig::new(
        &data::root(),
        1,
        4,
        Arc::clone(&brawl),
        Arc::new(data::layout("steamer")),
        Arc::clone(&struck),
        0,
    );
    assert!(steamer.problems().is_empty(), "her own hit strikes her");
    let flat = MatchConfig::new(
        &data::root(),
        1,
        2,
        brawl,
        Arc::new(data::layout("flat_deck")),
        struck,
        0,
    );
    assert!(
        flat.ship.structure.is_none(),
        "the flat deck has no structure"
    );
    assert_eq!(
        flat.problems(),
        vec!["match: the sinking's iceberg hit needs a ship with a structure"],
        "a hit with nothing to strike is refused, not struck silently nowhere"
    );
}

#[test]
fn fast_mode_sinks_her_sooner_on_the_same_seed() {
    let match_rules = rules();
    let normal = hit_fast(&match_rules, 1701, false).schedule();
    let fast = hit_fast(&match_rules, 1701, true).schedule();
    assert_eq!(
        fast.hit_tick(),
        normal.hit_tick(),
        "struck at the same moment"
    );
    let normal_end = normal.end_tick() - normal.hit_tick();
    let fast_end = fast.end_tick() - fast.hit_tick();
    assert!(normal_end > 0);
    assert!(fast_end < normal_end, "her sinking ends sooner");
    assert!(
        (f64::from(fast_end) - f64::from(normal_end) / 2.0).abs() <= 1.0,
        "on twice the clock, in half the time"
    );
    assert_ne!(normal.gone_tick(), -1, "the fast hit sinks her");
    let fast_gone = f64::from(fast.gone_tick() - fast.hit_tick());
    let normal_gone = f64::from(normal.gone_tick() - normal.hit_tick());
    assert!(
        (fast_gone - normal_gone / 2.0).abs() <= 1.0,
        "and she is gone in half the time"
    );
}

#[test]
fn a_copy_of_her_scenario_shares_her_sinking_and_another_pace_does_not() {
    let match_rules = rules();
    let played = hit_fast(&match_rules, 1701, true);
    played.bake_some(1);
    let mut again = hit_fast(&match_rules, 1701, true);
    assert!(
        !Arc::ptr_eq(&again.scenario, &played.scenario),
        "each made of the choices is a copy"
    );
    assert!(
        again.share_sinking(Some(&played)),
        "the same numbers, the same sinking (D7)"
    );
    assert_eq!(again.bake_steps(), 1, "taken as far as it was baked");
    assert!(
        !hit_fast(&match_rules, 1701, false).share_sinking(Some(&played)),
        "never at another pace"
    );
}

#[test]
fn a_config_that_took_a_sinking_bakes_the_very_same_one() {
    let match_rules = rules();
    let played = hit_fast(&match_rules, 1701, true);
    let mut again = hit_fast(&match_rules, 1701, true);
    assert!(
        !again.same_sinking(Some(&played)),
        "neither has begun its bakes"
    );
    played.bake_some(1);
    assert!(played.same_sinking(Some(&played)), "its own");
    assert!(
        !again.same_sinking(Some(&played)),
        "nor another's before it takes it"
    );
    again.share_sinking(Some(&played));
    assert!(again.same_sinking(Some(&played)), "taken: the very bake");
    assert!(played.same_sinking(Some(&again)), "either way round");
    let other = hit_fast(&match_rules, 1702, true);
    other.bake_some(1);
    assert!(
        !other.same_sinking(Some(&played)),
        "another seed's is another"
    );
}

#[test]
fn the_fast_clock_must_quicken_her() {
    let mut slow = (*rules()).clone();
    slow.fast_clock = 1.0;
    assert_eq!(slow.problems(), vec!["match: fast_clock must be over 1"]);
}

/// A SinkSchedule of a tool's own, as a timer subclasses it (FrameMeter): one overriding
/// nothing.
struct OwnSchedule;

impl SinkScheduleHooks for OwnSchedule {}

/// A Maker of OwnSchedule, which counts the schedules it built.
fn own(built: Arc<AtomicUsize>) -> Maker {
    Arc::new(
        move |scenario, freeboard, stream, structure, sea, chosen, data_root| {
            built.fetch_add(1, Ordering::SeqCst);
            SinkSchedule::new(
                Arc::clone(scenario),
                freeboard,
                stream.cloned(),
                structure.cloned(),
                sea.cloned(),
                chosen.cloned(),
                data_root.map(str::to_string),
            )
            .with_hooks(Arc::new(OwnSchedule))
        },
    )
}

#[test]
fn a_schedule_built_as_a_tools_own_is_the_matchs_sinking() {
    let match_rules = rules();
    let plain = hit_fast(&match_rules, 1701, false).schedule();
    let config = hit_fast(&match_rules, 1701, false);
    let built = Arc::new(AtomicUsize::new(0));
    let own = config.schedule_as(own(Arc::clone(&built))).expect("built");
    assert_eq!(
        built.load(Ordering::SeqCst),
        1,
        "built as the class asked for"
    );
    assert!(
        Arc::ptr_eq(&config.schedule(), &own),
        "and the match's schedule from then on"
    );
    assert_eq!(own.hit_tick(), plain.hit_tick());
    assert_eq!(own.end_tick(), plain.end_tick());
    assert_eq!(own.gone_tick(), plain.gone_tick());
    assert_eq!(
        own.scheduled_events().len(),
        plain.scheduled_events().len(),
        "its events and falls placed"
    );
    for (mine, theirs) in own.scheduled_events().iter().zip(plain.scheduled_events()) {
        assert_eq!(mine.at, theirs.at);
        assert_eq!(mine.event.kind, theirs.event.kind);
    }

    for tick in [0, plain.hit_tick(), plain.end_tick() >> 1, plain.end_tick()] {
        assert_eq!(
            own.pose_at(tick).transform,
            plain.pose_at(tick).transform,
            "tick {tick}"
        );
    }
}

#[test]
fn a_schedule_already_built_is_never_replaced() {
    let config = hit_fast(&rules(), 1701, false);
    let built = config.schedule();
    let made = Arc::new(AtomicUsize::new(0));
    assert!(
        config.schedule_as(own(made)).is_none(),
        "nothing built over it"
    );
    assert!(Arc::ptr_eq(&config.schedule(), &built));
}

/// The sim's own (#312): her data's hash kept ahead (keep_data_hash), as a warmer keeps it, is
/// the one a runner's log is made with while the config holds the same data, and her ship is
/// not walked again for it; held to other data, the log takes that data's.
#[test]
fn a_runners_log_takes_the_data_hash_kept_ahead() {
    let mut config = data::config(1, None, 1701, Some(sims::below_decks(1)));
    config.bonus_rules = Some(Arc::new(matches::bonus_rules_of(1.0, 45.0, 0.0, 2, None)));
    let kept = config.data_hash();
    config.keep_data_hash();
    assert_eq!(
        InputLog::new(Some(&config), 0).data_hash,
        kept,
        "as worked out"
    );

    // C# then changes a number of those rules in place, told only by walking her data again
    // and not by the log, made without. The kept hash holds its own handle to the rules
    // (data_fields), so no number of theirs can be changed in place here: that step is left
    // out, and the kept hash still answers while the config holds the same rules.
    assert_eq!(config.kept_data_hash(), kept, "kept");
    assert_eq!(InputLog::new(Some(&config), 0).data_hash, kept, "the log's");

    config.bonus_rules = Some(Arc::new(matches::bonus_rules_of(1.0, 30.0, 0.0, 2, None)));
    let other = config.data_hash();
    assert_ne!(other, kept);
    assert_eq!(
        InputLog::new(Some(&config), 0).data_hash,
        other,
        "other data, its own hash"
    );
}

#[test]
fn a_fast_match_is_deterministic() {
    let match_rules = rules();
    let mut digests = Vec::new();
    for _ in 0..2 {
        let config = Arc::new(hit_fast(&match_rules, 1701, true));
        let profile = BotProfile::for_tier(&config.data_root, &config.bot_tier)
            .expect("its tier loads")
            .expect("its tier");
        let mut runner = MatchRunner::new(
            MatchSim::create(&config),
            BotInputSource::fill(&config, &Arc::new(profile), 0),
        );
        runner.run(Ticks::from_seconds(40.0));
        digests.push(runner.digest.hex().to_string());
    }

    assert_ne!(digests[0], "");
    assert_eq!(
        digests[1], digests[0],
        "the same seed, inputs and pace, the same digest"
    );
}

/// The sea, the grid and the pacing a config reads from its Data folder are read as it is made
/// and their faults are its problems: never a panic on the first ask, on the match's thread.
#[test]
fn bad_sea_grid_or_pacing_data_are_problems_when_the_config_is_made() {
    let rules = rules();
    let nowhere = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("no_data_folder");
    let made = MatchConfig::new(
        &nowhere.to_string_lossy(),
        1701,
        8,
        Arc::clone(rules.rules.as_ref().unwrap()),
        Arc::clone(rules.ship.as_ref().unwrap()),
        Arc::clone(rules.sinking.as_ref().unwrap()),
        0,
    );
    let found = made.problems();
    for file in [
        "physics/sea.json",
        "sim/index.json",
        "rules/sink_pacing.json",
    ] {
        assert!(
            found.iter().any(|problem| problem.contains(file)),
            "{file} unread is a problem: {found:?}"
        );
    }
    assert!(
        !made.data_hash().is_empty(),
        "hashed without them, no panic"
    );

    let config = MatchConfig::from_rules(&rules, 1701, 0, "", None);
    assert!(config.problems().is_empty(), "{:?}", config.problems());
    let mut sea = (*config.sea()).clone();
    sea.gravity = 0.0;
    let heavy = MatchConfig::from_rules(&rules, 1701, 0, "", None);
    heavy.give_sea(sea);
    assert!(
        heavy
            .problems()
            .iter()
            .any(|problem| problem.starts_with("sea: gravity")),
        "{:?}",
        heavy.problems()
    );
    let mut grid = (*config.grid()).clone();
    grid.body_cell = 0.0;
    let gridless = MatchConfig::from_rules(&rules, 1701, 0, "", None);
    gridless.give_grid(grid);
    assert!(
        gridless
            .problems()
            .iter()
            .any(|problem| problem.starts_with("index:")),
        "{:?}",
        gridless.problems()
    );
}
