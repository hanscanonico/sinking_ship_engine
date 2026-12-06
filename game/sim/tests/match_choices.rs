//! The C# `MatchChoicesTests` (ported from the Godot tests/unit/core/test_match_choices.gd):
//! what a player picks before a match, from the menu or the command line, answering for itself
//! against the match rules — its problems, and the config it makes. Where the C# holds a
//! config's ship, scenario or hit to the same file read anew, number for number
//! (`MatchConfig::describe`), so does this.

mod common;

use std::sync::Arc;

use common::{matches, sims, sinking};
use sim::bonus_rules::BonusRules;
use sim::match_args::{MatchArgs, RunMatch};
use sim::match_choices::MatchChoices;
use sim::match_config::{Describe, MatchConfig};
use sim::match_rules::{MatchGoal, MatchRules};
use sim::match_sim::MatchSim;
use sim::ship_layout::ShipLayout;
use sim::sim_event::EventKind;
use sim::sink_scenario::SinkScenario;
use sim::sinking::iceberg_hit::IcebergHit;
use sim::ticks::Ticks;

fn fixture_root() -> String {
    sinking::fixture_root().to_string_lossy().replace('\\', "/")
}

fn hits(name: &str) -> String {
    format!("{}/sinking/hits/{name}.json", fixture_root())
}

fn steamer_sea() -> String {
    format!(
        "{}/sinking/steamer_open_sea.json",
        matches::root().replace('\\', "/")
    )
}

/// The command line's choices: flags as `make match` passes them.
fn cli(flags: &[&str]) -> MatchChoices {
    let mut args = MatchArgs::parse(flags);
    args.choices.fixtures = sinking::fixture_root().to_string_lossy().into_owned();
    RunMatch::choices(&args)
}

/// The menu's choices, as its Play hands them on: every picker set.
fn menu(
    ship: &str,
    seats: i32,
    seed_text: &str,
    fast: bool,
    survival: bool,
    tier: &str,
) -> MatchChoices {
    let mut choices = MatchChoices::new();
    choices.ship = ship.into();
    choices.seats = seats;
    choices.bot_tier = tier.into();
    choices.seed_text = seed_text.into();
    choices.fast = fast;
    choices.goal = if survival {
        "survival"
    } else {
        "last_standing"
    }
    .into();
    choices
}

fn menu_of(ship: &str, seats: i32, seed_text: &str) -> MatchChoices {
    menu(ship, seats, seed_text, false, false, "normal")
}

/// Choices with Bonuses unticked: the plain brawl.
fn plain(mut choices: MatchChoices) -> MatchChoices {
    choices.bonuses = false;
    choices
}

fn rules(name: &str) -> Arc<MatchRules> {
    matches::match_rules(name)
}

