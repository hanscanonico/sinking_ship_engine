//! C#'s SeatRulesTests: the rules as they stand for one seat (SeatRules, #309) — with empty
//! hands the brawl rules' own; holding a prop, its kind's carry costs; with a bonus, what its
//! kind gives (#316); and as a played match's snapshot shows them
//! (ASeatsRulesReadFromASnapshotFollow…).

mod common;

use common::matches;
use sim::bonus_kind::BonusKind;
use sim::brawl_rules::BrawlRules;
use sim::prop_kind::PropKind;
use sim::prop_kinds::PropKinds;
use sim::seat_rules::SeatRules;
use std::sync::Arc;

/// Brawl rules whose numbers here are none of brawl.json's, so that a seat's rules can only
/// have come from these.
fn rules() -> Arc<BrawlRules> {
    let mut rules = matches::rules();
    rules.jump_height = 0.8;
    rules.grip_angle_deg = 12.0;
    rules.stand_limit_deg = 30.0;
    rules.climb_reach = 0.5;
    rules.ladder_speed = 2.0;
    Arc::new(rules)
}

/// A kind a hand may hold that slows its holder to a walk, lets it brace and charge as said,
/// and keeps it afloat at a rate of the open water's cold, or not at all for 0.
fn kind(walk: f64, brace: bool, charge: bool, rate: f64) -> Arc<PropKind> {
    Arc::new(PropKind {
        holdable: true,
        carry_walk: walk,
        carry_brace: brace,
        carry_charge: charge,
        afloat: rate > 0.0,
        sea_cold_rate: if rate > 0.0 { rate } else { 0.5 },
        ..PropKind::default()
    })
}

/// A kind of bonus that gives a jump of so many metres, takes a share of a shove's
/// knockback, climbs out of the sea a reach and up a ladder so many times the rules' pace.
fn gives(jump: f64, share: f64, reach: f64, ladder: f64) -> Arc<BonusKind> {
    Arc::new(BonusKind {
        jump_height: jump,
        knockback_share: share,
        climb_reach: reach,
        ladder_speed_mult: ladder,
        ..matches::plain_kind()
    })
}

fn near(value: f64, expected: f64, what: &str) {
    assert!(
        (value - expected).abs() <= 1e-9,
        "{what}: {value} is not {expected}"
    );
}

fn of(
    rules: &Arc<BrawlRules>,
    held: Option<&Arc<PropKind>>,
    bonuses: &[Arc<BonusKind>],
) -> SeatRules {
    SeatRules::of(rules, held, Some(bonuses))
}

#[test]
fn empty_hands_play_by_the_shared_rules() {
    let seat = SeatRules::of(&rules(), None, None);
    assert_eq!(seat.jump_height, 0.8, "the rules' jump");
    assert_eq!(seat.grip_angle_deg, 12.0, "the rules' grip angle");
    assert_eq!(seat.stand_limit_deg, 30.0, "the rules' stand limit");
    assert_eq!(seat.knockback_share, 1.0, "a shove's whole knockback");
    assert_eq!(seat.climb_reach, 0.5, "the rules' climb reach");
    assert_eq!(seat.ladder_speed, 2.0, "the rules' ladder speed");
    assert_eq!(seat.walk_cap, f64::INFINITY, "no cap on its walk");
    assert!(seat.may_brace, "it may brace");
    assert!(seat.may_charge, "it may charge");
    assert_eq!(seat.sea_cold_rate, 1.0, "the open water's cold");
}

