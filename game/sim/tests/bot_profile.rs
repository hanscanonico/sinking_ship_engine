//! BotProfileTests' cases that need the profile's own helpers (its loads are in
//! `data_loaders.rs`): every tier validates, every knob that makes a bot better moves the same
//! way, a knob out of range is named, the spar margin fades, a big ship thinks less often.
//! The bonus range on a real hull's length waits for P1's `ShipStructure::length`.

mod common;

use std::path::Path;
use std::sync::Arc;

use sim::ai::{BotProfile, WalkGraph};
use sim::data::{DataFiles, RulesLoaders};
use sim::Shared;

fn root() -> String {
    common::data_root().to_string_lossy().into_owned()
}

fn tier(name: &str) -> BotProfile {
    BotProfile::for_tier(&root(), name).unwrap().expect(name)
}

fn tiers() -> Vec<String> {
    BotProfile::tiers(&root()).unwrap()
}

#[test]
fn tiers_validate_and_every_knob_moves_one_way() {
    let profiles: Vec<BotProfile> = tiers().iter().map(|name| tier(name)).collect();
    for (name, profile) in tiers().iter().zip(&profiles) {
        assert!(profile.problems().is_empty(), "{name} validates");
    }

    let (easy, normal, hard) = (&profiles[0], &profiles[1], &profiles[2]);

    // Below decks for a bonus (#315), easy goes only with a large margin over the water and
    // a short range, normal with a moderate one, and hard deeper, later and farther, keener.
    for knob in [
        "aim_error_deg",
        "edge_margin_m",
        "mistake_rate",
        "bonus_margin_m",
    ] {
        assert!(
            easy.get(knob) > normal.get(knob),
            "{knob}: easy over normal"
        );
        assert!(
            normal.get(knob) > hard.get(knob),
            "{knob}: normal over hard"
        );
    }

    for knob in [
        "brace_read",
        "charge_read",
        "lineup_weight",
        "king_of_hill_bias",
        "bonus_range_m",
        "bonus_weight",
    ] {
        assert!(
            easy.get(knob) < normal.get(knob),
            "{knob}: easy under normal"
        );
        assert!(
            normal.get(knob) < hard.get(knob),
            "{knob}: normal under hard"
        );
    }

    // A broken profile says what is wrong with it.
    let mut broken = (*normal.copy()).clone();
    broken.think_period = 0;
    broken.brace_read = 1.5;
    broken.hearing_m = -1.0;
    assert_eq!(
        broken.problems(),
        [
            "bot: think_period must be at least 1",
            "bot: brace_read must be within 0…1",
            "bot: hearing_m must not be negative",
        ]
    );
}

/// Every name Problems() checks the range of is a knob's, read and set by its name.
#[test]
fn every_checked_name_is_a_knob() {
    let normal = tier("normal");
    for &field in BotProfile::SHARES.iter().chain(BotProfile::NON_NEGATIVE) {
        let mut changed = normal.clone();
        let value = normal.get(field) + 0.25;
        changed.set(field, value);
        assert_eq!(changed.get(field), value, "{field} is read by its name");
    }

    assert_eq!(normal.get("aim_error_deg"), normal.aim_error_deg);
    assert_eq!(normal.get("bonus_margin_m"), normal.bonus_margin_m);
    assert_eq!(normal.get("hysteresis"), normal.hysteresis);
}

#[test]
#[should_panic(expected = "no knob of a bot's")]
fn a_name_that_is_no_knob_is_refused() {
    tier("normal").get("think_period");
}

