//! A data file that cannot be read: not JSON, or not the fields its class has
//! (`Data/DataException.cs`). C# throws it; here a loader returns it as the error of its
//! `Result` (docs/porting.md, Types).

use std::fmt;

/// Why a data file cannot be read (C# `DataException`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DataError {
    pub message: String,
}

/// C#'s name for it, for a port that reads as its source.
pub type DataException = DataError;

impl DataError {
    pub fn new(message: impl Into<String>) -> Self {
        DataError {
            message: message.into(),
        }
    }
}

impl fmt::Display for DataError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for DataError {}
