//! A ship layout's classes from JSON: every field the Godot class has, and no other.

use std::sync::Arc;

use crate::data::data_exception::DataError;
use crate::data::data_reader::DataReader;
use crate::data::json_value::JsonValue;
use crate::data::sinking_loaders::SinkingLoaders;
use crate::prop_kind::{Loosened, PropKind};
use crate::prop_kinds::PropKinds;
use crate::ship_blocker::{BlockerShape, ShipBlocker};
use crate::ship_bonus_spot::{FromStart, ShipBonusSpot};
use crate::ship_ladder::ShipLadder;
use crate::ship_layout::ShipLayout;
use crate::ship_lift::ShipLift;
use crate::ship_platform::ShipPlatform;
use crate::ship_prop::ShipProp;
use crate::ship_railing::ShipRailing;
use crate::ship_ramp::{RampAxis, ShipRamp};
use crate::ship_room::ShipRoom;
use crate::vec2::Vec2;

pub struct ShipLoaders;

impl ShipLoaders {
    fn read_ship_platform(value: &JsonValue, where_: &str) -> Result<ShipPlatform, DataError> {
        let mut reader = DataReader::new(value, "ShipPlatform", where_)?;
        let platform = ShipPlatform {
            name: reader.read_string("name")?,
            area: reader.read_rect2("area")?,
            height: reader.read_double("height")?,
            slab: reader.read_bool("slab")?,
            fitted: reader.read_bool("fitted")?,
        };
        reader.end()?;
        Ok(platform)
    }

    fn read_ship_ramp(value: &JsonValue, where_: &str) -> Result<ShipRamp, DataError> {
        let mut reader = DataReader::new(value, "ShipRamp", where_)?;
        let ramp = ShipRamp {
            area: reader.read_rect2("area")?,
            axis: if reader.read_enum("axis", 2)? == 0 {
                RampAxis::X
            } else {
                RampAxis::Z
            },
            start_height: reader.read_double("start_height")?,
            end_height: reader.read_double("end_height")?,
            fitted: reader.read_bool("fitted")?,
            open: reader.has("open") && reader.read_bool("open")?,
        };
        reader.end()?;
        Ok(ramp)
    }

    fn read_ship_blocker(value: &JsonValue, where_: &str) -> Result<ShipBlocker, DataError> {
        let mut reader = DataReader::new(value, "ShipBlocker", where_)?;
        let blocker = ShipBlocker {
            shape: if reader.read_enum("shape", 2)? == 0 {
                BlockerShape::Box
            } else {
                BlockerShape::Cylinder
            },
            area: reader.read_rect2("area")?,
            centre: reader.read_vec2("centre")?,
            radius: reader.read_double("radius")?,
            bottom: reader.read_double("bottom")?,
            top: reader.read_double("top")?,
            fitted: reader.read_bool("fitted")?,
            name: reader.read_string("name")?,
            loose: reader.has("loose") && reader.read_bool("loose")?,
            prop: -1,
        };
        reader.end()?;
        Ok(blocker)
    }

    /// A box of her goods, told by its area and heights alone.
    fn read_ship_stow(value: &JsonValue, where_: &str) -> Result<ShipBlocker, DataError> {
        let mut reader = DataReader::new(value, "ShipStow", where_)?;
        let stow = ShipBlocker {
            area: reader.read_rect2("area")?,
            bottom: reader.read_double("bottom")?,
            top: reader.read_double("top")?,
            fitted: true,
            ..ShipBlocker::default()
        };
        reader.end()?;
        Ok(stow)
    }

    fn read_ship_railing(value: &JsonValue, where_: &str) -> Result<ShipRailing, DataError> {
        let mut reader = DataReader::new(value, "ShipRailing", where_)?;
        let railing = ShipRailing {
            platform: reader.read_int("platform")?,
            from: reader.read_vec2("from")?,
            to: reader.read_vec2("to")?,
        };
        reader.end()?;
        Ok(railing)
    }

    fn read_ship_ladder(value: &JsonValue, where_: &str) -> Result<ShipLadder, DataError> {
        let mut reader = DataReader::new(value, "ShipLadder", where_)?;
        let ladder = ShipLadder {
            platform: reader.read_int("platform")?,
            from: reader.read_vec2("from")?,
            to: reader.read_vec2("to")?,
        };
        reader.end()?;
        Ok(ladder)
    }

    fn read_ship_bonus_spot(value: &JsonValue, where_: &str) -> Result<ShipBonusSpot, DataError> {
        let mut reader = DataReader::new(value, "ShipBonusSpot", where_)?;
        let spot = ShipBonusSpot {
            point: reader.read_vec3("point")?,
            room: reader.read_int("room")?,
            from_start: match reader.has("from_start") {
                true => FromStart::ALL[reader.read_enum("from_start", 3)? as usize],
                false => FromStart::No,
            },
        };
        reader.end()?;
        Ok(spot)
    }

    fn read_ship_lift(value: &JsonValue, where_: &str) -> Result<ShipLift, DataError> {
        let mut reader = DataReader::new(value, "ShipLift", where_)?;
        let lift = ShipLift {
            name: reader.read_string("name")?,
            landings: reader.read_double_array("landings")?,
            from: reader.read_vec2("from")?,
            to: reader.read_vec2("to")?,
            gate_height: reader.read_double("gate_height")?,
            ahead: reader.read_double("ahead")?,
        };
        reader.end()?;
        Ok(lift)
    }

