//! Every kind of prop there is (PropKind), by name: the files under Data/props, each loaded the
//! first time it is asked for and kept. In the Godot game these are PropKind's static named()
//! and names(), which keep what they load in a static; the sim keeps no static state, so the
//! kinds are an object a ship's props are handed as she is loaded (ShipProp.Kinds).
//!
//! Ported from the C# `PropKinds.cs`; bodies are `todo!()` until its work package
//! (docs/port-plan.md) fills them.

use crate::prop_kind::PropKind;
use indexmap::IndexMap;
use std::sync::Arc;

/// Every kind of prop there is (PropKind), by name: the files under Data/props, each loaded the first time it is asked for and kept. In the Godot game these are PropKind's static named() and names(), which keep what they load in a static; the sim keeps no static state, so the kinds are an object a ship's props are handed as she is loaded (ShipProp.Kinds).
#[derive(Clone, Debug)]
pub struct PropKinds {
    data_root: String,
    loaded: IndexMap<String, Option<Arc<PropKind>>>,
}

impl PropKinds {
    /// Where the Godot game keeps them: what a prop's problem names.
    pub const GODOT_DIRECTORY: &str = "res://data/props";

    /// The kinds in the Data folder at a path.
    pub fn new(data_root: &str) -> Self {
        todo!()
    }

    /// The kind of a name (Data/props/NAME.json), loaded once; null when there is none.
    pub fn named(&mut self, kind_name: &str) -> Option<Arc<PropKind>> {
        todo!()
    }

    /// Every kind there is, by name, in name order.
    pub fn names(&self) -> Vec<String> {
        todo!()
    }
}
