//! C#'s BonusRulesTests whose checks are a kind's beside the brawl rules: each asks whether a
//! match on the default rules plays one kind of bonus (MatchConfig.Problems). Until P2's
//! MatchConfig lands they ask the part of it that answers for the bonuses — the bonus rules'
//! own problems beside the match's brawl rules (BonusRules.Problems) — of the default brawl
//! rules, which the default match plays. The cases that need a MatchConfig, the loaded bonus
//! rules or the data hash wait for P2.

mod common;

use common::matches;
use sim::bonus_kind::BonusKind;
use sim::brawl_rules::BrawlRules;
use sim::sim_math::SimMath;
use std::sync::Arc;

/// Whether a match on rules plays one kind of bonus, as the only kind of its bonus rules.
fn plays(rules: &Arc<BrawlRules>, kind: BonusKind) -> bool {
    let bonus_rules = matches::bonus_rules_of(1.0, 45.0, 0.0, 2, Some(vec![Arc::new(kind)]));
    bonus_rules.problems(Some(rules)).is_empty()
}

fn rules() -> Arc<BrawlRules> {
    Arc::new(matches::rules())
}

#[test]
fn a_kind_is_checked_as_any_number_of_it_a_seat_takes() {
    let rules = rules();
    assert_eq!(rules.jump_height, 0.9, "the brawl rules' jump");
    for (share, expected) in [(0.0, true), (0.5, true), (2.0 / 3.0, false), (1.0, false)] {
        let high = BonusKind {
            jump_height: 1.8,
            stack_share: share,
            ..matches::plain_kind()
        };
        assert_eq!(
            plays(&rules, high),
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
        let bonus_rules = matches::bonus_rules_of(1.0, 45.0, 0.0, 2, Some(playing));
        assert_eq!(
            bonus_rules.problems(Some(&rules)).is_empty(),
            expected,
            "{count} kinds of 1.5 m, any number"
        );
    }
}

#[test]
fn no_speed_a_kind_gives_reaches_the_fastest_the_rules_move_anything() {
    let rules = rules();
    assert_eq!(
        rules.fastest_speed(),
        rules.charged_knockback,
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
            plays(&rules, kind),
            expected,
            "a {jump} m jump, ladders at {ladder} times the pace"
        );
    }
}

#[test]
fn a_kinds_slopes_rise_from_its_grip_angle_to_under_the_braces_hold() {
    let rules = rules();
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
            plays(&rules, kind),
            expected,
            "a {grip}° grip angle, a {stand}° stand limit"
        );
    }
}

#[test]
fn a_kind_answers_only_for_the_slopes_it_sets() {
    let mut flat = matches::rules();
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
    let mut steep = matches::rules();
    steep.stand_limit_deg = steep.brace_holds_to;
    let steep = Arc::new(steep);
    assert!(
        steep.problems().is_empty(),
        "the brawl rules may stand to their hold"
    );
    let hold = steep.brace_holds_to;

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
            plays(&steep, kind),
            expected,
            "a {grip}° grip angle, a {stand}° stand limit"
        );
    }
}
