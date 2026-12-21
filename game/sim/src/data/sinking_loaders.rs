//! The sinking's classes from JSON: every field the Godot class has, and no other.

use std::sync::Arc;

use crate::data::data_exception::DataError;
use crate::data::data_files::DataFiles;
use crate::data::data_reader::DataReader;
use crate::data::json_value::JsonValue;
use crate::sink_event::{EventKind, SinkEvent};
use crate::sink_keyframe::SinkKeyframe;
use crate::sink_scenario::SinkScenario;
use crate::sinking::flood_cell::{CellKind, FloodCell};
use crate::sinking::girder_strength::GirderStrength;
use crate::sinking::hit_bands::{HitBands, WoundCause};
use crate::sinking::hull_section::HullSection;
use crate::sinking::iceberg_hit::IcebergHit;
use crate::sinking::mass_item::MassItem;
use crate::sinking::sea_physics::SeaPhysics;
use crate::sinking::ship_fitting::{FittingKind, ShipFitting};
use crate::sinking::ship_opening::{OpeningKind, OpeningStart, ShipOpening};
use crate::sinking::ship_structure::ShipStructure;
use crate::sinking::ship_wall::{ShipWall, WallAxis};
use crate::sinking::sink_pacing::SinkPacing;
use crate::sinking::weak_spot::WeakSpot;

pub struct SinkingLoaders;

/// `read_enum` has held it to the count already.
fn of<T>(value: Option<T>) -> T {
    value.expect("read_enum holds a value to its enum's count")
}

impl SinkingLoaders {
    pub fn read_ship_structure(
        value: &JsonValue,
        where_: &str,
    ) -> Result<ShipStructure, DataError> {
        let mut reader = DataReader::new(value, "ShipStructure", where_)?;
        // ShipStructure keeps a private cache (its ends), so it is filled field by field.
        let mut structure = ShipStructure::default();
        structure.waterline_y = reader.read_double("waterline_y")?;
        structure.keel_y = reader.read_double("keel_y")?;
        structure.sections = reader.read_list("sections", Self::read_hull_section)?;
        structure.section_tolerance = reader.read_double("section_tolerance")?;
        structure.cells = reader.read_list("cells", Self::read_flood_cell)?;
        structure.walls = reader.read_list("walls", Self::read_ship_wall)?;
        structure.openings = reader.read_list("openings", Self::read_ship_opening)?;
        structure.mass = reader.read_list("mass", Self::read_mass_item)?;
        structure.roll_radius = reader.read_double("roll_radius")?;
        structure.pitch_radius = reader.read_double("pitch_radius")?;
        structure.added_mass = reader.read_double("added_mass")?;
        structure.heave_damping = reader.read_double("heave_damping")?;
        structure.roll_damping = reader.read_double("roll_damping")?;
        structure.pitch_damping = reader.read_double("pitch_damping")?;
        structure.fittings = reader.read_list("fittings", Self::read_ship_fitting)?;
        if let Some(strength) = reader.read_object("strength")? {
            structure.strength = Some(Arc::new(Self::read_girder_strength(
                strength,
                &reader.at("strength"),
            )?));
        }

        structure.hit_zone_x = reader.read_vec2("hit_zone_x")?;
        structure.hit_zone_y = reader.read_vec2("hit_zone_y")?;
        if let Some(sure_hit) = reader.read_object("sure_hit")? {
            structure.sure_hit = Some(Arc::new(Self::read_iceberg_hit(
                sure_hit,
                &reader.at("sure_hit"),
            )?));
        }

        reader.end()?;
        Ok(structure)
    }

    pub fn read_hull_section(value: &JsonValue, where_: &str) -> Result<HullSection, DataError> {
        let mut reader = DataReader::new(value, "HullSection", where_)?;
        let section = HullSection {
            x: reader.read_double("x")?,
            length: reader.read_double("length")?,
            outline: reader.read_vec2_array("outline")?,
        };
        reader.end()?;
        Ok(section)
    }

