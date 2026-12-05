//! The C# `Data/` folder: the JSON reader and what the loaders read the data folder with.

pub mod data_exception;
pub mod data_files;
pub mod data_reader;
pub mod json;
pub mod json_value;

pub use data_exception::{DataError, DataException};
pub use data_files::DataFiles;
pub use data_reader::DataReader;
pub use json::Json;
pub use json_value::{JsonKind, JsonValue};