/// Each knob out of its range is named, alone.
#[test]
fn each_knob_out_of_range_is_named() {
    let normal = tier("normal");
    for &field in BotProfile::SHARES {
        for wrong in [-0.1, 1.1] {
            let mut broken = normal.clone();
            broken.set(field, wrong);
            assert_eq!(
                broken.problems(),
                [format!("bot: {field} must be within 0…1")],
                "{field} at {wrong}"
            );
        }
    }

    for &field in BotProfile::NON_NEGATIVE {
        let mut broken = normal.clone();
        broken.set(field, -0.1);
        assert_eq!(
            broken.problems(),
            [format!("bot: {field} must not be negative")],
            "{field} at -0.1"
        );
    }

    let mut lonely = normal.clone();
    lonely.crowd_seats = 0;
    assert_eq!(lonely.problems(), ["bot: crowd_seats must be at least 1"]);
    let mut eager = normal.clone();
    eager.hunt_at_seats = -1;
    assert_eq!(
        eager.problems(),
        ["bot: hunt_at_seats must not be negative"]
    );
    let mut nowhere = normal.clone();
    nowhere.bonus_range_m = 0.0;
    assert_eq!(nowhere.problems(), ["bot: bonus_range_m must be positive"]);
    let mut hull_less = normal.clone();
    hull_less.bonus_range_hull_m = 0.0;
    assert_eq!(
        hull_less.problems(),
        ["bot: bonus_range_hull_m must be positive"]
    );
}

/// A tier's bonus range is its own on a hull no longer than the steamer's, to the bit, and
/// grows with her length on a longer one (#340). The C# reads the ships' lengths off their
/// structures; here the Titanic's length overall stands in for hers.
#[test]
fn the_bonus_range_grows_with_her_hull() {
    let titanic_length = 269.06;
    for name in tiers() {
        let profile = tier(&name);
        assert_eq!(profile.bonus_range(0.0), profile.bonus_range_m, "{name}");
        assert_eq!(
            profile.bonus_range(profile.bonus_range_hull_m),
            profile.bonus_range_m,
            "{name}"
        );
        let far = profile.bonus_range_m * titanic_length / profile.bonus_range_hull_m;
        assert!(
            (profile.bonus_range(titanic_length) - far).abs() <= 1e-6,
            "{name} on her"
        );
    }
}

/// A bot climbs out of a floor within climb_margin_m of the sea: a bonus margin under it would
/// send a bot into a room its climb takes it straight back out of.
#[test]
fn a_bonus_margin_is_no_less_than_the_climb_margin() {
    let normal = tier("normal");
    for name in tiers() {
        let profile = tier(&name);
        assert!(profile.bonus_margin_m >= profile.climb_margin_m, "{name}");
    }

    let mut reckless = normal.clone();
    reckless.bonus_margin_m = normal.climb_margin_m - 0.01;
    assert_eq!(
        reckless.problems(),
        ["bot: bonus_margin_m must be at least climb_margin_m"]
    );
    let mut level = normal.clone();
    level.bonus_margin_m = normal.climb_margin_m;
    assert!(level.problems().is_empty(), "as deep as its climb lets it");
}

/// A bot never goes for a bonus of a kind its tier leaves out of bonus_worth, so every tier
/// values every kind there is (Data/bonuses), and none at less than nothing.
#[test]
fn every_tier_values_every_kind_of_bonus() {
    let files = DataFiles::new(root());
    let mut names: Vec<String> = std::fs::read_dir(Path::new(&root()).join("bonuses"))
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .filter(|name| name.ends_with(".json"))
        .collect();
    names.sort();
    let kinds: Vec<_> = names
        .iter()
        .map(|name| {
            let relative = format!("bonuses/{name}");
            let mut kind =
                RulesLoaders::read_bonus_kind(&files.file(&relative).unwrap(), &relative).unwrap();
            kind.resource_path = relative;
            Arc::new(kind)
        })
        .collect();
    assert!(!kinds.is_empty(), "there are kinds of bonus");
    for name in tiers() {
        let profile = tier(&name);
        for kind in &kinds {
            assert!(profile.worth_of(kind) > 0.0, "{name}: {}", kind.title);
        }
    }

    let mut spiteful = tier("normal");
    spiteful.bonus_worth = vec![(Arc::clone(&kinds[0]), -1.0)];
    assert_eq!(
        spiteful.problems(),
        ["bot: bonus_worth must be of kinds there are, none negative"]
    );
}

