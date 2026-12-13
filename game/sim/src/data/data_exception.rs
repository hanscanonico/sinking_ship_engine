//! `Data/DataException.cs`: C# throws it, a loader here returns it (docs/porting.md, Types).

use std::fmt;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DataError {
    pub message: String,
}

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
