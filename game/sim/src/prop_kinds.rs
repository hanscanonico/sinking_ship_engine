//! Every kind of prop there is (PropKind), by name: the files under Data/props, each loaded the
//! first time it is asked for and kept. In the Godot game these are PropKind's static named()
//! and names(), which keep what they load in a static; the sim keeps no static state, so the
//! kinds are an object a ship's props are handed as she is loaded (ShipProp.Kinds).
//!
//! Ported from the C# `PropKinds.cs`, whole.

use crate::data::data_exception::DataError;
use crate::data::data_files::DataFiles;
use crate::data::ship_loaders::ShipLoaders;
use crate::prop_kind::PropKind;
use indexmap::IndexMap;
use std::path::Path;
use std::sync::Arc;

/// Every kind of prop there is (PropKind), by name: the files under Data/props.
#[derive(Clone, Debug)]
pub struct PropKinds {
    data_root: String,
    /// Every kind of the folder by its name, read when the kinds are made: the C# reads each
    /// on first asking, a cache a bot's thread could not share (docs/sim-architecture.md).
    loaded: IndexMap<String, Arc<PropKind>>,
}

impl PropKinds {
    /// Where the Godot game keeps them: what a prop's problem names.
    pub const GODOT_DIRECTORY: &str = "res://data/props";

    /// The kinds of the Data folder at a path, every one of them read now: a panic on a file
    /// that is not a kind (the data's tests hold every file to its loader; `load` answers the
    /// refusal instead).
    pub fn new(data_root: &str) -> Self {
        PropKinds::load(data_root).unwrap_or_else(|error| panic!("{error}"))
    }

    /// The kinds of the Data folder at a path, or why one of its files is not a kind.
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

    /// The kind of a name, or `None` where the folder has no file of it.
    pub fn named(&self, kind_name: &str) -> Option<Arc<PropKind>> {
        self.loaded.get(kind_name).cloned()
    }

    /// Every kind's name, by its file's, in the order of their characters' numbers.
    pub fn names(&self) -> Vec<String> {
        Self::names_in(&self.data_root)
    }

    fn names_in(data_root: &str) -> Vec<String> {
        json_names(&Path::new(data_root).join(PropKind::DIRECTORY))
    }
}

/// The names, without their ending, of a folder's `.json` files, by their characters'
/// numbers (C#'s `StringComparer.Ordinal`); none where there is no such folder.
pub(crate) fn json_names(directory: &Path) -> Vec<String> {
    let mut found = Vec::new();
    if let Ok(entries) = std::fs::read_dir(directory) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_file() && path.extension().is_some_and(|ending| ending == "json") {
                if let Some(stem) = path.file_stem() {
                    found.push(stem.to_string_lossy().into_owned());
                }
            }
        }
    }

    found.sort();
    found
}