/// The refuge reads what the bot has seen over a window of its own, and marks a zone down by
/// the water it saw rise there (BotRefuge): neither is ever nothing.
#[test]
fn the_refuge_reads_a_window_of_what_was_seen() {
    for name in tiers() {
        let profile = tier(&name);
        assert!(profile.refuge_window_s > 0.0, "{name}");
        assert!(profile.refuge_rise_s > 0.0, "{name}");
    }
}

/// A bot spars only while the ship is level: its whole spar margin with every deck dry, less as
/// they go under, none once spar_until of them are — and none at all for a spar_until of
/// nothing.
#[test]
fn the_spar_margin_fades_as_the_ship_goes_under() {
    for name in tiers() {
        let profile = tier(&name);
        let full = profile.spar_margin_m;
        let until = profile.spar_until;
        assert!(until > 0.0, "{name}");
        assert_eq!(profile.spar_margin(0.0, 0.0), full, "{name}: dry");
        assert!((profile.spar_margin(until * 0.5, 0.0) - (full * 0.5)).abs() <= 1e-9);
        assert_eq!(profile.spar_margin(until, 0.0), 0.0, "{name}");
        assert_eq!(profile.spar_margin(1.0, 0.0), 0.0, "{name}");
    }

    let mut never = tier("normal");
    never.spar_until = 0.0;
    assert_eq!(
        never.spar_margin(0.0, 0.0),
        0.0,
        "spar_until 0: it never spars"
    );
}

/// A bot spars only while the match is young too: the nearer of the two fades counts.
#[test]
fn the_spar_margin_fades_as_the_match_goes_on() {
    for name in tiers() {
        let profile = tier(&name);
        let full = profile.spar_margin_m;
        let spar_for = profile.spar_for_s;
        let near = |value: f64, expected: f64| (value - expected).abs() <= 1e-9;
        assert!(spar_for > 0.0, "{name}");
        assert!(near(profile.spar_margin(0.0, spar_for * 0.5), full * 0.5));
        assert_eq!(profile.spar_margin(0.0, spar_for), 0.0, "{name}");
        assert_eq!(profile.spar_margin(0.0, spar_for * 4.0), 0.0, "{name}");
        let under = profile.spar_until * 0.25;
        assert!(near(profile.spar_margin(under, spar_for * 0.5), full * 0.5));
        assert!(near(
            profile.spar_margin(profile.spar_until * 0.75, spar_for * 0.5),
            full * 0.25
        ));
        assert!(profile.hunt_at_seats >= 2, "{name}: the last two hunt");
    }
}

/// Past big_ship_zones a tier thinks every big_ship_think_period, twice its own (#410).
#[test]
fn bots_think_less_often_only_past_the_big_ship_zones() {
    for name in tiers() {
        let profile = Arc::new(tier(&name));
        assert_eq!(
            profile.big_ship_think_period,
            profile.think_period * 2,
            "{name}"
        );
        assert!(Arc::ptr_eq(
            &profile.for_ship(profile.big_ship_zones),
            &profile
        ));
        let big = profile.for_ship(profile.big_ship_zones + 1);
        assert_eq!(big.think_period, profile.big_ship_think_period, "{name}");
        assert_ne!(profile.think_period, big.think_period, "{name}");

        // The steamer's and the Small Titanic's bots think as ever.
        for ship in ["steamer", "small_titanic"] {
            let layout = Arc::new(common::deck::layout(ship));
            let surfaces = Shared::new(common::deck::surfaces(&layout));
            let zones =
                WalkGraph::new(layout, surfaces, Arc::new(common::deck::rules())).zone_count();
            assert!(
                Arc::ptr_eq(&profile.for_ship(zones), &profile),
                "{name} on {ship}'s {zones} zones"
            );
        }
    }
}
