//! C#'s BonusRulesTests (ported from the Godot tests/unit/core/test_bonus_rules.gd, test for
//! test). Bonus kinds and bonus rules (#307, #310, #316, #317) are data — data/bonuses/NAME.json,
//! and data/rules/bonuses.json, which the match data points at — checked with the match
//! (MatchConfig::problems) as the kinds of her props are: a kind's title and size, and what it
//! gives beside the brawl rules; the rules' kinds and their odds, their times and the most
//! aboard at once.
//!
//! Where the Godot game asks whether a match's bonus rules are the one resource a file, a file
//! read twice is two objects here, so they are asked whether they hold the same numbers
//! (`MatchConfig::describe`). The C#'s "a kind missing" break is left out: a Rust list never
//! holds none (the loader refuses a null item, docs/sim-architecture.md).

mod common;

use common::{flooding, matches, sims};
use sim::bonus_kind::BonusKind;
use sim::bonus_rules::BonusRules;
use sim::brawl_rules::BrawlRules;
use sim::data::data_files::DataFiles;
use sim::data::rules_loaders::RulesLoaders;
use sim::match_args::MatchArgs;
use sim::match_config::MatchConfig;
use sim::sim_math::SimMath;
use sim::vec3::Vec3;
use std::sync::Arc;

/// How far apart, in RGB, any two kinds' marks stand: far enough to read apart in a fight.
const MARKS_APART: f64 = 0.3;

fn loaded() -> BonusRules {
    RulesLoaders::read_bonus_rules(
        &flooding::file("rules/bonuses.json"),
        "rules/bonuses.json",
        Some(&DataFiles::new(matches::root())),
    )
    .unwrap_or_else(|error| panic!("{error}"))
}

/// The default match on seed 1701.
fn default_config() -> MatchConfig {
    MatchConfig::from_rules(&matches::match_rules("default"), 1701, 0, "", None)
}

/// Whether a match plays its bonus rules as one kind of bonus.
fn plays(config: &mut MatchConfig, kinds: Vec<Arc<BonusKind>>) -> bool {
    config.bonus_rules = Some(Arc::new(matches::bonus_rules_of(
        1.0,
        45.0,
        0.0,
        2,
        Some(kinds),
    )));
    config.problems().is_empty()
}

fn described<T: sim::match_config::Describe>(value: &T) -> String {
    MatchConfig::describe(value)
}

#[test]
fn the_match_data_plays_five_kinds_on_the_default_bonus_rules() {
    let rules = loaded();
    for name in ["default", "survival"] {
        let config = MatchConfig::from_rules(&matches::match_rules(name), 1701, 0, "", None);
        assert_eq!(
            described(&**config.bonus_rules.as_ref().unwrap()),
            described(&rules),
            "{name} points at the bonus rules"
        );
        assert!(
            config.problems().is_empty(),
            "{name}: {:?}",
            config.problems()
        );
    }

    let mut chosen = MatchArgs::parse::<&str>(&[]).choices.with_seed("7");
    let config = chosen
        .config(&matches::match_rules("default"), None)
        .expect("a match");
    assert_eq!(
        described(&**config.bonus_rules.as_ref().unwrap()),
        described(&rules),
        "the command line's match too"
    );
    let titles: Vec<&str> = rules.kinds.iter().map(|kind| kind.title.as_str()).collect();
    assert_eq!(
        titles,
        vec![
            "Double life",
            "High jump",
            "Steady",
            "Strong arms",
            "Sure footing"
        ]
    );
    assert_eq!(rules.odds, vec![1.0; 5], "every one as likely");
    assert_eq!(
        [rules.first, rules.interval, rules.jitter],
        [20.0, 45.0, 15.0]
    );
    assert_eq!(rules.most_aboard, 2);
    assert_eq!(
        described(&*rules.kinds[0]),
        described(&*matches::double_life())
    );
    for kind in &rules.kinds {
        assert!(
            kind.radius > 0.0,
            "{}: a size its model stays inside",
            kind.title
        );
        assert!(kind.height > 0.0, "{}", kind.title);
    }
}

#[test]
fn each_kind_gives_its_own_edge_and_leaves_the_rest_as_it_is() {
    let rules = loaded();
    let gives = |title: &str| -> (bool, [f64; 6]) {
        let kind = rules
            .kinds
            .iter()
            .find(|kind| kind.title == title)
            .expect(title);
        (
            kind.spare_meter,
            [
                kind.jump_height,
                kind.grip_angle_deg,
                kind.stand_limit_deg,
                kind.knockback_share,
                kind.climb_reach,
                kind.ladder_speed_mult,
            ],
        )
    };
    assert_eq!(gives("Double life"), (true, [0.0, 0.0, 0.0, 1.0, 0.0, 1.0]));
    assert_eq!(gives("High jump"), (false, [1.5, 0.0, 0.0, 1.0, 0.0, 1.0]));
    assert_eq!(gives("Steady"), (false, [0.0, 0.0, 0.0, 0.75, 0.0, 1.0]));
    assert_eq!(
        gives("Strong arms"),
        (false, [0.0, 0.0, 0.0, 1.0, 1.2, 1.5])
    );
    assert_eq!(
        gives("Sure footing"),
        (false, [0.0, 22.0, 44.0, 1.0, 0.0, 1.0])
    );
    for kind in &rules.kinds {
        let share = if kind.spare_meter { 1.0 } else { 0.5 };
        assert_eq!(kind.stack_share, share, "{}", kind.title);
    }
}

