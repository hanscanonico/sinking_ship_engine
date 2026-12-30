//! A file read twice is two objects here, so rules are compared by `MatchConfig::describe`.

use crate::common;

use common::{flooding, matches, sims};
use sim::bonus_kind::BonusKind;
use sim::bonus_rules::BonusRules;
use sim::brawl_rules::BrawlRules;
use sim::data::data_files::DataFiles;
use sim::data::rules_loaders::RulesLoaders;
use sim::match_args::MatchArgs;
use sim::match_config::MatchConfig;
use sim::vec3::Vec3;
use std::sync::Arc;

/// In RGB: far enough to read apart in a fight.
const MARKS_APART: f64 = 0.3;

fn loaded() -> BonusRules {
    RulesLoaders::read_bonus_rules(
        &flooding::file("rules/bonuses.json"),
        "rules/bonuses.json",
        Some(&DataFiles::new(matches::root())),
    )
    .unwrap_or_else(|error| panic!("{error}"))
}

fn default_config() -> MatchConfig {
    MatchConfig::from_rules(&matches::match_rules("default"), 1701, 0, "", None)
}

fn plays(config: &mut MatchConfig, kinds: Vec<Arc<BonusKind>>) -> bool {
    config.bonus_rules = Some(Arc::new(matches::bonus_rules_of(
        1.0,
        45.0,
        0.0,
        Some(kinds),
    )));
    config.problems().is_empty()
}

fn described<T: sim::describe::Describe>(value: &T) -> String {
    MatchConfig::describe(value)
}

#[test]
fn the_match_data_plays_twelve_kinds_on_the_default_bonus_rules() {
    let rules = loaded();
    let config = MatchConfig::from_rules(&matches::match_rules("default"), 1701, 0, "", None);
    assert_eq!(
        described(&**config.bonus_rules.as_ref().unwrap()),
        described(&rules),
        "the match data points at the bonus rules"
    );
    assert!(config.problems().is_empty(), "{:?}", config.problems());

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
            "Sure footing",
            "Sprint",
            "Slide tackle",
            "Brace kick",
            "Undertow",
            "Heavy hands",
            "Finder",
            "Tireless"
        ]
    );
    assert_eq!(rules.odds, vec![1.0; 12], "every one as likely");
    assert_eq!(
        [rules.first, rules.interval, rules.jitter],
        [8.0, 15.0, 5.0],
        "a steady supply from the first minute (ADR 0104)"
    );
    assert!(rules.deck_spots, "on her open decks too");
    assert_eq!(rules.below_per_seat, 0.5, "one below to two seats");
    let strong = [
        "Double life",
        "Steady",
        "Strong arms",
        "Sprint",
        "Heavy hands",
    ];
    let odds = titles.iter().zip(&rules.below_odds);
    let odds = odds.filter(|(title, _)| strong.contains(title));
    let odds: f64 = odds.map(|(_, odd)| odd).sum();
    let all: f64 = rules.below_odds.iter().sum();
    assert!(odds / all > 0.6, "mostly the strong ones: {odds} of {all}");
    assert_eq!(rules.knocked_loose, 1, "a landed shove knocks one loose");
    assert!(rules.drop_on_out, "a seat going out drops all");
    assert_eq!(rules.sea_least, 2, "a few afloat alongside her late");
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
}

