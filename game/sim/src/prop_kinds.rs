//! Handed to a ship's props as she loads, as the sim keeps no static state.

use crate::data::data_exception::DataError;
use crate::data::data_files::DataFiles;
use crate::data::ship_loaders::ShipLoaders;
use crate::prop_kind::PropKind;
use indexmap::IndexMap;
use std::path::Path;
use std::sync::Arc;

/// The files under Data/props, by name.
#[derive(Clone, Debug)]
pub struct PropKinds {
    data_root: String,
    /// All read up front: C#'s read on first asking is a cache a bot's thread could not share.
    loaded: IndexMap<String, Arc<PropKind>>,
}

impl PropKinds {
    /// What a prop's problem names.
    pub const GODOT_DIRECTORY: &str = "res://data/props";

    /// Panics on a file that is not a kind; `load` answers the refusal instead.
    pub fn new(data_root: &str) -> Self {
        PropKinds::load(data_root).unwrap_or_else(|error| panic!("{error}"))
    }

    pub fn load(data_root: &str) -> Result<Self, DataError> {
        let files = DataFiles::new(data_root);
        let mut loaded = IndexMap::new();
        for name in Self::names_in(data_root) {
            let relative = format!("{}/{name}.json", PropKind::DIRECTORY);
            let value = files.file(&relative)?;
            let kind = ShipLoaders::read_prop_kind(&value, &relative)?;
            loaded.insert(name, Arc::new(kind));
        }

        Ok(PropKinds {
            data_root: data_root.to_string(),
            loaded,
        })
    }

    pub fn named(&self, kind_name: &str) -> Option<Arc<PropKind>> {
        self.loaded.get(kind_name).cloned()
    }

    /// In ordinal order.
    pub fn names(&self) -> Vec<String> {
        Self::names_in(&self.data_root)
    }

    fn names_in(data_root: &str) -> Vec<String> {
        json_names(&Path::new(data_root).join(PropKind::DIRECTORY))
    }
}

/// Sorted as C#'s `StringComparer.Ordinal`; none where there is no such folder.
pub fn json_names(directory: &Path) -> Vec<String> {
    let mut found = Vec::new();
    if let Ok(entries) = shoal_os::fs::read_dir(directory) {
        for entry in entries.flatten() {
            let path = entry.path();
            if shoal_os::is_file(&path) && path.extension().is_some_and(|ending| ending == "json") {
                if let Some(stem) = path.file_stem() {
                    found.push(stem.to_string_lossy().into_owned());
                }
            }
        }
    }

    found.sort();
    found
}
