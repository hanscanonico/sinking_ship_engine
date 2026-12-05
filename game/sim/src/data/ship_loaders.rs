//! Reads the parts of a ship's layout from their exported JSON: one function a class, each
//! taking the object and where it is, reading every field the class has in the Godot game and
//! refusing any other (DataReader); the layout itself, whole, with her rooms, her props and her
//! structure.
//!
//! Ported from the C# `Data/ShipLoaders.cs`; bodies are `todo!()` until its work package
//! (docs/port-plan.md) fills them.

use crate::data::json_value::JsonValue;
use crate::prop_kind::PropKind;
use crate::prop_kinds::PropKinds;
use crate::ship_blocker::ShipBlocker;
use crate::ship_bonus_spot::ShipBonusSpot;
use crate::ship_ladder::ShipLadder;
use crate::ship_layout::ShipLayout;
use crate::ship_platform::ShipPlatform;
use crate::ship_prop::ShipProp;
use crate::ship_railing::ShipRailing;
use crate::ship_ramp::ShipRamp;
use crate::ship_room::ShipRoom;
use std::sync::Arc;

/// Reads the parts of a ship's layout from their exported JSON: one function a class, each taking the object and where it is, reading every field the class has in the Godot game and refusing any other (DataReader); the layout itself, whole, with her rooms, her props and her structure.
pub struct ShipLoaders;

impl ShipLoaders {
    pub fn read_ship_platform(value: &JsonValue, where_: &str) -> ShipPlatform {
        todo!()
    }

    pub fn read_ship_ramp(value: &JsonValue, where_: &str) -> ShipRamp {
        todo!()
    }

    pub fn read_ship_blocker(value: &JsonValue, where_: &str) -> ShipBlocker {
        todo!()
    }

    pub fn read_ship_railing(value: &JsonValue, where_: &str) -> ShipRailing {
        todo!()
    }

    pub fn read_ship_ladder(value: &JsonValue, where_: &str) -> ShipLadder {
        todo!()
    }

    pub fn read_ship_bonus_spot(value: &JsonValue, where_: &str) -> ShipBonusSpot {
        todo!()
    }

    /// A ship's layout, whole: every part of her, her rooms, her props — each handed the kinds there are (ShipProp.Kinds), when given — and her structure, null on a ship the physics does not float.
    /// C# defaults: kinds = null.
    pub fn read_ship_layout(
        value: &JsonValue,
        where_: &str,
        kinds: Option<&Arc<PropKinds>>,
    ) -> Arc<ShipLayout> {
        todo!()
    }

    pub fn read_ship_room(value: &JsonValue, where_: &str) -> ShipRoom {
        todo!()
    }

    pub fn read_ship_prop(value: &JsonValue, where_: &str) -> ShipProp {
        todo!()
    }

    pub fn read_prop_kind(value: &JsonValue, where_: &str) -> Arc<PropKind> {
        todo!()
    }
}
