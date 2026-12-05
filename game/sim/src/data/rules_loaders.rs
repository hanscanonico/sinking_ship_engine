//! Reads the rules a match is played by from their exported JSON, one function a class
//! (DataReader): each reads every field the class has in the Godot game and refuses any other.
//!
//! Ported from the C# `Data/RulesLoaders.cs`; bodies are `todo!()` until its work package
//! (docs/port-plan.md) fills them.

use crate::bonus_kind::BonusKind;
use crate::bonus_rules::BonusRules;
use crate::brawl_rules::BrawlRules;
use crate::data::data_files::DataFiles;
use crate::data::json_value::JsonValue;
use crate::index_rules::IndexRules;
use crate::match_rules::MatchRules;
use crate::replay_rules::ReplayRules;
use std::sync::Arc;

/// Reads the rules a match is played by from their exported JSON, one function a class (DataReader): each reads every field the class has in the Godot game and refuses any other.
pub struct RulesLoaders;

impl RulesLoaders {
    pub fn read_brawl_rules(value: &JsonValue, where_: &str) -> Arc<BrawlRules> {
        todo!()
    }

    pub fn read_bonus_kind(value: &JsonValue, where_: &str) -> Arc<BonusKind> {
        todo!()
    }

    /// A bonus kind written inline or as a file of its own, which it then goes by (BonusKind.ResourcePath).
    pub fn read_bonus_kind_of(
        value: &JsonValue,
        where_: &str,
        files: Option<&DataFiles>,
    ) -> Arc<BonusKind> {
        todo!()
    }

    /// The bonus rules, each kind written inline or as a file of its own, read from the files when it is one. A kind two rules name by its file is one kind to each of them, not the same one: the Godot game keeps each file's resource once.
    /// C# defaults: files = null.
    pub fn read_bonus_rules(
        value: &JsonValue,
        where_: &str,
        files: Option<&DataFiles>,
    ) -> Arc<BonusRules> {
        todo!()
    }

    /// The match rules, what they play — the brawl rules, the ship, her sinking, the bonus rules — written inline or as files of their own under the Data folder at dataRoot, which the rules keep (MatchRules.DataRoot). A ship read from a file goes by that file's name (Fleet.NameOf), her props' kinds the Data folder's.
    pub fn read_match_rules(value: &JsonValue, where_: &str, data_root: &str) -> Arc<MatchRules> {
        todo!()
    }

    pub fn read_index_rules(value: &JsonValue, where_: &str) -> Arc<IndexRules> {
        todo!()
    }

    pub fn read_replay_rules(value: &JsonValue, where_: &str) -> Arc<ReplayRules> {
        todo!()
    }
}