    pub fn read_flood_cell(value: &JsonValue, where_: &str) -> Result<FloodCell, DataError> {
        let mut reader = DataReader::new(value, "FloodCell", where_)?;
        let cell = FloodCell {
            name: reader.read_string("name")?,
            low: reader.read_vec3("low")?,
            high: reader.read_vec3("high")?,
            kind: of(CellKind::from_i32(
                reader.read_enum("kind", FloodCell::KIND_COUNT)?,
            )),
            permeability: reader.read_double("permeability")?,
            shape: reader.read_double("shape")?,
            sideways: reader.read_double("sideways")?,
            rooms: reader.read_strings("rooms")?,
            leak_area: reader.read_double("leak_area")?,
            shipping_edges: reader.read_vec3_array("shipping_edges")?,
        };
        reader.end()?;
        Ok(cell)
    }

    pub fn read_ship_wall(value: &JsonValue, where_: &str) -> Result<ShipWall, DataError> {
        let mut reader = DataReader::new(value, "ShipWall", where_)?;
        let wall = ShipWall {
            name: reader.read_string("name")?,
            axis: of(WallAxis::from_i32(reader.read_enum("axis", 2)?)),
            at: reader.read_double("at")?,
            span: reader.read_vec2("span")?,
            bottom: reader.read_double("bottom")?,
            top: reader.read_double("top")?,
            collapse_head: reader.read_double("collapse_head")?,
            leak_head: reader.read_double("leak_head")?,
            leak_area: reader.read_double("leak_area")?,
            cells: reader.read_strings("cells")?,
        };
        reader.end()?;
        Ok(wall)
    }

    pub fn read_ship_opening(value: &JsonValue, where_: &str) -> Result<ShipOpening, DataError> {
        let mut reader = DataReader::new(value, "ShipOpening", where_)?;
        let opening = ShipOpening {
            name: reader.read_string("name")?,
            kind: of(OpeningKind::from_i32(
                reader.read_enum("kind", ShipOpening::KIND_COUNT)?,
            )),
            joins: reader.read_strings("joins")?,
            centre: reader.read_vec3("centre")?,
            size: reader.read_vec3("size")?,
            area: reader.read_double("area")?,
            starts: of(OpeningStart::from_i32(reader.read_enum("starts", 2)?)),
            flip_chance: reader.read_double("flip_chance")?,
            shuts_at_hit: reader.read_bool("shuts_at_hit")?,
            shut_time: reader.read_double("shut_time")?,
            leak_head: reader.read_double("leak_head")?,
            collapse_head: reader.read_double("collapse_head")?,
            leak_area: reader.read_double("leak_area")?,
            opens_toward: reader.read_string("opens_toward")?,
        };
        reader.end()?;
        Ok(opening)
    }

    pub fn read_mass_item(value: &JsonValue, where_: &str) -> Result<MassItem, DataError> {
        let mut reader = DataReader::new(value, "MassItem", where_)?;
        let item = MassItem {
            name: reader.read_string("name")?,
            mass: reader.read_double("mass")?,
            centre: reader.read_vec3("centre")?,
            along: reader.read_vec2("along")?,
        };
        reader.end()?;
        Ok(item)
    }

    pub fn read_ship_fitting(value: &JsonValue, where_: &str) -> Result<ShipFitting, DataError> {
        let mut reader = DataReader::new(value, "ShipFitting", where_)?;
        let fitting = ShipFitting {
            kind: of(FittingKind::from_i32(reader.read_enum("kind", 4)?)),
            name: reader.read_string("name")?,
            side: reader.read_int("side")?,
            x: reader.read_double("x")?,
            list_limit_deg: reader.read_double("list_limit_deg")?,
            trim_limit_deg: reader.read_double("trim_limit_deg")?,
            base: reader.read_vec3("base")?,
            height: reader.read_double("height")?,
            radius: reader.read_double("radius")?,
            fall_time: reader.read_double("fall_time")?,
            crushes: reader.read_strings("crushes")?,
            drowns_at: reader.read_double("drowns_at")?,
            recovers_deg: reader.read_double("recovers_deg")?,
            emergency_minutes: reader.read_double("emergency_minutes")?,
            emergency_cells: reader.read_strings("emergency_cells")?,
            boiler_cells: reader.read_strings("boiler_cells")?,
            cell: reader.read_string("cell")?,
            rate: reader.read_double("rate")?,
        };
        reader.end()?;
        Ok(fitting)
    }

