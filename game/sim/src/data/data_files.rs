//! The data folder as the loaders read it (`Data/DataFiles.cs`): each file's JSON by its
//! path under the folder, parsed once. What resolves a resource written as a file of its
//! own, `{"external": "rules/brawl.json"}` (the export writes one wherever a resource
//! refers to another with a file of its own).

use std::cell::RefCell;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;

use crate::data::data_exception::DataError;
use crate::data::json::Json;
use crate::data::json_value::{JsonKind, JsonValue};

const EXTERNAL_FIELD: &str = "external";

/// The files of a data folder, each parsed once (C# `DataFiles`). Read through `&self`,
/// so a loader and the loaders it calls can share one.
#[derive(Debug)]
pub struct DataFiles {
    root: PathBuf,
    /// Only looked up, never walked.
    parsed: RefCell<HashMap<String, Arc<JsonValue>>>,
}

impl DataFiles {
    /// The files of the data folder at a path.
    pub fn new(root: impl Into<PathBuf>) -> Self {
        DataFiles {
            root: root.into(),
            parsed: RefCell::new(HashMap::new()),
        }
    }

    /// The path under the data folder an object refers to, or `None` where it is a
    /// resource written inline.
    pub fn external_path(value: &JsonValue) -> Option<&str> {
        if value.kind != JsonKind::Object || value.fields.len() != 1 {
            return None;
        }

        match value.field(EXTERNAL_FIELD) {
            Some(path) if path.kind == JsonKind::String => Some(&path.text),
            _ => None,
        }
    }

    /// A resource read by its class's loader: the object itself where it is inline, the
    /// file it names where it is `{"external": path}`. A reference with no files to read it
    /// from is a `DataError`.
    pub fn read<T>(
        value: &JsonValue,
        where_: &str,
        files: Option<&DataFiles>,
        read: impl FnOnce(&JsonValue, &str) -> Result<T, DataError>,
    ) -> Result<T, DataError> {
        let Some(path) = Self::external_path(value) else {
            return read(value, where_);
        };

        let Some(files) = files else {
            return Err(DataError::new(format!(
                "{where_}: refers to {path}, and no Data folder was given to read it from"
            )));
        };

        let file = files.file(path)?;
        read(&file, path)
    }

    /// A file's JSON, by its path under the folder.
    pub fn file(&self, relative: &str) -> Result<Arc<JsonValue>, DataError> {
        if let Some(value) = self.parsed.borrow().get(relative) {
            return Ok(Arc::clone(value));
        }

        let file = self.root.join(relative);
        if !file.is_file() {
            return Err(DataError::new(format!(
                "{relative}: no such file under {}",
                self.root.display()
            )));
        }

        let text = std::fs::read_to_string(&file)
            .map_err(|error| DataError::new(format!("{relative}: {error}")))?;
        // C#'s File.ReadAllText drops a byte-order mark.
        let text = text.strip_prefix('\u{FEFF}').unwrap_or(&text);
        let value = Arc::new(Json::parse(text)?);
        self.parsed
            .borrow_mut()
            .insert(relative.to_string(), Arc::clone(&value));
        Ok(value)
    }
}

#[cfg(test)]
mod tests {
    use super::DataFiles;
    use crate::data::data_reader::DataReader;
    use crate::data::json::Json;
    use std::sync::Arc;

    fn data_root() -> std::path::PathBuf {
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data")
    }

    #[test]
    fn an_external_reference_reads_its_file() {
        let files = DataFiles::new(data_root());
        let reference = Json::parse("{\"external\": \"rules/brawl.json\"}").unwrap();
        assert_eq!(
            DataFiles::external_path(&reference),
            Some("rules/brawl.json")
        );
        let class = DataFiles::read(&reference, "test", Some(&files), |value, where_| {
            assert_eq!(where_, "rules/brawl.json");
            Ok(DataReader::class_of(value).to_string())
        })
        .unwrap();
        assert!(!class.is_empty());
        let first = files.file("rules/brawl.json").unwrap();
        let second = files.file("rules/brawl.json").unwrap();
        assert!(Arc::ptr_eq(&first, &second), "parsed once");
    }

    #[test]
    fn an_inline_resource_is_read_where_it_stands() {
        let inline = Json::parse("{\"class\": \"X\", \"external\": \"a.json\"}").unwrap();
        assert_eq!(DataFiles::external_path(&inline), None);
        let read =
            DataFiles::read(&inline, "here", None, |_, where_| Ok(where_.to_string())).unwrap();
        assert_eq!(read, "here");
    }

    #[test]
    fn a_reference_with_nothing_to_read_it_from_is_refused() {
        let reference = Json::parse("{\"external\": \"rules/brawl.json\"}").unwrap();
        let refused = DataFiles::read(&reference, "test", None, |_, _| Ok(())).unwrap_err();
        assert_eq!(
            refused.message,
            "test: refers to rules/brawl.json, and no Data folder was given to read it from"
        );
        let files = DataFiles::new(data_root());
        assert!(files
            .file("rules/none.json")
            .unwrap_err()
            .message
            .starts_with("rules/none.json: no such file under "));
    }
}