/// Copies stack whole (ADR 0104), so every rule a kind sets may move one way only.
#[test]
fn a_kind_is_checked_as_any_number_of_it_a_seat_takes() {
    let mut config = default_config();
    assert_eq!(config.rules.jump_height, 0.9, "the brawl rules' jump");
    for (jump, expected) in [(1.8, true), (5.0, true), (0.5, false)] {
        let high = BonusKind {
            jump_height: jump,
            ..matches::plain_kind()
        };
        assert_eq!(
            plays(&mut config, vec![Arc::new(high)]),
            expected,
            "a {jump} m jump, any number of them"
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
    assert!(
        plays(&mut config, vec![one, other]),
        "two kinds of 1.5 m, stacked whole"
    );
    let slower = BonusKind {
        ladder_speed_mult: 0.5,
        ..matches::plain_kind()
    };
    assert!(
        !plays(&mut config, vec![Arc::new(slower)]),
        "a slower ladder, which copies would stop"
    );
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
        ("fewer than none below", |rules, _| {
            rules.below_per_seat = -0.5;
        }),
        ("no odds for those below", |rules, _| {
            rules.below_odds.clear();
        }),
        ("a spill past certain", |rules, _| rules.spill_pour = 1.5),
        ("spills of none", |rules, _| rules.spill_most = 0),
        ("a negative knock", |rules, _| rules.knocked_loose = -1),
        ("lost as it comes", |rules, _| rules.adrift_at = 0.0),
        ("afloat past the end", |rules, _| rules.sea_from = 1.5),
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
        rules.below_odds = vec![1.0];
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

/// ADR 0104, Q14: bodies thrown that fast are met in fine steps (ADR 0110).
#[test]
fn a_kind_may_give_a_speed_past_the_fastest_the_rules_move_anything() {
    let mut config = default_config();
    assert_eq!(
        config.rules.fastest_speed(),
        config.rules.charged_knockback,
        "a full charge's"
    );
    for (jump, ladder) in [(2.5, 1.0), (3.0, 1.0), (0.0, 7.0), (0.0, 8.0)] {
        let kind = BonusKind {
            jump_height: jump,
            ladder_speed_mult: ladder,
            ..matches::plain_kind()
        };
        assert!(
            plays(&mut config, vec![Arc::new(kind)]),
            "a {jump} m jump, ladders at {ladder} times the pace"
        );
    }
}

/// Both clamped at any face for a stack (SeatRules), past the brace's hold if they will.
#[test]
fn a_kinds_slopes_rise_from_the_brawl_rules_grip_no_faster_than_its_stand() {
    let mut config = default_config();
    let rules = Arc::clone(&config.rules);
    let hold = rules.brace_holds_to;
    let (grip, stand) = (rules.grip_angle_deg, rules.stand_limit_deg);

    // (grip angle, stand limit, plays)
    let cases = [
        (22.0, 45.0, true),
        (grip + 10.0, stand + 10.0, true),
        (grip + 11.0, stand + 10.0, false),
        (stand + 1.0, 0.0, false),
        (0.0, grip - 1.0, false),
        (0.0, stand - 1.0, false),
        (grip - 1.0, 0.0, false),
        (20.0, hold - 0.5, true),
        (20.0, hold, true),
        (20.0, 89.0, true),
        (-1.0, 0.0, false),
        (0.0, -1.0, false),
    ];
    for (grip, stand, expected) in cases {
        let kind = BonusKind {
            grip_angle_deg: grip,
            stand_limit_deg: stand,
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

    // A grip angle rising with no stand limit would pass the stand limit at some count.
    for (grip, stand, expected) in [
        (0.0, 0.0, true),
        (22.0, 0.0, false),
        (22.0, hold + 8.0, true),
        (0.0, hold - 0.5, false),
        (0.0, hold + 0.5, true),
    ] {
        let kind = BonusKind {
            grip_angle_deg: grip,
            stand_limit_deg: stand,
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
    let rules = matches::bonus_rules_of(1.0, 45.0, 0.0, None);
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
    let mut bigger = rules;
    let mut kind = (*bigger.kinds[0]).clone();
    kind.radius += 0.1;
    bigger.kinds[0] = Arc::new(kind);
    config.bonus_rules = Some(Arc::new(bigger));
    assert_ne!(config.data_hash(), with, "a kind's numbers");
    config.bonus_rules = None;
    assert_eq!(config.data_hash(), without, "none: as before bonuses came");
}