    pub fn read_girder_strength(
        value: &JsonValue,
        where_: &str,
    ) -> Result<GirderStrength, DataError> {
        let mut reader = DataReader::new(value, "GirderStrength", where_)?;
        let strength = GirderStrength {
            hog: reader.read_double("hog")?,
            sag: reader.read_double("sag")?,
            weak: reader.read_list("weak", Self::read_weak_spot)?,
        };
        reader.end()?;
        Ok(strength)
    }

    pub fn read_weak_spot(value: &JsonValue, where_: &str) -> Result<WeakSpot, DataError> {
        let mut reader = DataReader::new(value, "WeakSpot", where_)?;
        let spot = WeakSpot {
            name: reader.read_string("name")?,
            x: reader.read_double("x")?,
            share: reader.read_double("share")?,
            wrecks: reader.read_strings("wrecks")?,
        };
        reader.end()?;
        Ok(spot)
    }

    pub fn read_iceberg_hit(value: &JsonValue, where_: &str) -> Result<IcebergHit, DataError> {
        let mut reader = DataReader::new(value, "IcebergHit", where_)?;
        let hit = IcebergHit {
            moment: reader.read_double("moment")?,
            side: reader.read_int("side")?,
            start_x: reader.read_double("start_x")?,
            length: reader.read_double("length")?,
            depth_start: reader.read_double("depth_start")?,
            depth_end: reader.read_double("depth_end")?,
            width: reader.read_double("width")?,
            bite: reader.read_double("bite")?,
            jammed: reader.read_strings("jammed")?,
            left_open: reader.read_strings("left_open")?,
            ..IcebergHit::default()
        };
        reader.end()?;
        Ok(hit)
    }

    pub fn read_hit_bands(value: &JsonValue, where_: &str) -> Result<HitBands, DataError> {
        let mut reader = DataReader::new(value, "HitBands", where_)?;
        let mut bands = HitBands {
            moment: reader.read_vec2("moment")?,
            starboard: reader.read_double("starboard")?,
            start_x: reader.read_vec2("start_x")?,
            length: reader.read_vec2("length")?,
            depth: reader.read_vec2("depth")?,
            width: reader.read_vec2("width")?,
            bite: reader.read_vec2("bite")?,
            unevenness: reader.read_vec2("unevenness")?,
            least_run: reader.read_double("least_run")?,
            weakens_within: reader.read_double("weakens_within")?,
            weakened_to: reader.read_double("weakened_to")?,
            ..HitBands::default()
        };
        if reader.has("causes") {
            bands.wounds = reader.read_vec2("wounds")?;
            bands.causes = reader
                .read_list("causes", Self::read_wound_cause)?
                .into_iter()
                .map(Arc::new)
                .collect();
        }

        reader.end()?;
        Ok(bands)
    }

    pub fn read_wound_cause(value: &JsonValue, where_: &str) -> Result<WoundCause, DataError> {
        let mut reader = DataReader::new(value, "WoundCause", where_)?;
        let cause = WoundCause {
            name: reader.read_string("name")?,
            told: reader.read_string("told")?,
            weight: reader.read_double("weight")?,
            breach: reader.read_bool("breach")?,
            mirrored: reader.read_bool("mirrored")?,
            starboard: reader.read_double("starboard")?,
            start_x: reader.read_vec2("start_x")?,
            length: reader.read_vec2("length")?,
            depth: reader.read_vec2("depth")?,
            width: reader.read_vec2("width")?,
            bite: reader.read_vec2("bite")?,
            with: reader.read_strings("with")?,
        };
        reader.end()?;
        Ok(cause)
    }

