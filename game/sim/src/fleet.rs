//! The ships a match can be played on, by name (SH30): each one's layout and structure
//! Data/ships/NAME.json, struck in her open-sea scenario Data/sinking/NAME_open_sea.json — or
//! in another of hers, Data/sinking/NAME_SETTING.json, a coast's shallow water (SH32). The
//! menu's ship picker, --ship, --scenario and the tools' SHIP= and SCENARIO= all ask here
//! (D13); the match data names the default (MatchRules). A test-only ship (SH33) — a variant of
//! one of the fleet's, NAME_VARIANT, under the tests' fixture ships — plays by name, struck in
//! her ship's open sea, and is never among Names(): the menu never offers one. The Godot game
//! asks its resource loader by res:// path; here a fleet is of a Data folder, and of the folder
//! the test-only ships lie in when there is one.
//!
//! Ported from the C# `Fleet.cs`, whole.

use crate::data::data_exception::DataError;
use crate::data::data_files::DataFiles;
use crate::data::json::Json;
use crate::data::json_value::JsonValue;
use crate::data::ship_loaders::ShipLoaders;
use crate::data::sinking_loaders::SinkingLoaders;
use crate::prop_kinds::{json_names, PropKinds};
use crate::ship_layout::ShipLayout;
use crate::sink_scenario::SinkScenario;
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// The ships a match can be played on, by name (SH30): each one's layout and structure Data/ships/NAME.json, struck in her open-sea scenario Data/sinking/NAME_open_sea.json — or in another of hers, Data/sinking/NAME_SETTING.json, a coast's shallow water (SH32). The menu's ship picker, --ship, --scenario and the tools' SHIP= and SCENARIO= all ask here (D13); the match data names the default (MatchRules). A test-only ship (SH33) — a variant of one of the fleet's, NAME_VARIANT, under the tests' fixture ships — plays by name, struck in her ship's open sea, and is never among Names(): the menu never offers one. The Godot game asks its resource loader by res:// path; here a fleet is of a Data folder, and of the folder the test-only ships lie in when there is one.
#[derive(Clone, Debug)]
pub struct Fleet {
    data_root: String,
    test_ships: Option<String>,
}

impl Fleet {
    pub const SHIPS: &str = "ships";

    pub const SCENARIOS: &str = "sinking";

    pub const OPEN_SEA: &str = "_open_sea";

    /// The fleet of the Data folder at a path; its test-only ships, when given, the
    /// NAME.json files of a folder.
    /// C# defaults: testShips = null.
    pub fn new(data_root: &str, test_ships: Option<&str>) -> Self {
        Fleet {
            data_root: data_root.to_string(),
            test_ships: test_ships.map(str::to_string),
        }
    }

    /// Every ship there is an open-sea scenario for, by name, in name order.
    pub fn names(&self) -> Vec<String> {
        json_names(&Path::new(&self.data_root).join(Self::SHIPS))
            .into_iter()
            .filter(|ship_name| {
                self.scenario_file(&format!("{ship_name}{}", Self::OPEN_SEA))
                    .is_file()
            })
            .collect()
    }

    /// The ship called a name — of the fleet, or a test-only one; `None` when there is none.
    pub fn layout(&self, ship_name: &str) -> Result<Option<ShipLayout>, DataError> {
        let file = if self.names().iter().any(|name| name == ship_name) {
            Path::new(&self.data_root)
                .join(Self::SHIPS)
                .join(format!("{ship_name}.json"))
        } else if self.tested(ship_name) {
            Path::new(self.test_ships.as_deref().unwrap_or_default())
                .join(format!("{ship_name}.json"))
        } else {
            return Ok(None);
        };

        let relative = format!("{}/{ship_name}.json", Self::SHIPS);
        let value = read_json(&file, &relative)?;
        let kinds = Arc::new(PropKinds::load(&self.data_root)?);
        let mut layout = ShipLoaders::read_ship_layout(&value, &relative, Some(&kinds))?;
        layout.resource_name = ship_name.to_string();
        Ok(Some(layout))
    }

    /// Her open-sea scenario — a test-only ship's, her ship's; `None` when there is no ship
    /// called a name.
    pub fn scenario(&self, ship_name: &str) -> Result<Option<SinkScenario>, DataError> {
        if self.names().iter().any(|name| name == ship_name) {
            return self
                .load(&format!("{ship_name}{}", Self::OPEN_SEA))
                .map(Some);
        }

        if self.tested(ship_name) {
            let ship = self.ship_of(ship_name);
            return self.load(&format!("{ship}{}", Self::OPEN_SEA)).map(Some);
        }

        Ok(None)
    }

    /// Whether a name is a test-only ship's: a variant of a ship of the fleet's.
    fn tested(&self, ship_name: &str) -> bool {
        !self.ship_of(ship_name).is_empty()
            && self.test_ships.as_ref().is_some_and(|folder| {
                Path::new(folder)
                    .join(format!("{ship_name}.json"))
                    .is_file()
            })
    }

    /// The scenario called a name — one of a ship's of the fleet, its name hers and the
    /// setting's (steamer_coast) — or `None` when the fleet has none.
    pub fn setting(&self, scenario_name: &str) -> Result<Option<SinkScenario>, DataError> {
        if self.ship_of(scenario_name).is_empty() || !self.scenario_file(scenario_name).is_file() {
            return Ok(None);
        }

        self.load(scenario_name).map(Some)
    }

    /// The ship of the fleet whose scenario a name is, or empty for none.
    pub fn ship_of(&self, scenario_name: &str) -> String {
        for ship_name in self.names() {
            if scenario_name.starts_with(&format!("{ship_name}_")) {
                return ship_name;
            }
        }

        String::new()
    }

    /// The name a ship goes by: her file's.
    pub fn name_of(ship: &ShipLayout) -> &str {
        &ship.resource_name
    }

    fn scenario_file(&self, scenario_name: &str) -> PathBuf {
        Path::new(&self.data_root)
            .join(Self::SCENARIOS)
            .join(format!("{scenario_name}.json"))
    }

    fn load(&self, scenario_name: &str) -> Result<SinkScenario, DataError> {
        let relative = format!("{}/{scenario_name}.json", Self::SCENARIOS);
        let files = DataFiles::new(&self.data_root);
        let value = files.file(&relative)?;
        SinkingLoaders::read_sink_scenario(&value, &relative, Some(&files))
    }
}

/// A JSON file anywhere (a test-only ship lies outside the Data folder), named for a refusal
/// by where it stands in the fleet.
fn read_json(file: &Path, relative: &str) -> Result<JsonValue, DataError> {
    let text = std::fs::read_to_string(file)
        .map_err(|error| DataError::new(format!("{relative}: {error}")))?;
    Json::parse(text.strip_prefix('\u{FEFF}').unwrap_or(&text))
}