/// What a case expects of one field of a config (C#'s `object?`, by its Godot path).
enum Field {
    Seed(i64),
    Seats(i32),
    BotTier(&'static str),
    Humans(i32),
    Ship(ShipLayout),
    Scenario(SinkScenario),
    Goal(MatchGoal),
    CountdownTicks(i32),
    Bonus(Option<BonusRules>),
    Hit(IcebergHit),
    Clock(f64),
}

fn described<T: Describe>(value: &T) -> String {
    MatchConfig::describe(value)
}

/// Whether a config's field is what was expected: equal numbers and names, or data that
/// describes the same.
fn alike(config: &MatchConfig, field: &Field) -> bool {
    match field {
        Field::Seed(seed) => config.match_seed == *seed,
        Field::Seats(seats) => config.seats == *seats,
        Field::BotTier(tier) => config.bot_tier == *tier,
        Field::Humans(humans) => config.humans == *humans,
        Field::Ship(ship) => described(&*config.ship) == described(ship),
        Field::Scenario(scenario) => described(&*config.scenario) == described(scenario),
        Field::Goal(goal) => config.goal == *goal,
        Field::CountdownTicks(ticks) => config.countdown_ticks == *ticks,
        Field::Bonus(bonus) => match (&config.bonus_rules, bonus) {
            (None, None) => true,
            (Some(got), Some(want)) => described(&**got) == described(want),
            _ => false,
        },
        Field::Hit(hit) => config
            .scenario
            .explicit_hit
            .as_ref()
            .is_some_and(|got| described(&**got) == described(hit)),
        Field::Clock(clock) => config.scenario.clock == *clock,
    }
}

struct Case {
    what: String,
    choices: MatchChoices,
    rules: Arc<MatchRules>,
    expected: Vec<Field>,
}

fn case(what: &str, choices: MatchChoices, rules: &Arc<MatchRules>, expected: Vec<Field>) -> Case {
    Case {
        what: what.into(),
        choices,
        rules: Arc::clone(rules),
        expected,
    }
}

#[test]
fn choices_make_configs() {
    let standard = rules("default");
    let survival = rules("survival");
    let fleet = sinking::fleet();
    let steamer = || sinking::layout("steamer");
    let trawler = || sinking::layout("trawler");
    let steamer_sea = || sinking::scenario("steamer_open_sea");
    let bonus_rules = || Some((**standard.bonus_rules.as_ref().unwrap()).clone());
    let mut cases = vec![
        case(
            "the command line, nothing named: the data's, on seed 1701",
            cli(&[]),
            &standard,
            vec![
                Field::Seed(1701),
                Field::Seats(8),
                Field::BotTier("normal"),
                Field::Humans(1),
                Field::Ship(steamer()),
                Field::Scenario(steamer_sea()),
                Field::Goal(MatchGoal::LastStanding),
                Field::CountdownTicks(Ticks::from_seconds(3.0)),
                Field::Bonus(bonus_rules()),
            ],
        ),
        case(
            "the command line's seed, seats and ship",
            cli(&["--seed=7", "--seats=4", "--ship=trawler"]),
            &standard,
            vec![
                Field::Seed(7),
                Field::Seats(4),
                Field::Ship(trawler()),
                Field::Scenario(sinking::scenario("trawler_open_sea")),
            ],
        ),
        case(
            "a scenario names her ship",
            cli(&["--scenario=steamer_coast"]),
            &standard,
            vec![
                Field::Ship(steamer()),
                Field::Scenario(sinking::scenario("steamer_coast")),
            ],
        ),
        case(
            "a test-only hull plays by name in her ship's sea",
            cli(&["--ship=steamer_weak"]),
            &standard,
            vec![
                Field::Ship(fleet.layout("steamer_weak").unwrap().unwrap()),
                Field::Scenario(steamer_sea()),
            ],
        ),
        case(
            "a hit by path",
            cli(&[&format!("--hit={}", hits("fast"))]),
            &standard,
            vec![Field::Hit(sinking::hit("fast")), Field::Clock(1.0)],
        ),
        case(
            "a hit by name is hers first",
            cli(&["--ship=titanic", "--hit=fast"]),
            &standard,
            vec![Field::Hit(sinking::hit("titanic_fast"))],
        ),
        case(
            "a test-only hull's own hit",
            cli(&["--ship=titanic_britannic", "--hit=mine"]),
            &standard,
            vec![Field::Hit(sinking::hit("titanic_britannic_mine"))],
        ),
        case(
            "else her ship's",
            cli(&["--ship=titanic_olympic_1913", "--hit=night"]),
            &standard,
            vec![Field::Hit(sinking::hit("titanic_night"))],
        ),
        case(
            "else any ship's",
            cli(&["--hit=fast"]),
            &standard,
            vec![Field::Hit(sinking::hit("fast"))],
        ),
        case(
            "the command line's fast pace, with a hit",
            cli(&["--fast", "--hit=fast"]),
            &standard,
            vec![Field::Clock(2.0), Field::Hit(sinking::hit("fast"))],
        ),
        case(
            "the command line's goal",
            cli(&["--goal=survival"]),
            &standard,
            vec![Field::Goal(MatchGoal::Survival)],
        ),
        case(
            "no goal named plays the data's",
            cli(&[]),
            &survival,
            vec![Field::Goal(MatchGoal::Survival)],
        ),
        case(
            "a goal named over the data's",
            cli(&["--goal=last_standing"]),
            &survival,
            vec![Field::Goal(MatchGoal::LastStanding)],
        ),
        case(
            "the command line's bonuses off, in survival too",
            cli(&["--bonuses=0", "--goal=survival"]),
            &standard,
            vec![Field::Bonus(None), Field::Goal(MatchGoal::Survival)],
        ),
        case(
            "the command line's bonuses named on: the data's",
            cli(&["--bonuses"]),
            &standard,
            vec![Field::Bonus(bonus_rules())],
        ),
        case(
            "the menu's seed, seats and tier",
            menu("steamer", 5, " 1701 ", false, false, "hard"),
            &standard,
            vec![
                Field::Seed(1701),
                Field::Seats(5),
                Field::BotTier("hard"),
                Field::Humans(1),
                Field::Ship(steamer()),
                Field::Scenario(steamer_sea()),
                Field::Goal(MatchGoal::LastStanding),
            ],
        ),
        case(
            "the menu's lone seat: you alone, no bots",
            menu_of("steamer", 1, "1"),
            &standard,
            vec![Field::Seats(1), Field::Humans(1)],
        ),
        case(
            "the menu's Fast sinking on any ship",
            menu("trawler", 6, "1", true, false, "normal"),
            &standard,
            vec![Field::Clock(2.0), Field::Ship(trawler())],
        ),
        case(
            "the menu's Survival",
            menu("steamer", 8, "1", false, true, "normal"),
            &standard,
            vec![Field::Goal(MatchGoal::Survival)],
        ),
        case(
            "the menu's Survival unticked over the data's",
            menu_of("steamer", 8, "1"),
            &survival,
            vec![Field::Goal(MatchGoal::LastStanding)],
        ),
        case(
            "the menu's Bonuses ticked: the data's bonus rules",
            menu_of("trawler", 6, "1"),
            &standard,
            vec![Field::Bonus(bonus_rules())],
        ),
        case(
            "the menu's Bonuses unticked: none",
            plain(menu_of("steamer", 8, "1")),
            &standard,
            vec![Field::Bonus(None)],
        ),
        case(
            "the menu's Bonuses unticked in a fast survival",
            plain(menu("steamer", 8, "1", true, true, "normal")),
            &survival,
            vec![
                Field::Bonus(None),
                Field::Goal(MatchGoal::Survival),
                Field::Clock(2.0),
            ],
        ),
    ];
    for ship_name in fleet.names() {
        let layout = fleet.layout(&ship_name).unwrap().unwrap();
        for seats in [layout.min_seats, layout.max_seats] {
            cases.push(case(
                &format!("the menu's {ship_name}, {seats} seats"),
                menu_of(&ship_name, seats, ""),
                &standard,
                vec![Field::Seats(seats), Field::Ship(layout.clone())],
            ));
        }
    }

    for mut tried in cases {
        let what = &tried.what;
        assert!(
            tried.choices.problems(&tried.rules).is_empty(),
            "{what}: no problem"
        );
        let mut drawn = if tried.choices.seed_text.is_empty() {
            tried.choices.with_seed("1")
        } else {
            tried.choices.clone()
        };
        let config = drawn.config(&tried.rules, None).expect(what);
        assert!(
            config.problems().is_empty(),
            "{what}: the match can start: {:?}",
            config.problems()
        );
        for (index, field) in tried.expected.iter().enumerate() {
            assert!(alike(&config, field), "{what}: field {index}");
        }
    }
}

#[test]
fn choices_name_their_problems() {
    let standard = rules("default");
    let mut narrow = (*rules("default")).clone();
    let mut ship = (**narrow.ship.as_ref().unwrap()).clone();
    ship.min_seats = 6;
    ship.max_seats = 6;
    narrow.ship = Some(Arc::new(ship));
    let narrow = Arc::new(narrow);
    let fleet = sinking::fleet();
    let none_hit = format!("--hit={}", hits("none"));
    let sea_hit = format!("--hit={}", steamer_sea());
    let mut cases: Vec<(String, MatchChoices, Arc<MatchRules>, Vec<String>)> = vec![
        (
            "a ship the fleet has not",
            cli(&["--ship=ark"]),
            &standard,
            vec!["no ship called ark"],
        ),
        (
            "the menu's too",
            menu_of("ark", 6, ""),
            &standard,
            vec!["no ship called ark"],
        ),
        (
            "a scenario not hers",
            cli(&["--ship=trawler", "--scenario=steamer_coast"]),
            &standard,
            vec!["steamer_coast is no scenario of trawler"],
        ),
        (
            "a hit that is not there",
            cli(&[&none_hit]),
            &standard,
            vec!["none.json is not an IcebergHit"],
        ),
        (
            "a hit no fixture is called",
            cli(&["--hit=iceberg"]),
            &standard,
            vec!["iceberg is not"],
        ),
        (
            "a resource that is no hit",
            cli(&[&sea_hit]),
            &standard,
            vec!["steamer_open_sea.json is not an IcebergHit"],
        ),
        (
            "a goal there is not",
            cli(&["--goal=tag"]),
            &standard,
            vec!["tag is no goal"],
        ),
        (
            "a seed that is no number",
            cli(&["--seed=abc"]),
            &standard,
            vec!["abc is not a whole number"],
        ),
        (
            "a negative seed",
            cli(&["--seed=-3"]),
            &standard,
            vec!["-3 is not a whole number"],
        ),
        (
            "the menu's seed alike",
            menu_of("steamer", 5, "sixty"),
            &standard,
            vec!["sixty is not a whole number"],
        ),
        (
            "too many seats for her",
            cli(&["--seats=9"]),
            &standard,
            vec!["steamer takes 1 to 8 seats, not 9"],
        ),
        (
            "the bounds are the ship's data",
            cli(&["--seats=5"]),
            &narrow,
            vec!["takes 6 to 6 seats, not 5"],
        ),
        (
            "every problem at once",
            cli(&["--ship=ark", "--seed=x", "--goal=tag"]),
            &standard,
            vec![
                "no ship called ark",
                "tag is no goal",
                "x is not a whole number",
            ],
        ),
    ]
    .into_iter()
    .map(|(what, choices, rules, said)| {
        (
            what.to_string(),
            choices,
            Arc::clone(rules),
            said.into_iter().map(str::to_string).collect(),
        )
    })
    .collect();
    for ship_name in fleet.names() {
        let layout = fleet.layout(&ship_name).unwrap().unwrap();
        cases.push((
            format!("the menu's {ship_name}, one seat over"),
            menu_of(&ship_name, layout.max_seats + 1, ""),
            Arc::clone(&standard),
            vec![format!("{ship_name} takes")],
        ));
    }

    for (what, mut choices, rules, said) in cases {
        let problems = choices.problems(&rules);
        assert_eq!(
            problems.len(),
            said.len(),
            "{what}: {}",
            problems.join("; ")
        );
        for (problem, says) in problems.iter().zip(&said) {
            assert!(problem.contains(says.as_str()), "{what}: {problem}");
        }
    }
}

#[test]
fn a_blank_seed_is_no_problem_but_makes_no_config() {
    let standard = rules("default");
    let mut blank = menu_of("steamer", 8, "  ");
    assert!(
        blank.problems(&standard).is_empty(),
        "a blank seed is one to draw"
    );
    assert!(
        blank.config(&standard, None).is_none(),
        "it never draws one itself"
    );
    assert!(
        cli(&["--seed=abc"]).config(&standard, None).is_none(),
        "nor makes a config past a problem"
    );
}

#[test]
fn the_same_choices_make_the_same_match() {
    let standard = rules("default");
    let mut choices = cli(&["--ship=trawler", "--fast", "--hit=light", "--seed=12"]);
    let first = choices.config(&standard, None).unwrap();
    let again = choices.config(&standard, None).unwrap();
    assert_eq!(again.match_seed, first.match_seed);
    assert_eq!(again.data_hash(), first.data_hash());
    assert_eq!(
        MatchConfig::from_rules(&rules("default"), 1701, 0, "", None).data_hash(),
        cli(&[]).config(&standard, None).unwrap().data_hash(),
        "the command line's default is the rules' own match"
    );
}

/// The data hash covers the bonus rules and their kinds whenever bonuses are on (#314); off,
/// the match plays none of them and hashes as one did before bonuses came.
#[test]
fn the_data_hash_covers_the_bonuses_when_they_are_on() {
    let standard = rules("default");
    type Change = fn(&mut BonusRules);
    let changes: Vec<(&str, Change)> = vec![
        ("their numbers", |rules| rules.interval += 1.0),
        ("a kind's", |rules| {
            Arc::make_mut(&mut rules.kinds[0]).radius += 0.1;
        }),
    ];
    let mut on = cli(&[]);
    let mut off = cli(&["--bonuses=0"]);
    for (what, change) in changes {
        let mut changed = standard.copy();
        let mut bonus = matches::bonus_rules_copy(standard.bonus_rules.as_ref().unwrap());
        change(&mut bonus);
        changed.bonus_rules = Some(Arc::new(bonus));
        let changed = Arc::new(changed);
        let hashed = on.config(&changed, None).unwrap().data_hash();
        assert_ne!(
            hashed,
            on.config(&standard, None).unwrap().data_hash(),
            "on: {what}"
        );
        let hashed = off.config(&changed, None).unwrap().data_hash();
        assert_eq!(
            hashed,
            off.config(&standard, None).unwrap().data_hash(),
            "off: {what}"
        );
    }

    let mut before = MatchConfig::from_rules(&rules("default"), 1701, 0, "", None);
    before.bonus_rules = None;
    assert_eq!(
        off.config(&standard, None).unwrap().data_hash(),
        before.data_hash(),
        "off: as before bonuses came"
    );
}

/// Bonuses are a choice, on by default (#314): off, a match has none at all, in either goal;
/// on, they come as its rules bring them, here three holds' worth.
#[test]
fn with_bonuses_off_no_bonus_ever_comes_in_either_goal() {
    let mut below = rules("default").copy();
    below.ship = Some(Arc::new(sims::below_decks(3)));
    below.sinking = Some(Arc::new(sims::calm_until(600.0)));
    below.seats = 1;
    below.countdown = 0.0;
    below.bonus_rules = Some(Arc::new(matches::bonus_rules_of(1.0, 2.0, 0.0, 3, None)));
    let below = Arc::new(below);
    for goal in MatchChoices::GOALS {
        for bonuses in [true, false] {
            let mut chosen = MatchChoices::new();
            chosen.seed_text = "1".into();
            chosen.goal = goal.to_string();
            chosen.bonuses = bonuses;
            let mut sim = MatchSim::create(&chosen.config(&below, None).unwrap());
            let events = sims::step_ticks(&mut sim, Ticks::from_seconds(10.0));
            let came = sims::of(&events, EventKind::BonusCame);
            let what = format!("{goal}, bonuses {}", if bonuses { "on" } else { "off" });
            let expected = if bonuses { 3 } else { 0 };
            assert_eq!(came.len(), expected, "{what}");
            assert_eq!(sim.state.bonuses.len(), expected, "{what}: aboard");
        }
    }
}

/// Only watching is a choice like any other: its match has nobody playing it, bots on every
/// seat, and is otherwise the match playing it would be.
#[test]
fn watching_plays_nobody_on_the_same_match() {
    let standard = rules("default");
    let mut played = cli(&["--seed=12"]);
    let mut watched = played.with_seed("12");
    watched.watch = true;
    assert!(!played.watch, "a player plays unless they only watch");
    assert!(watched.with_seed("").watch, "a rematch watches again");
    assert_eq!(
        watched.config(&standard, None).unwrap().humans,
        0,
        "nobody plays it"
    );
    assert_eq!(
        played.config(&standard, None).unwrap().humans,
        standard.humans
    );
    assert!(watched.sinks_alike(&played, &standard), "she sinks alike");
    assert_eq!(
        watched.config(&standard, None).unwrap().data_hash(),
        played.config(&standard, None).unwrap().data_hash()
    );
}

#[test]
fn the_menu_starts_from_the_data() {
    let survival = rules("survival");
    let full = MatchArgs::parse::<&str>(&[]).choices.filled(&survival);
    assert_eq!(full.ship, "steamer");
    assert_eq!(full.seats, survival.seats);
    assert_eq!(full.bot_tier, survival.bot_tier);
    assert_eq!(full.goal, "survival", "the menu's Survival starts ticked");
    assert_eq!(full.seed_text, "", "and its seed blank, to be drawn");
}

#[test]
fn a_ship_that_takes_fewer_seats_starts_from_her_most() {
    let standard = rules("default");
    let mut small = (*rules("default")).clone();
    let mut ship = (**small.ship.as_ref().unwrap()).clone();
    ship.max_seats = standard.seats - 2;
    small.ship = Some(Arc::new(ship.clone()));
    let small_rules = Arc::new(small.clone());
    let full = MatchArgs::parse::<&str>(&[]).choices.filled(&small_rules);
    assert_eq!(
        full.seats, ship.max_seats,
        "the data's seats, as near as she takes"
    );
    let config = cli(&["--seed=3"]).config(&small_rules, None);
    let config = config.expect("an unmade seat count is no problem on her");
    assert_eq!(config.seats, ship.max_seats);
    ship.min_seats = standard.seats + 2;
    ship.max_seats = standard.seats + 4;
    small.ship = Some(Arc::new(ship.clone()));
    assert_eq!(
        MatchArgs::parse::<&str>(&[])
            .choices
            .filled(&Arc::new(small))
            .seats,
        ship.min_seats,
        "and on one that takes more, her fewest"
    );
}