#[test]
fn a_held_prop_costs_what_its_kind_says() {
    let rules = rules();
    let ring = SeatRules::of(&rules, Some(&kind(3.0, false, false, 0.25)), None);
    assert_eq!(ring.walk_cap, 3.0, "its kind's walk");
    assert!(!ring.may_brace, "no brace");
    assert!(!ring.may_charge, "no charge");
    assert_eq!(ring.sea_cold_rate, 0.25, "kept afloat, the cold slower");
    let other = SeatRules::of(&rules, Some(&kind(2.5, true, true, 0.0)), None);
    assert_eq!(other.walk_cap, 2.5, "its kind's walk");
    assert!(other.may_brace, "a brace its kind allows");
    assert!(other.may_charge, "a charge its kind allows");
    assert_eq!(
        other.sea_cold_rate, 1.0,
        "not kept afloat: its sea_cold_rate counts for nothing"
    );
    for seat in [ring, other] {
        assert_eq!(
            [
                seat.jump_height,
                seat.grip_angle_deg,
                seat.stand_limit_deg,
                seat.knockback_share,
                seat.climb_reach,
                seat.ladder_speed,
            ],
            [0.8, 12.0, 30.0, 1.0, 0.5, 2.0],
            "the rest as with empty hands"
        );
    }
}

#[test]
fn a_seat_holding_her_lifebuoy_pays_its_carry_costs() {
    let lifebuoy = PropKinds::new(&matches::root())
        .named("lifebuoy")
        .expect("the lifebuoy");
    let seat = SeatRules::of(&Arc::new(matches::rules()), Some(&lifebuoy), None);
    assert_eq!(seat.walk_cap, lifebuoy.carry_walk);
    assert!(!seat.may_brace);
    assert!(!seat.may_charge);
    assert_eq!(seat.sea_cold_rate, lifebuoy.sea_cold_rate);
    assert!(seat.sea_cold_rate < 1.0, "slower than the open water");
}

#[test]
fn each_further_one_of_a_kind_gives_a_share_of_the_one_before() {
    let rules = rules();
    let gives = gives(1.4, 0.6, 1.1, 2.5);
    assert_eq!(
        gives.stack_share, 0.5,
        "half, unless its data says otherwise"
    );
    let two = of(&rules, None, &[Arc::clone(&gives), Arc::clone(&gives)]);
    near(two.jump_height, 1.7, "0.8 m and 0.6 m more, 1.5 times");
    near(two.knockback_share, 0.4, "1 less 0.4, 1.5 times");
    near(two.climb_reach, 1.4, "0.5 m and 0.6 m more, 1.5 times");
    near(two.ladder_speed, 6.5, "2 m/s and 3 m/s more, 1.5 times");
    let footing = Arc::new(BonusKind {
        grip_angle_deg: 16.0,
        stand_limit_deg: 34.0,
        ..matches::plain_kind()
    });
    let both = of(
        &rules,
        None,
        &[
            Arc::clone(&gives),
            Arc::clone(&footing),
            Arc::clone(&footing),
        ],
    );
    near(both.jump_height, 1.4, "one jump's");
    near(both.grip_angle_deg, 18.0, "12° and 4° more, 1.5 times");
    near(both.stand_limit_deg, 36.0, "30° and 4° more, 1.5 times");
    let whole = Arc::new(BonusKind {
        stack_share: 1.0,
        ..(*self::gives(1.4, 1.0, 0.0, 1.0)).clone()
    });
    let thrice = of(
        &rules,
        None,
        &[Arc::clone(&whole), Arc::clone(&whole), Arc::clone(&whole)],
    );
    near(
        thrice.jump_height,
        2.6,
        "the whole of it each time: 0.6 m thrice",
    );
}

