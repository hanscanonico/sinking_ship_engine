//! Reads the bots' rules from their exported JSON (DataReader): every field a tier's profile
//! has in the Godot game, and no other.
//!
//! Ported from the C# `Data/BotLoaders.cs`; bodies are `todo!()` until its work package
//! (docs/port-plan.md) fills them.

use crate::ai::bot_profile::BotProfile;
use crate::data::data_files::DataFiles;
use crate::data::json_value::JsonValue;
use std::sync::Arc;

/// Reads the bots' rules from their exported JSON (DataReader): every field a tier's profile has in the Godot game, and no other.
pub struct BotLoaders;

impl BotLoaders {
    /// A tier's profile, each kind its bonus_worth names written inline or as a file of its own, read from the files when it is one.
    /// C# defaults: files = null.
    pub fn read_bot_profile(
        value: &JsonValue,
        where_: &str,
        files: Option<&DataFiles>,
    ) -> Arc<BotProfile> {
        todo!()
    }
}
