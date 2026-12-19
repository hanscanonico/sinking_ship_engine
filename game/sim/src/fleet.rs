//! Data/ships/NAME.json, struck in Data/sinking/NAME_open_sea.json or NAME_SETTING.json.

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

/// A test-only ship (NAME_VARIANT) plays by name but is never among `names()`.
#[derive(Clone, Debug)]
pub struct Fleet {
    data_root: String,
    test_ships: Option<String>,
}

impl Fleet {
    pub const SHIPS: &str = "ships";

    pub const SCENARIOS: &str = "sinking";

    pub const OPEN_SEA: &str = "_open_sea";

    /// `test_ships`: a folder of NAME.json files.
    pub fn new(data_root: &str, test_ships: Option<&str>) -> Self {
        Fleet {
            data_root: data_root.to_string(),
            test_ships: test_ships.map(str::to_string),
        }
    }

    /// Every ship with an open-sea scenario, in name order.
    pub fn names(&self) -> Vec<String> {
        json_names(&Path::new(&self.data_root).join(Self::SHIPS))
            .into_iter()
            .filter(|ship_name| {
                self.scenario_file(&format!("{ship_name}{}", Self::OPEN_SEA))
                    .is_file()
            })
            .collect()
    }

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
        layout.loosen(&kinds);
        Ok(Some(layout))
    }

    /// A test-only ship's is her ship's.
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

    fn tested(&self, ship_name: &str) -> bool {
        !self.ship_of(ship_name).is_empty()
            && self.test_ships.as_ref().is_some_and(|folder| {
                Path::new(folder)
                    .join(format!("{ship_name}.json"))
                    .is_file()
            })
    }

    /// Named hers and the setting's, as steamer_coast.
    pub fn setting(&self, scenario_name: &str) -> Result<Option<SinkScenario>, DataError> {
        if self.ship_of(scenario_name).is_empty() || !self.scenario_file(scenario_name).is_file() {
            return Ok(None);
        }

        self.load(scenario_name).map(Some)
    }

    /// Empty for none.
    pub fn ship_of(&self, scenario_name: &str) -> String {
        for ship_name in self.names() {
            if scenario_name.starts_with(&format!("{ship_name}_")) {
                return ship_name;
            }
        }

        String::new()
    }

    /// Her file's.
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

/// Anywhere, as a test-only ship lies outside the Data folder.
fn read_json(file: &Path, relative: &str) -> Result<JsonValue, DataError> {
    let text = std::fs::read_to_string(file)
        .map_err(|error| DataError::new(format!("{relative}: {error}")))?;
    Json::parse(text.strip_prefix('\u{FEFF}').unwrap_or(&text))
}