    /// Pacing, bands and hit may each be `{"external": path}`, read from `files`.
    pub fn read_sink_scenario(
        value: &JsonValue,
        where_: &str,
        files: Option<&DataFiles>,
    ) -> Result<SinkScenario, DataError> {
        let mut reader = DataReader::new(value, "SinkScenario", where_)?;
        let mut scenario = SinkScenario {
            pivot: reader.read_vec3("pivot")?,
            starts_at: reader.read_double("starts_at")?,
            keyframes: reader.read_list("keyframes", Self::read_sink_keyframe)?,
            events: reader.read_list("events", Self::read_sink_event)?,
            ..SinkScenario::default()
        };
        if let Some(hit) = reader.read_object("hit")? {
            scenario.hit = Some(Arc::new(DataFiles::read(
                hit,
                &reader.at("hit"),
                files,
                Self::read_hit_bands,
            )?));
        }

        if let Some(explicit_hit) = reader.read_object("explicit_hit")? {
            scenario.explicit_hit = Some(Arc::new(DataFiles::read(
                explicit_hit,
                &reader.at("explicit_hit"),
                files,
                Self::read_iceberg_hit,
            )?));
        }

        scenario.sea_depth = reader.read_double("sea_depth")?;
        scenario.wave_height = reader.read_vec2("wave_height")?;
        if reader.has("swell_chance") {
            scenario.swell_chance = reader.read_double("swell_chance")?;
        }

        scenario.clock = reader.read_double("clock")?;
        if let Some(pacing) = reader.read_object("pacing")? {
            scenario.pacing = Some(Arc::new(DataFiles::read(
                pacing,
                &reader.at("pacing"),
                files,
                Self::read_sink_pacing,
            )?));
        }

        scenario.bake_cap = reader.read_double("bake_cap")?;
        scenario.sinks_within = reader.read_double("sinks_within")?;
        if reader.has("sinks_after") {
            scenario.sinks_after = reader.read_double("sinks_after")?;
            scenario.sinks_typically = reader.read_double("sinks_typically")?;
        }

        scenario.quick_redraws = reader.read_int("quick_redraws")?;
        scenario.bakes = reader.read_int("bakes")?;
        scenario.rungs = reader.read_int("rungs")?;
        scenario.spare_deck = reader.read_double("spare_deck")?;
        scenario.quick_failing = reader.read_double("quick_failing")?;
        reader.end()?;
        Ok(scenario)
    }

    pub fn read_sink_keyframe(value: &JsonValue, where_: &str) -> Result<SinkKeyframe, DataError> {
        let mut reader = DataReader::new(value, "SinkKeyframe", where_)?;
        let keyframe = SinkKeyframe {
            at: reader.read_double("at")?,
            sink: reader.read_double("sink")?,
            trim_deg: reader.read_double("trim_deg")?,
            heel_deg: reader.read_double("heel_deg")?,
            phase: reader.read_string("phase")?,
        };
        reader.end()?;
        Ok(keyframe)
    }

    pub fn read_sink_event(value: &JsonValue, where_: &str) -> Result<SinkEvent, DataError> {
        let mut reader = DataReader::new(value, "SinkEvent", where_)?;
        let sink_event = SinkEvent {
            kind: of(EventKind::from_i32(
                reader.read_enum("kind", SinkEvent::KIND_COUNT)?,
            )),
            at: reader.read_double("at")?,
            warning: reader.read_double("warning")?,
            heel_deg: reader.read_double("heel_deg")?,
            duration: reader.read_double("duration")?,
            platform: reader.read_string("platform")?,
            railing: reader.read_int("railing")?,
        };
        reader.end()?;
        Ok(sink_event)
    }

