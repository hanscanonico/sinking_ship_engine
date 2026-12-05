//! MatchConfigTests: a match from the rules alone (FromRules), its problems, its data hash
//! and its pace.
//!
//! As in C#, a file loaded twice is two ships, so the tests that ask whether two configs
//! share a ship make both from one MatchRules, loaded once; whether a config's ship is a
//! file's is asked by her name and her numbers (MatchConfig::describe).
//!
//! Not yet here: the cases that need another package's code — the problems of the rules, the
//! ship and the prop kinds (SeatCountBounds, the `problems()` lines of AShipIsNamed… and
//! TheWeakHull…, ASinkingWithAnIcebergHit…), the schedule and its bakes (FastModeSinksHer…,
//! ACopyOfHerScenarioShares…, AConfigThatTookASinking…, AScheduleBuiltAsATool's…,
//! AScheduleAlreadyBuilt…), the input log (ARunnersLogTakes…) and the bots
//! (AFastMatchIsDeterministic). C#'s APropKindsNumbersAreInTheDataHash changes a kind in
//! place, which an `Arc`'s data cannot be: here two ships carry kinds of other numbers.

mod common;

use std::sync::Arc;

use common::sinking as data;
use sim::sinking::IcebergHit;
use sim::{Fleet, MatchConfig, MatchRules, PropKinds, ShipProp, SinkScenario, Vec3};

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