#[test]
fn a_kind_is_checked_as_any_number_of_it_a_seat_takes() {
    let mut config = default_config();
    assert_eq!(config.rules.jump_height, 0.9, "the brawl rules' jump");
    for (share, expected) in [(0.0, true), (0.5, true), (2.0 / 3.0, false), (1.0, false)] {
        let high = BonusKind {
            jump_height: 1.8,
            stack_share: share,
            ..matches::plain_kind()
        };
        assert_eq!(
            plays(&mut config, vec![Arc::new(high)]),
            expected,
            "a 1.8 m jump, each further one {share} of the last"
        );
    }

    let one = Arc::new(BonusKind {
        jump_height: 1.5,
        ..matches::plain_kind()
    });
    let other = Arc::new(BonusKind {
        title: "Other".into(),
        ..(*one.copy()).clone()
    });
    for (playing, expected) in [(vec![Arc::clone(&one)], true), (vec![one, other], false)] {
        let count = playing.len();
        assert_eq!(
            plays(&mut config, playing),
            expected,
            "{count} kinds of 1.5 m, any number"
        );
    }

    let mut plain = matches::plain_kind();
    for (share, expected) in [(1.0, true), (1.1, false), (-0.1, false)] {
        plain.stack_share = share;
        assert_eq!(
            plain.problems(None).is_empty(),
            expected,
            "a kind that sets no rule, at a stack share of {share}"
        );
    }
}

#[test]
fn every_kind_is_marked_in_a_colour_of_its_own() {
    let kinds = loaded().kinds;
    for one in 0..kinds.len() {
        for other in one + 1..kinds.len() {
            let a = kinds[one].mark;
            let b = kinds[other].mark;
            let apart = Vec3::new(a.x - b.x, a.y - b.y, a.z - b.z).length();
            assert!(
                apart > MARKS_APART,
                "{} and {}",
                kinds[one].title,
                kinds[other].title
            );
        }
    }
}

type Break = fn(&mut BonusRules, &mut BonusKind);

#[test]
fn a_match_is_checked_for_its_bonus_rules_and_kinds() {
    let breaks: Vec<(&str, Break)> = vec![
        ("no title", |_, kind| kind.title = " ".into()),
        ("no size", |_, kind| kind.radius = 0.0),
        ("no height", |_, kind| kind.height = -0.1),
        ("no kinds", |rules, _| rules.kinds.clear()),
        ("odds for none", |rules, _| rules.odds = vec![1.0, 1.0]),
        ("odds of nothing", |rules, _| rules.odds[0] = 0.0),
        ("negative odds", |rules, _| rules.odds[0] = -1.0),
        ("before the start", |rules, _| rules.first = -1.0),
        ("no interval", |rules, _| rules.interval = 0.0),
        ("jitter past it", |rules, _| rules.jitter = rules.interval),
        ("negative jitter", |rules, _| rules.jitter = -1.0),
        ("none aboard", |rules, _| rules.most_aboard = 0),
        ("a share past whole", |_, kind| kind.knockback_share = 1.5),
        ("a negative share", |_, kind| kind.knockback_share = -0.1),
        ("a negative jump", |_, kind| kind.jump_height = -1.0),
        ("a negative reach", |_, kind| kind.climb_reach = -0.5),
        ("no ladder pace", |_, kind| kind.ladder_speed_mult = 0.0),
        ("a reach under theirs", |_, kind| kind.climb_reach = 0.5),
    ];
    for (what, how) in breaks {
        let mut config = default_config();
        let mut rules = (*config.bonus_rules.as_ref().unwrap().copy()).clone();
        let mut kind = (*matches::double_life().copy()).clone();
        rules.kinds = vec![Arc::new(kind.clone())];
        rules.odds = vec![1.0];
        config.bonus_rules = Some(Arc::new(rules.clone()));
        assert!(config.problems().is_empty(), "{what}: whole before it");
        how(&mut rules, &mut kind);
        if !rules.kinds.is_empty() {
            rules.kinds[0] = Arc::new(kind);
        }

        config.bonus_rules = Some(Arc::new(rules));
        assert!(!config.problems().is_empty(), "{what}");
    }

    let mut off = default_config();
    off.bonus_rules = None;
    assert!(
        off.problems().is_empty(),
        "a match without bonuses has none to check"
    );
}

