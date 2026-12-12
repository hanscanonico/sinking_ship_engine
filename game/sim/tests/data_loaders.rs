//! Every file of `data/` the sim reads loads through its class's loader, whole, and holds what
//! the C# loader tests check of the data.

use crate::common;

use std::path::Path;

use sim::ai::BotProfile;
use sim::data::{DataFiles, Json, JsonValue, RulesLoaders, ShipLoaders, SinkingLoaders};
use sim::sinking::{SeaPhysics, SinkPacing};
use sim::{BrawlRules, Fleet, IndexRules, MatchRules, PropKinds, ReplayRules};

fn root() -> String {
    common::data_root().to_string_lossy().into_owned()
}

/// The names, without `.json`, of a data folder's files, in ordinal order.
fn names_in(folder: &str) -> Vec<String> {
    let mut found: Vec<String> = std::fs::read_dir(Path::new(&root()).join(folder))
        .expect("a data folder")
        .map(|entry| entry.expect("an entry").path())
        .filter(|path| path.extension().is_some_and(|ending| ending == "json"))
        .map(|path| path.file_stem().unwrap().to_string_lossy().into_owned())
        .collect();
    found.sort();
    found
}

fn file(relative: &str) -> std::sync::Arc<JsonValue> {
    DataFiles::new(root()).file(relative).expect(relative)
}

/// Per ship: platforms, ramps, blockers, railings, ladders, bonus spots; then her
/// structure's sections, cells, walls, openings, mass and fittings, none for the one ship
/// with no structure (ShipDataTests.Ships).
type Counts = [usize; 6];

const SHIPS: &[(&str, Counts, Option<Counts>)] = &[
    (
        "barque",
        [29, 12, 84, 67, 2, 5],
        Some([29, 12, 6, 54, 16, 2]),
    ),
    (
        "ferry",
        [24, 9, 117, 107, 2, 2],
        Some([33, 16, 10, 116, 10, 7]),
    ),
    ("flat_deck", [1, 0, 0, 4, 0, 0], None),
    (
        "freighter",
        [13, 6, 172, 173, 4, 1],
        Some([52, 20, 10, 185, 10, 7]),
    ),
    (
        "small_titanic",
        [347, 112, 1314, 701, 4, 88],
        Some([40, 84, 15, 491, 11, 33]),
    ),
    (
        "steamer",
        [97, 37, 199, 102, 2, 25],
        Some([28, 18, 8, 109, 13, 6]),
    ),
    (
        "titanic",
        [1385, 143, 11260, 1225, 4, 1603],
        Some([419, 121, 23, 614, 11, 33]),
    ),
    (
        "trawler",
        [45, 17, 84, 67, 2, 8],
        Some([20, 13, 6, 69, 9, 5]),
    ),
    ("tug", [17, 5, 48, 32, 2, 2], Some([22, 9, 3, 29, 11, 5])),
];

#[test]
fn every_ship_file_is_listed() {
    let listed: Vec<String> = SHIPS.iter().map(|(name, _, _)| name.to_string()).collect();
    assert_eq!(names_in("ships"), listed);
}

#[test]
fn a_ship_loads_part_for_part() {
    crate::common::on_reference(|| {
        let kinds = std::sync::Arc::new(PropKinds::load(&root()).expect("the kinds"));
        for (name, parts, structured) in SHIPS {
            let relative = format!("ships/{name}.json");
            let layout = ShipLoaders::read_ship_layout(&file(&relative), &relative, Some(&kinds))
                .unwrap_or_else(|error| panic!("{error}"));
            assert_eq!(
                [
                    layout.platforms.len(),
                    layout.ramps.len(),
                    layout.blockers.len(),
                    layout.railings.len(),
                    layout.ladders.len(),
                    layout.bonus_spots.len(),
                ],
                *parts,
                "{name}"
            );
            for railing in &layout.railings {
                assert!((0..layout.platforms.len() as i32).contains(&railing.platform));
            }

            for prop in &layout.props {
                let handed = prop.kinds.as_ref().expect("every prop is handed the kinds");
                assert!(
                    handed.named(&prop.kind).is_some(),
                    "{name}: a prop of the kind {}",
                    prop.kind
                );
            }

            match (structured, &layout.structure) {
                (None, structure) => {
                    assert!(structure.is_none(), "{name}: a ship with no structure");
                }
                (Some(counts), Some(structure)) => {
                    assert_eq!(
                        [
                            structure.sections.len(),
                            structure.cells.len(),
                            structure.walls.len(),
                            structure.openings.len(),
                            structure.mass.len(),
                            structure.fittings.len(),
                        ],
                        *counts,
                        "{name}"
                    );
                    assert!(structure.sure_hit.is_some(), "{name}");
                }
                (Some(_), None) => panic!("{name}: no structure"),
            }
        }
    });
}