#[test]
fn every_further_one_gives_more_and_none_passes_the_furthest() {
    let rules = rules();
    let gives = gives(1.4, 0.6, 1.1, 2.5);
    let most = SeatRules::at_most(
        &rules,
        &[
            Arc::clone(&gives),
            Arc::clone(&gives),
            Arc::new(matches::plain_kind()),
        ],
    );
    near(most.jump_height, 2.0, "0.8 m and 0.6 m more twice");
    near(most.knockback_share, 0.2, "1 less 0.4 twice");
    near(most.climb_reach, 1.7, "0.5 m and 0.6 m more twice");
    near(most.ladder_speed, 8.0, "2 m/s and 3 m/s more twice");
    assert_eq!(
        [most.grip_angle_deg, most.stand_limit_deg],
        [12.0, 30.0],
        "the slopes the rules'"
    );
    let mut held: Vec<Arc<BonusKind>> = Vec::new();
    let mut last = SeatRules::of(&rules, None, None);
    for count in 1..13 {
        held.push(Arc::clone(&gives));
        let seat = of(&rules, None, &held);
        assert!(seat.jump_height > last.jump_height, "{count} jump higher");
        assert!(
            seat.knockback_share < last.knockback_share,
            "{count} take less of a shove"
        );
        assert!(
            seat.ladder_speed > last.ladder_speed,
            "{count} climb faster"
        );
        assert!(
            seat.jump_height < most.jump_height,
            "{count}: short of the furthest"
        );
        assert!(
            seat.knockback_share > most.knockback_share,
            "{count}: short of the furthest"
        );
        last = seat;
    }

    assert_eq!(gives.next_share(0), 1.0, "the first, the whole of it");
    assert_eq!(gives.next_share(3), 0.125, "the fourth, an eighth");
}

#[test]
fn a_bonus_gives_its_taker_what_its_kind_sets() {
    let rules = rules();
    let seat = of(&rules, None, &[gives(1.4, 0.6, 1.1, 2.5)]);
    assert_eq!(
        [
            seat.jump_height,
            seat.knockback_share,
            seat.climb_reach,
            seat.ladder_speed
        ],
        [1.4, 0.6, 1.1, 5.0],
        "its kind's jump, share and reach, and 2.5 times the rules' 2 m/s up a ladder"
    );
    assert_eq!(
        [seat.grip_angle_deg, seat.stand_limit_deg],
        [12.0, 30.0],
        "the slopes the rules'"
    );
    assert_eq!(seat.walk_cap, f64::INFINITY, "empty hands");
    assert!(seat.may_brace, "empty hands");
    assert_eq!(seat.sea_cold_rate, 1.0, "empty hands");
    let none = of(&rules, None, &[Arc::new(matches::plain_kind())]);
    assert_eq!(
        [
            none.jump_height,
            none.knockback_share,
            none.climb_reach,
            none.ladder_speed
        ],
        [0.8, 1.0, 0.5, 2.0],
        "a kind that sets nothing: the rules' own"
    );
    let holding = of(
        &rules,
        Some(&kind(3.0, false, false, 0.25)),
        &[gives(1.4, 0.6, 1.1, 2.5)],
    );
    assert_eq!(
        holding.walk_cap, 3.0,
        "what the hands hold costs what it costs"
    );
    assert!(
        !holding.may_brace,
        "what the hands hold costs what it costs"
    );
    assert_eq!(
        holding.sea_cold_rate, 0.25,
        "what the hands hold costs what it costs"
    );
    assert_eq!(
        [holding.jump_height, holding.climb_reach],
        [1.4, 1.1],
        "and the bonus still gives"
    );
}

#[test]
fn a_bonus_gives_its_taker_the_slopes_its_kind_sets() {
    let rules = rules();

    // The kind's grip angle and stand limit, and the seat's.
    let cases = [
        [20.0, 40.0, 20.0, 40.0],
        [20.0, 0.0, 20.0, 30.0],
        [0.0, 40.0, 12.0, 40.0],
        [0.0, 0.0, 12.0, 30.0],
    ];
    for row in cases {
        let bonus = Arc::new(BonusKind {
            grip_angle_deg: row[0],
            stand_limit_deg: row[1],
            ..matches::plain_kind()
        });
        let what = format!("a kind of {}° and {}°", row[0], row[1]);
        for held in [None, Some(kind(3.0, false, false, 0.25))] {
            let seat = of(&rules, held.as_ref(), &[Arc::clone(&bonus)]);
            assert_eq!(
                [seat.grip_angle_deg, seat.stand_limit_deg],
                [row[2], row[3]],
                "{what}, holding {}",
                held.is_some()
            );
            assert_eq!(
                seat.walk_cap,
                if held.is_none() { f64::INFINITY } else { 3.0 },
                "{what}: the hands' cost"
            );
            assert_eq!(
                [seat.jump_height, seat.climb_reach],
                [0.8, 0.5],
                "{what}: the rest"
            );
        }
    }
}