#[test]
fn no_speed_a_kind_gives_reaches_the_fastest_the_rules_move_anything() {
    let mut config = default_config();
    assert_eq!(
        config.rules.fastest_speed(),
        config.rules.charged_knockback,
        "a full charge's"
    );
    for (jump, ladder, expected) in [
        (2.5, 1.0, true),
        (3.0, 1.0, false),
        (0.0, 7.0, true),
        (0.0, 8.0, false),
    ] {
        let kind = BonusKind {
            jump_height: jump,
            ladder_speed_mult: ladder,
            stack_share: 0.0,
            ..matches::plain_kind()
        };
        assert_eq!(
            plays(&mut config, vec![Arc::new(kind)]),
            expected,
            "a {jump} m jump, ladders at {ladder} times the pace"
        );
    }
}

#[test]
fn a_kinds_slopes_rise_from_its_grip_angle_to_under_the_braces_hold() {
    let mut config = default_config();
    let rules = Arc::clone(&config.rules);
    let hold = rules.brace_holds_to;

    // Where the deck's pull comes to slide_friction: no grip angle may stand under it.
    let pull = SimMath::rad_to_deg(SimMath::asin(rules.slide_friction / rules.gravity));

    // A grip angle, a stand limit, and whether a kind giving them plays.
    let cases = [
        (22.0, 45.0, true),
        (30.0, 30.0, true),
        (rules.stand_limit_deg + 1.0, 0.0, false),
        (0.0, rules.grip_angle_deg - 1.0, false),
        (20.0, hold - 0.5, true),
        (20.0, hold, false),
        (pull + 0.5, 0.0, true),
        (pull - 0.5, 0.0, false),
        (-1.0, 0.0, false),
        (0.0, -1.0, false),
    ];
    for (grip, stand, expected) in cases {
        let kind = BonusKind {
            grip_angle_deg: grip,
            stand_limit_deg: stand,
            stack_share: 0.0,
            ..matches::plain_kind()
        };
        assert_eq!(
            plays(&mut config, vec![Arc::new(kind)]),
            expected,
            "a {grip}° grip angle, a {stand}° stand limit"
        );
    }
}

#[test]
fn a_kind_answers_only_for_the_slopes_it_sets() {
    let mut config = default_config();
    let mut flat: BrawlRules = (*config.rules).clone();
    flat.grip_angle_deg = flat.stand_limit_deg + 1.0;
    let flat = Arc::new(flat);
    assert!(
        !flat.problems().is_empty(),
        "out of order: the brawl rules' problem"
    );
    assert!(
        matches::plain_kind().problems(Some(&flat)).is_empty(),
        "not the kind's"
    );
    let mut steep: BrawlRules = (*config.rules).clone();
    steep.stand_limit_deg = steep.brace_holds_to;
    assert!(
        steep.problems().is_empty(),
        "the brawl rules may stand to their hold"
    );
    let hold = steep.brace_holds_to;
    config.rules = Arc::new(steep);

    // A grip angle, a stand limit, and whether a kind giving them plays.
    for (grip, stand, expected) in [
        (0.0, 0.0, true),
        (22.0, 0.0, true),
        (0.0, hold - 0.5, true),
        (0.0, hold, false),
    ] {
        let kind = BonusKind {
            grip_angle_deg: grip,
            stand_limit_deg: stand,
            stack_share: 0.0,
            ..matches::plain_kind()
        };
        assert_eq!(
            plays(&mut config, vec![Arc::new(kind)]),
            expected,
            "a {grip}° grip angle, a {stand}° stand limit"
        );
    }
}

#[test]
fn the_bonus_rules_and_their_kinds_are_in_the_data_hash() {
    let mut config = sims::config(1, None, 1701, Some(sims::below_decks(1)));
    let without = config.data_hash();
    let rules = matches::bonus_rules_of(1.0, 45.0, 0.0, 2, None);
    config.bonus_rules = Some(Arc::new(rules.clone()));
    let with = config.data_hash();
    assert_ne!(with, without, "bonuses or none");
    let mut changed = rules.clone();
    changed.interval += 1.0;
    config.bonus_rules = Some(Arc::new(changed.clone()));
    assert_ne!(config.data_hash(), with, "the rules' numbers");
    changed.interval -= 1.0;
    config.bonus_rules = Some(Arc::new(changed));
    assert_eq!(config.data_hash(), with, "and its own again");
    let mut bigger = rules.clone();
    let mut kind = (*bigger.kinds[0]).clone();
    kind.radius += 0.1;
    bigger.kinds[0] = Arc::new(kind);
    config.bonus_rules = Some(Arc::new(bigger));
    assert_ne!(config.data_hash(), with, "a kind's numbers");
    config.bonus_rules = None;
    assert_eq!(config.data_hash(), without, "none: as before bonuses came");
}