#[test]
fn the_fleet_names_and_loads_every_ship() {
    let fleet = Fleet::new(&root(), None);
    let names = fleet.names();
    assert_eq!(
        names,
        [
            "barque",
            "ferry",
            "freighter",
            "small_titanic",
            "steamer",
            "titanic",
            "trawler",
            "tug"
        ],
        "every ship with an open-sea scenario, the flat deck none"
    );
    let steamer = fleet.layout("steamer").unwrap().expect("the steamer");
    assert_eq!(Fleet::name_of(&steamer), "steamer");
    assert!(fleet.scenario("steamer").unwrap().is_some());
    assert!(fleet.setting("steamer_coast").unwrap().is_some());
    assert!(fleet.setting("steamer_iceberg").unwrap().is_none());
    assert_eq!(fleet.ship_of("small_titanic_open_sea"), "small_titanic");
    assert!(fleet.layout("no_such_ship").unwrap().is_none());
}

#[test]
fn every_scenario_loads_with_bands_to_draw_from() {
    let files = DataFiles::new(root());
    let shared = SinkPacing::load_default(&root()).expect("the shared pacing");
    assert_eq!(shared.length, 900.0, "the shared pacing");
    let names = names_in("sinking");
    for name in &names {
        let relative = format!("sinking/{name}.json");
        let scenario =
            SinkingLoaders::read_sink_scenario(&file(&relative), &relative, Some(&files))
                .unwrap_or_else(|error| panic!("{error}"));
        assert!(
            scenario.problems().is_empty(),
            "{name}: {:?}",
            scenario.problems()
        );
        assert!(scenario.is_physical(), "{name}: sunk by the physics");
        assert!(scenario.hit.is_some(), "{name}: bands to draw her hit from");
        assert!(scenario.bake_cap > 0.0, "{name}");
        assert_eq!(
            scenario.paced(&root()).length,
            900.0,
            "{name}: the shared pacing"
        );
        let value = file(&relative);
        let hit = value.field("hit").expect("a hit");
        SinkingLoaders::read_hit_bands(hit, &format!("{relative}.hit")).unwrap();
    }

    assert_eq!(names.len(), 14);
}

fn replaced(text: &str, old: &str, with: &str) -> String {
    assert!(text.contains(old), "{old}");
    text.replace(old, with)
}

