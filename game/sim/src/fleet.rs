//! The ships a match can be played on, by name (SH30): each one's layout and structure
//! Data/ships/NAME.json, struck in her open-sea scenario Data/sinking/NAME_open_sea.json — or
//! in another of hers, Data/sinking/NAME_SETTING.json, a coast's shallow water (SH32). The
//! menu's ship picker, --ship, --scenario and the tools' SHIP= and SCENARIO= all ask here
//! (D13); the match data names the default (MatchRules). A test-only ship (SH33) — a variant of
//! one of the fleet's, NAME_VARIANT, under the tests' fixture ships — plays by name, struck in
//! her ship's open sea, and is never among Names(): the menu never offers one. The Godot game
//! asks its resource loader by res:// path; here a fleet is of a Data folder, and of the folder
//! the test-only ships lie in when there is one.
//!
//! Ported from the C# `Fleet.cs`; bodies are `todo!()` until its work package
//! (docs/port-plan.md) fills them.

use crate::ship_layout::ShipLayout;
use crate::sink_scenario::SinkScenario;
use std::sync::Arc;

/// The ships a match can be played on, by name (SH30): each one's layout and structure Data/ships/NAME.json, struck in her open-sea scenario Data/sinking/NAME_open_sea.json — or in another of hers, Data/sinking/NAME_SETTING.json, a coast's shallow water (SH32). The menu's ship picker, --ship, --scenario and the tools' SHIP= and SCENARIO= all ask here (D13); the match data names the default (MatchRules). A test-only ship (SH33) — a variant of one of the fleet's, NAME_VARIANT, under the tests' fixture ships — plays by name, struck in her ship's open sea, and is never among Names(): the menu never offers one. The Godot game asks its resource loader by res:// path; here a fleet is of a Data folder, and of the folder the test-only ships lie in when there is one.
#[derive(Clone, Debug)]
pub struct Fleet {
    data_root: String,
    test_ships: Option<String>,
}

impl Fleet {
    pub const SHIPS: &str = "ships";

    pub const SCENARIOS: &str = "sinking";

    pub const OPEN_SEA: &str = "_open_sea";

    /// The fleet of the Data folder at a path; its test-only ships, when given, the NAME.json files of a folder.
    /// C# defaults: testShips = null.
    pub fn new(data_root: &str, test_ships: Option<String>) -> Self {
        todo!()
    }

    /// Every ship there is an open-sea scenario for, by name, in name order.
    pub fn names(&self) -> Vec<String> {
        todo!()
    }

    /// The ship called a name — of the fleet, or a test-only one; null when there is none.
    pub fn layout(&self, ship_name: &str) -> Option<Arc<ShipLayout>> {
        todo!()
    }

    /// Her open-sea scenario — a test-only ship's, her ship's; null when there is no ship called a name.
    pub fn scenario(&self, ship_name: &str) -> Option<Arc<SinkScenario>> {
        todo!()
    }

    /// The scenario called a name — one of a ship's of the fleet, its name hers and the setting's (steamer_coast) — or null when the fleet has none.
    pub fn setting(&self, scenario_name: &str) -> Option<Arc<SinkScenario>> {
        todo!()
    }

    /// The ship of the fleet whose scenario a name is, or empty for none.
    pub fn ship_of(&self, scenario_name: &str) -> String {
        todo!()
    }

    /// The name a ship goes by: her file's.
    pub fn name_of(ship: &Arc<ShipLayout>) -> String {
        todo!()
    }
}