    /// Her structure is `None` on a ship the physics does not float.
    pub fn read_ship_layout(
        value: &JsonValue,
        where_: &str,
        kinds: Option<&Arc<PropKinds>>,
    ) -> Result<ShipLayout, DataError> {
        let mut reader = DataReader::new(value, "ShipLayout", where_)?;
        let mut layout = ShipLayout {
            freeboard: reader.read_double("freeboard")?,
            deck_thickness: reader.read_double("deck_thickness")?,
            platforms: reader.read_list("platforms", Self::read_ship_platform)?,
            ramps: reader.read_list("ramps", Self::read_ship_ramp)?,
            blockers: reader.read_list("blockers", Self::read_ship_blocker)?,
            railings: reader.read_list("railings", Self::read_ship_railing)?,
            ladders: reader.read_list("ladders", Self::read_ship_ladder)?,
            spawns: reader.read_vec3_array("spawns")?,
            min_seats: reader.read_int("min_seats")?,
            max_seats: reader.read_int("max_seats")?,
            ..ShipLayout::default()
        };
        layout.props = reader.read_list("props", Self::read_ship_prop)?;
        for prop in &mut layout.props {
            prop.kinds = kinds.cloned();
        }

        layout.rooms = reader.read_list("rooms", Self::read_ship_room)?;
        layout.bonus_spots = reader.read_list("bonus_spots", Self::read_ship_bonus_spot)?;
        if reader.has("lifts") {
            layout.lifts = reader.read_list("lifts", Self::read_ship_lift)?;
        }

        if reader.has("stows") {
            layout.stows = reader.read_list("stows", Self::read_ship_stow)?;
        }

        layout.dressed = reader.read_bool("dressed")?;
        layout.white_above = reader.read_double("white_above")?;
        if let Some(structure) = reader.read_object("structure")? {
            layout.structure = Some(Arc::new(SinkingLoaders::read_ship_structure(
                structure,
                &reader.at("structure"),
            )?));
        }

        reader.end()?;
        Ok(layout)
    }

    fn read_ship_room(value: &JsonValue, where_: &str) -> Result<ShipRoom, DataError> {
        let mut reader = DataReader::new(value, "ShipRoom", where_)?;
        let room = ShipRoom {
            name: reader.read_string("name")?,
            area: reader.read_rect2("area")?,
            floor_height: reader.read_double("floor_height")?,
            crawl_space: reader.read_bool("crawl_space")?,
        };
        reader.end()?;
        Ok(room)
    }

    fn read_ship_prop(value: &JsonValue, where_: &str) -> Result<ShipProp, DataError> {
        let mut reader = DataReader::new(value, "ShipProp", where_)?;
        let made = ShipProp {
            kind: reader.read_string("kind")?,
            railing: reader.read_int("railing")?,
            pos: reader.read_vec3("pos")?,
            facing_deg: reader.read_double("facing_deg")?,
            radius: reader.read_double("radius")?,
            height: reader.read_double("height")?,
            mass: reader.read_double("mass")?,
            grip_angle_deg: reader.read_double("grip_angle_deg")?,
            friction: reader.read_double("friction")?,
            half: match reader.has("half") {
                true => reader.read_vec2("half")?,
                false => Vec2::ZERO,
            },
            ..ShipProp::default()
        };
        reader.end()?;
        Ok(made)
    }

    pub fn read_prop_kind(value: &JsonValue, where_: &str) -> Result<PropKind, DataError> {
        let mut reader = DataReader::new(value, "PropKind", where_)?;
        let made = PropKind {
            holdable: reader.read_bool("holdable")?,
            solid: reader.read_bool("solid")?,
            lid: reader.read_bool("lid")?,
            radius: reader.read_double("radius")?,
            height: reader.read_double("height")?,
            draft: reader.read_double("draft")?,
            floats_aboard: reader.read_bool("floats_aboard")?,
            gives_way: reader.read_bool("gives_way")?,
            harmless: reader.read_bool("harmless")?,
            carry_walk: reader.read_double("carry_walk")?,
            carry_brace: reader.read_bool("carry_brace")?,
            carry_charge: reader.read_bool("carry_charge")?,
            loose_on_charge: reader.read_bool("loose_on_charge")?,
            afloat: reader.read_bool("afloat")?,
            sea_cold_rate: reader.read_double("sea_cold_rate")?,
            loosened: match reader.has("loosened") {
                true => Self::read_loosened(reader.raw("loosened")?, &reader.at("loosened"))?,
                false => Loosened::default(),
            },
        };
        reader.end()?;
        Ok(made)
    }

    fn read_loosened(value: &JsonValue, where_: &str) -> Result<Loosened, DataError> {
        let mut reader = DataReader::new(value, "Loosened", where_)?;
        let made = Loosened {
            density: reader.read_double("density")?,
            grip_angle_deg: reader.read_double("grip_angle_deg")?,
            friction: reader.read_double("friction")?,
            corner: reader.read_double("corner")?,
            sunk_share: reader.read_double("sunk_share")?,
        };
        reader.end()?;
        Ok(made)
    }
}