#[test]
fn a_scenario_reads_its_parts_inline_and_from_their_own_files() {
    let text =
        std::fs::read_to_string(Path::new(&root()).join("sinking/steamer_open_sea.json")).unwrap();
    let keyframe =
        "{\"class\": \"SinkKeyframe\", \"at\": 12.5, \"sink\": 0.25, \"trim_deg\": 3.0, \
                    \"heel_deg\": -4.0, \"phase\": \"listing\"}";
    let happening = "{\"class\": \"SinkEvent\", \"kind\": 1, \"at\": 40.0, \"warning\": 2.0, \
                     \"heel_deg\": 6.0, \"duration\": 1.5, \"platform\": \"boat_deck\", \"railing\": 3}";
    let changed = replaced(
        &text,
        "\"keyframes\": []",
        &format!("\"keyframes\": [{keyframe}]"),
    );
    let changed = replaced(
        &changed,
        "\"events\": []",
        &format!("\"events\": [{happening}]"),
    );
    let changed = replaced(
        &changed,
        "\"pacing\": null",
        "\"pacing\": {\"external\": \"rules/sink_pacing.json\"}",
    );
    let value = Json::parse(&changed).unwrap();
    let files = DataFiles::new(root());
    let scenario = SinkingLoaders::read_sink_scenario(&value, "changed", Some(&files)).unwrap();
    assert_eq!(scenario.keyframes.len(), 1);
    let read = &scenario.keyframes[0];
    assert_eq!(
        [read.at, read.sink, read.trim_deg, read.heel_deg],
        [12.5, 0.25, 3.0, -4.0]
    );
    assert_eq!(read.phase, "listing");
    assert_eq!(scenario.events.len(), 1);
    let told = &scenario.events[0];
    assert_eq!(told.kind as i32, 1);
    assert_eq!(
        [told.at, told.warning, told.heel_deg, told.duration],
        [40.0, 2.0, 6.0, 1.5]
    );
    assert_eq!(told.platform, "boat_deck");
    assert_eq!(told.railing, 3);
    let pacing = scenario
        .pacing
        .as_ref()
        .expect("its own pacing, read from the file it names");
    assert_eq!(pacing.length, 900.0);
    assert!(
        std::sync::Arc::ptr_eq(&scenario.paced(&root()), pacing),
        "its own pacing before the shared one"
    );

    // A file of its own with no folder to read it from is refused, as is one not there.
    let error = SinkingLoaders::read_sink_scenario(&value, "changed", None).unwrap_err();
    assert!(error.message.contains("rules/sink_pacing.json"), "{error}");
    let missing = Json::parse(&replaced(
        &changed,
        "rules/sink_pacing.json",
        "rules/no_such.json",
    ))
    .unwrap();
    let error = SinkingLoaders::read_sink_scenario(&missing, "changed", Some(&files)).unwrap_err();
    assert!(error.message.contains("rules/no_such.json"), "{error}");

    // And a field no longer in the data is refused, as every loader refuses one.
    let stale = Json::parse(&replaced(&text, "\"bake_cap\"", "\"baked_cap\"")).unwrap();
    assert!(SinkingLoaders::read_sink_scenario(&stale, "stale", None).is_err());
}

#[test]
fn the_sea_and_the_grid_and_the_replays_load() {
    let sea = SeaPhysics::load_default(&root()).unwrap();
    assert_eq!(sea.gravity, 9.81);
    assert_eq!(sea.air_pressure, 101325.0);
    assert_eq!(sea.permeability_cargo, 0.7);
    assert_eq!(sea.permeability_open_well, 1.0);
    assert!(sea.seabed_contacts >= 1);

    let grid = IndexRules::load_default(&root()).unwrap();
    assert!(grid.surface_cell > 0.0 && grid.body_cell > 0.0);

    let replays = ReplayRules::load_default(&root()).unwrap();
    assert!(replays.keyframe_every > 0);
    assert!(!replays.speeds.is_empty());

    let rules = BrawlRules::load_default(&root()).unwrap();
    assert!(rules.walk_speed > 0.0 && rules.body_radius > 0.0);
}

#[test]
fn every_kind_of_prop_loads() {
    let kinds = PropKinds::load(&root()).unwrap();
    let names = kinds.names();
    assert!(names.iter().any(|name| name == "cargo"));
    assert!(names.iter().any(|name| name == "lifebuoy"));
    for name in &names {
        assert!(kinds.named(name).is_some(), "{name}");
    }

    assert!(kinds.named("anchor").is_none());
}

