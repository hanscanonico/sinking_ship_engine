//! The C# `Data/` folder: the JSON reader and the loaders of every class the data folder holds.

pub mod bot_loaders;
pub mod data_exception;
pub mod data_files;
pub mod data_reader;
pub mod json;
pub mod json_value;
pub mod rules_loaders;
pub mod ship_loaders;
pub mod sinking_loaders;

pub use bot_loaders::BotLoaders;
pub use data_exception::{DataError, DataException};
pub use data_files::DataFiles;
pub use data_reader::DataReader;
pub use json::Json;
pub use json_value::{JsonKind, JsonValue};
pub use rules_loaders::RulesLoaders;
pub use ship_loaders::ShipLoaders;
pub use sinking_loaders::SinkingLoaders;