    pub fn read_sink_pacing(value: &JsonValue, where_: &str) -> Result<SinkPacing, DataError> {
        let mut reader = DataReader::new(value, "SinkPacing", where_)?;
        let mut pacing = SinkPacing {
            length: reader.read_double("length")?,
            opening_until: reader.read_double("opening_until")?,
            middle_until: reader.read_double("middle_until")?,
            plunge_from: reader.read_double("plunge_from")?,
            opening_share: reader.read_double("opening_share")?,
            middle_share: reader.read_double("middle_share")?,
            plunge_least: reader.read_double("plunge_least")?,
            slowest: reader.read_double("slowest")?,
            fastest: reader.read_double("fastest")?,
            ..SinkPacing::default()
        };
        if reader.has("length_least") {
            pacing.length_least = reader.read_double("length_least")?;
            pacing.length_most = reader.read_double("length_most")?;
        }

        reader.end()?;
        Ok(pacing)
    }

    pub fn read_sea_physics(value: &JsonValue, where_: &str) -> Result<SeaPhysics, DataError> {
        let mut reader = DataReader::new(value, "SeaPhysics", where_)?;
        let mut sea = SeaPhysics {
            gravity: reader.read_double("gravity")?,
            sea_density: reader.read_double("sea_density")?,
            air_density: reader.read_double("air_density")?,
            air_pressure: reader.read_double("air_pressure")?,
            discharge: reader.read_double("discharge")?,
            full_surface: reader.read_double("full_surface")?,
            sink_drag: reader.read_double("sink_drag")?,
            gone_depth: reader.read_double("gone_depth")?,
            permeability_accommodation: reader.read_double("permeability_accommodation")?,
            permeability_machinery: reader.read_double("permeability_machinery")?,
            permeability_cargo: reader.read_double("permeability_cargo")?,
            permeability_stores: reader.read_double("permeability_stores")?,
            permeability_void: reader.read_double("permeability_void")?,
            permeability_bunker: reader.read_double("permeability_bunker")?,
            permeability_open_well: reader.read_double("permeability_open_well")?,
            shipping_discharge: reader.read_double("shipping_discharge")?,
            wave_reach: reader.read_double("wave_reach")?,
            spread_froude: reader.read_double("spread_froude")?,
            steel_density: reader.read_double("steel_density")?,
            seabed_contacts: reader.read_int("seabed_contacts")?,
            seabed_sink: reader.read_double("seabed_sink")?,
            seabed_friction: reader.read_double("seabed_friction")?,
            step_min: reader.read_double("step_min")?,
            step_max: reader.read_double("step_max")?,
            step_list_deg: reader.read_double("step_list_deg")?,
            step_trim_deg: reader.read_double("step_trim_deg")?,
            step_sink: reader.read_double("step_sink")?,
            lurch_rate_deg: reader.read_double("lurch_rate_deg")?,
            lurch_warning: reader.read_double("lurch_warning")?,
            keep_level: reader.read_double("keep_level")?,
            keep_turn_deg: reader.read_double("keep_turn_deg")?,
            keep_air: reader.read_double("keep_air")?,
            pocket_least: reader.read_double("pocket_least")?,
            creak_share: reader.read_double("creak_share")?,
            fall_warning: reader.read_double("fall_warning")?,
            stressed_share: reader.read_double("stressed_share")?,
            lamp_drop: reader.read_double("lamp_drop")?,
            hinge_keeps: reader.read_double("hinge_keeps")?,
            hinge_seconds: reader.read_double("hinge_seconds")?,
            most_pieces: reader.read_int("most_pieces")?,
            shortest_piece: reader.read_double("shortest_piece")?,
            tear: reader.read_double("tear")?,
            flooding: reader.read_bool("flooding")?,
            attitude: reader.read_bool("attitude")?,
            air: reader.read_bool("air")?,
            failures: reader.read_bool("failures")?,
            bending: reader.read_bool("bending")?,
            capsized_movement: reader.read_bool("capsized_movement")?,
            breaking: reader.read_bool("breaking")?,
            ..SeaPhysics::default()
        };
        if reader.has("pressure") {
            sea.pressure = reader.read_bool("pressure")?;
            sea.strain_share = reader.read_double("strain_share")?;
            sea.burst_warning = reader.read_double("burst_warning")?;
        }

        reader.end()?;
        Ok(sea)
    }
}