#[test]
fn every_match_loads_what_it_plays() {
    for name in names_in("match") {
        let relative = format!("match/{name}.json");
        if file(&relative)
            .fields
            .get("class")
            .map(|class| class.text.as_str())
            != Some("MatchRules")
        {
            continue;
        }

        let rules = MatchRules::load(&root(), &relative).unwrap_or_else(|error| panic!("{error}"));
        assert_eq!(rules.data_root, root());
        if let Some(ship) = &rules.ship {
            assert!(
                !ship.resource_name.is_empty(),
                "{name}: a ship of a file goes by its name"
            );
        }
    }

    let default = MatchRules::load(&root(), MatchRules::DEFAULT_PATH).unwrap();
    assert_eq!(default.seats, 8);
    assert_eq!(default.bot_tier, "normal");
    assert_eq!(default.ship.as_ref().unwrap().resource_name, "steamer");
    assert!(default.rules.is_some() && default.sinking.is_some());

    // TheMatchDataPlaysElevenKindsOnTheDefaultBonusRules, its data.
    let bonuses = default
        .bonus_rules
        .as_ref()
        .expect("the default bonus rules");
    let titles: Vec<&str> = bonuses
        .kinds
        .iter()
        .map(|kind| kind.title.as_str())
        .collect();
    assert_eq!(
        titles,
        [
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
            "Finder"
        ]
    );
    assert_eq!(bonuses.odds, [1.0; 11], "every one as likely");
    assert_eq!(
        [bonuses.first, bonuses.interval, bonuses.jitter],
        [8.0, 15.0, 5.0],
        "a steady supply (ADR 0104)"
    );
    for kind in &bonuses.kinds {
        assert!(kind.radius > 0.0 && kind.height > 0.0, "{}", kind.title);
        assert!(
            kind.resource_path.starts_with("bonuses/"),
            "{}",
            kind.resource_path
        );
    }
}

#[test]
fn every_bonus_kind_loads() {
    for name in names_in("bonuses") {
        let relative = format!("bonuses/{name}.json");
        RulesLoaders::read_bonus_kind(&file(&relative), &relative)
            .unwrap_or_else(|error| panic!("{error}"));
    }
}

#[test]
fn tiers_load_in_difficulty_order() {
    let tiers = BotProfile::tiers(&root()).unwrap();
    assert_eq!(tiers, ["easy", "normal", "hard"], "in difficulty order");
    let profiles: Vec<BotProfile> = tiers
        .iter()
        .map(|tier| BotProfile::for_tier(&root(), tier).unwrap().expect(tier))
        .collect();
    let (easy, normal, hard) = (&profiles[0], &profiles[1], &profiles[2]);

    // §7's table.
    assert_eq!(
        [
            easy.reaction_ticks,
            normal.reaction_ticks,
            hard.reaction_ticks
        ],
        [12, 7, 4]
    );
    assert_eq!(
        [easy.think_period, normal.think_period, hard.think_period],
        [6, 4, 2]
    );
    assert_eq!(hard.mistake_rate, 0.0, "hard never lapses");
    assert_eq!(
        [easy.dodges_cargo, normal.dodges_cargo, hard.dodges_cargo],
        [false, true, true]
    );
    for profile in &profiles {
        assert_eq!(
            [
                profile.eye_height_m,
                profile.hearing_m,
                profile.memory_seconds
            ],
            [1.6, 6.0, 3.0]
        );
        assert_eq!(
            profile.bonus_worth.len(),
            names_in("bonuses").len(),
            "every tier values every kind of bonus"
        );
        for (kind, worth) in &profile.bonus_worth {
            assert!(*worth > 0.0, "{}", kind.title);
        }
    }

    assert!(BotProfile::for_tier(&root(), "heroic").unwrap().is_none());
}

#[test]
fn a_bot_profile_refuses_a_worth_that_is_not_a_pair() {
    let relative = "bots/normal.json";
    let text = std::fs::read_to_string(Path::new(&root()).join(relative)).unwrap();
    let value = Json::parse(&text).unwrap();
    let worths = value.field("bonus_worth").expect("a bonus_worth");
    assert!(!worths.items.is_empty());

    let broken = text.replacen("\"bonus_worth\": [", "\"bonus_worth\": [[1.0], ", 1);
    assert_ne!(broken, text, "the tier writes its worths as an array");
    let error = sim::data::BotLoaders::read_bot_profile(
        &Json::parse(&broken).unwrap(),
        relative,
        Some(&DataFiles::new(root())),
    )
    .unwrap_err();
    assert!(
        error
            .message
            .contains("must be a kind and what it is worth"),
        "{error}"
    );
}
