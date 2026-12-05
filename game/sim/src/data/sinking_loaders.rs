//! Reads the sinking's resources from their exported JSON: one function a class, each taking
//! the object and where it is, reading every field the class has in the Godot game and refusing
//! any other (DataReader). A class holding another's calls its loader, so a ship's layout, once
//! it is ported, reads her structure with ReadShipStructure and a scenario its bands with
//! ReadHitBands.
//!
//! Ported from the C# `Data/SinkingLoaders.cs`; bodies are `todo!()` until its work package
//! (docs/port-plan.md) fills them.

use crate::data::data_files::DataFiles;
use crate::data::json_value::JsonValue;
use crate::sink_event::SinkEvent;
use crate::sink_keyframe::SinkKeyframe;
use crate::sink_scenario::SinkScenario;
use crate::sinking::flood_cell::FloodCell;
use crate::sinking::girder_strength::GirderStrength;
use crate::sinking::hit_bands::HitBands;
use crate::sinking::hull_section::HullSection;
use crate::sinking::iceberg_hit::IcebergHit;
use crate::sinking::mass_item::MassItem;
use crate::sinking::sea_physics::SeaPhysics;
use crate::sinking::ship_fitting::ShipFitting;
use crate::sinking::ship_opening::ShipOpening;
use crate::sinking::ship_structure::ShipStructure;
use crate::sinking::ship_wall::ShipWall;
use crate::sinking::sink_pacing::SinkPacing;
use crate::sinking::weak_spot::WeakSpot;
use std::sync::Arc;

/// Reads the sinking's resources from their exported JSON: one function a class, each taking the object and where it is, reading every field the class has in the Godot game and refusing any other (DataReader). A class holding another's calls its loader, so a ship's layout, once it is ported, reads her structure with ReadShipStructure and a scenario its bands with ReadHitBands.
pub struct SinkingLoaders;

impl SinkingLoaders {
    pub fn read_ship_structure(value: &JsonValue, where_: &str) -> Arc<ShipStructure> {
        todo!()
    }

    pub fn read_hull_section(value: &JsonValue, where_: &str) -> HullSection {
        todo!()
    }

    pub fn read_flood_cell(value: &JsonValue, where_: &str) -> FloodCell {
        todo!()
    }

    pub fn read_ship_wall(value: &JsonValue, where_: &str) -> ShipWall {
        todo!()
    }

    pub fn read_ship_opening(value: &JsonValue, where_: &str) -> ShipOpening {
        todo!()
    }

    pub fn read_mass_item(value: &JsonValue, where_: &str) -> MassItem {
        todo!()
    }

    pub fn read_ship_fitting(value: &JsonValue, where_: &str) -> ShipFitting {
        todo!()
    }

    pub fn read_girder_strength(value: &JsonValue, where_: &str) -> Arc<GirderStrength> {
        todo!()
    }

    pub fn read_weak_spot(value: &JsonValue, where_: &str) -> WeakSpot {
        todo!()
    }

    pub fn read_iceberg_hit(value: &JsonValue, where_: &str) -> Arc<IcebergHit> {
        todo!()
    }

    pub fn read_hit_bands(value: &JsonValue, where_: &str) -> Arc<HitBands> {
        todo!()
    }

    /// A sinking scenario. Its pacing, its bands and its explicit hit may each be a file of their own ({"external": path}), which files reads; none is needed where each is inline or null.
    /// C# defaults: files = null.
    pub fn read_sink_scenario(
        value: &JsonValue,
        where_: &str,
        files: Option<&DataFiles>,
    ) -> Arc<SinkScenario> {
        todo!()
    }

    pub fn read_sink_keyframe(value: &JsonValue, where_: &str) -> SinkKeyframe {
        todo!()
    }

    pub fn read_sink_event(value: &JsonValue, where_: &str) -> SinkEvent {
        todo!()
    }

    pub fn read_sink_pacing(value: &JsonValue, where_: &str) -> Arc<SinkPacing> {
        todo!()
    }

    pub fn read_sea_physics(value: &JsonValue, where_: &str) -> Arc<SeaPhysics> {
        todo!()
    }
}