#[test]
fn a_seats_rules_read_from_a_snapshot_follow_its_bonus() {
    let kinds = vec![Arc::new(matches::plain_kind()), gives(1.4, 0.6, 1.1, 2.5)];
    let bonus_rules = Arc::new(matches::bonus_rules_of(600.0, 45.0, 0.0, 2, Some(kinds)));
    let mut sim = common::sims::bonus_sim(Some((*bonus_rules).clone()), 2, None, None);
    let rules = Arc::clone(&sim.config.rules);
    let layout = Arc::clone(&sim.config.ship);
    sim.state.seats[1].bonuses = vec![1];
    let snapshot = sim.snapshot();
    let without = SeatRules::in_snapshot(&snapshot, 0, &layout, &rules, Some(&bonus_rules), None);
    let with = SeatRules::in_snapshot(&snapshot, 1, &layout, &rules, Some(&bonus_rules), None);
    assert_eq!(
        without.climb_reach, rules.climb_reach,
        "seat 0 has none: the rules' reach"
    );
    assert_eq!(
        [with.climb_reach, with.knockback_share],
        [1.1, 0.6],
        "seat 1's bonus gives"
    );
    let unplayed = SeatRules::in_snapshot(&snapshot, 1, &layout, &rules, None, None);
    assert_eq!(
        unplayed.climb_reach, rules.climb_reach,
        "a match without bonuses: none"
    );
}

/// A seat's rules as a snapshot shows them, for those that read a snapshot — the bots, the
/// HUD: by the prop it holds there, of those a hand may hold.
#[test]
fn a_seats_rules_read_from_a_snapshot_follow_what_it_holds() {
    let layout = common::deck::crated(
        vec![common::deck::lifebuoy(
            sim::vec3::Vec3::new(2.0, 0.0, 0.0),
            -1,
        )],
        None,
    );
    let mut sim = common::sims::sim(2, None, Some(layout));
    let rules = Arc::clone(&sim.config.rules);
    let layout = Arc::clone(&sim.config.ship);
    let holdable = sim::grab_reach::GrabReach::holdable_of(&layout);
    common::sims::hand(&mut sim, 1, 0);
    let snapshot = sim.snapshot();
    let bare = SeatRules::in_snapshot(&snapshot, 0, &layout, &rules, None, Some(&holdable));
    let holding = SeatRules::in_snapshot(&snapshot, 1, &layout, &rules, None, Some(&holdable));
    let ring = PropKinds::new(&matches::root())
        .named("lifebuoy")
        .expect("the ring's kind");
    assert_eq!(bare.walk_cap, f64::INFINITY, "seat 0's hands are empty");
    assert!(bare.may_brace);
    assert_eq!(holding.walk_cap, ring.carry_walk, "seat 1 holds the ring");
    assert!(!holding.may_brace);
    assert_eq!(holding.sea_cold_rate, ring.sea_cold_rate);
}

/// The last case of C#'s BonusRulesTests.AKindIsCheckedAsAnyNumberOfItASeatTakes, the one
/// that needs no match: a kind that sets no rule plays at any stack share within 0…1.
#[test]
fn a_kind_that_sets_no_rule_plays_at_any_stack_share_within_reach() {
    let mut plain = matches::plain_kind();
    for (share, plays) in [(1.0, true), (1.1, false), (-0.1, false)] {
        plain.stack_share = share;
        assert_eq!(
            plain.problems(None).is_empty(),
            plays,
            "a kind that sets no rule, at a stack share of {share}"
        );
    }
}
