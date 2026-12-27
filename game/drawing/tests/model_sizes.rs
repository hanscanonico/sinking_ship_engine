//! The drawing's model sizes held to assets/models/*.glb, each part in its own glTF space.

use drawing::furniture_kind::OVERMANTEL;
use drawing::machinery::{FRONT_CIRCLE, FRONT_DEPTH};
use drawing::{
    cabin_fittings as cabin, casement_places, corridor_fittings as corridor, deck_fittings as deck,
    deck_life as life, door_fittings as door, engine_gratings, furniture_boxes,
    furniture_fittings as furniture, gear_fittings as gear, hall_suites as halls, hold_dressing,
    hold_fittings as hold, house_dressing as houses, lower_fittings as lower,
    machinery_fittings as machinery, masts, mooring_fittings as mooring, poles,
    port_fittings as port, port_parts, public_fittings as public, quadrant_davits as davits,
    rig_fittings as rig, rig_line, room_dressing, room_style, sail_rig as sail,
    service_fittings as service, stair_fittings as stair, steam_lines, stern_gear as stern,
    titanic_fittings as titanic, vent_fittings as vent, wall_dresser,
};
use glam::{Mat4, Vec3};
use std::collections::HashMap;

#[derive(Clone, Copy)]
pub(crate) struct Bounds {
    pub(crate) lo: Vec3,
    pub(crate) hi: Vec3,
}

/// Every part of every model file, by name.
pub(crate) fn every_part() -> HashMap<String, Bounds> {
    let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/models");
    let files = std::fs::read_dir(folder).expect("her models");
    let paths = files.map(|file| file.expect("a model file").path());
    paths
        .filter(|path| path.extension().is_some_and(|kind| kind == "glb"))
        .filter_map(|path| Some(path.file_stem()?.to_str()?.to_owned()))
        .flat_map(|file| parts(&file))
        .collect()
}

/// glTF: x across, y up, z out of its wall.
#[derive(Clone, Copy, Debug)]
enum Measure {
    Long,
    Deep,
    Top,
    Foot,
    Drop,
    Tall,
    Half,
    Left,
    Right,
    Side,
    Out,
    Radius,
    Back,
}

impl Measure {
    fn of(self, b: Bounds) -> f64 {
        let (lo, hi) = (b.lo.as_dvec3(), b.hi.as_dvec3());
        match self {
            Measure::Long => hi.x - lo.x,
            Measure::Deep => hi.z - lo.z,
            Measure::Top => hi.y,
            Measure::Foot => lo.y,
            Measure::Drop => -lo.y,
            Measure::Tall => hi.y - lo.y,
            Measure::Half => hi.x.max(-lo.x),
            Measure::Left => -lo.x,
            Measure::Right => hi.x,
            Measure::Side => hi.z.max(-lo.z),
            Measure::Out => hi.z,
            Measure::Radius => hi.x.max(-lo.x).max(hi.z).max(-lo.z),
            Measure::Back => -lo.z,
        }
    }
}

#[derive(Clone, Copy, Debug)]
enum Fit {
    Equal,
    /// A clearance: short of the model by DEFAULT at most, over it by the tolerance at most.
    Covers,
    /// A box the part is made to: the model never past it by more than the tolerance.
    Inside,
}

const DEFAULT: f64 = 0.005;

/// f32 models read back to f64: a few millionths either way are not a size.
const READ: f64 = 1e-4;

struct Row {
    name: String,
    value: f64,
    file: &'static str,
    part: &'static str,
    measure: Measure,
    fit: Fit,
    tolerance: f64,
}

macro_rules! row {
    ($value:expr, $file:literal, $part:literal, $measure:ident, $fit:ident) => {
        row!($value, $file, $part, $measure, $fit, DEFAULT)
    };
    ($value:expr, $file:literal, $part:literal, $measure:ident, $fit:ident, $tolerance:expr) => {
        Row {
            name: stringify!($value).replace(' ', ""),
            value: $value as f64,
            file: $file,
            part: $part,
            measure: Measure::$measure,
            fit: Fit::$fit,
            tolerance: $tolerance,
        }
    };
}

/// Long, deep and high, all three as one fit.
macro_rules! boxed {
    ($rows:ident, $value:expr, $file:literal, $part:literal, $fit:ident) => {
        boxed!($rows, $value, $file, $part, $fit, DEFAULT)
    };
    ($rows:ident, $value:expr, $file:literal, $part:literal, $fit:ident, $tolerance:expr) => {
        $rows.push(row!($value.x, $file, $part, Long, $fit, $tolerance));
        $rows.push(row!($value.y, $file, $part, Deep, $fit, $tolerance));
        $rows.push(row!($value.z, $file, $part, Top, $fit, $tolerance));
    };
}

fn rows() -> Vec<Row> {
    let mut rows = vec![
        // tools/models/cabins.py
        row!(cabin::WASH_LEFT, "cabins", "washstand", Left, Covers),
        // Rounded up past the towel rail's end, as cabins.py states it (0.5).
        row!(
            cabin::WASH_RIGHT,
            "cabins",
            "washstand",
            Right,
            Covers,
            0.015
        ),
        row!(cabin::LOCKER_HALF, "cabins", "locker", Half, Equal),
        row!(cabin::COAT_HALF, "furnishings", "greatcoat", Half, Equal),
        row!(cabin::RACK_HALF, "cabins", "luggage_rack", Half, Equal),
        // A head's clearance under the rack, rounded up past its roll's top.
        row!(
            cabin::RACK_TOP,
            "cabins",
            "luggage_rack",
            Top,
            Covers,
            0.025
        ),
        row!(cabin::PICTURE_HALF, "cabins", "picture", Half, Equal),
        row!(cabin::CURTAIN_HEM, "cabins", "curtains", Drop, Equal),
        row!(cabin::CURTAIN_HALF, "cabins", "curtains", Half, Covers),
        row!(cabin::POST_SIDE, "cabins", "berth_post", Long, Equal),
        // tools/models/public.py
        row!(
            public::PILASTER_HALF,
            "public",
            "pilaster_base",
            Half,
            Equal
        ),
        row!(public::BASE_HEIGHT, "public", "pilaster_base", Top, Equal),
        row!(public::CAPITAL_HEIGHT, "public", "capital", Drop, Equal),
        row!(public::SCONCE_HALF, "public", "sconce", Half, Equal),
        row!(public::MIRROR_HALF, "public", "wall_mirror", Half, Covers),
        // Its cresting's top over its middle, rounded up to the centimetre.
        row!(
            public::MIRROR_TOP - public::MIRROR_HEIGHT,
            "public",
            "wall_mirror",
            Top,
            Covers,
            0.01
        ),
        // A bay a bookcase is drawn out to: its cornice overhangs it.
        row!(public::BAY_WIDTH, "public", "bookcase", Long, Inside, 0.025),
        row!(public::BOOKCASE_TOP, "public", "bookcase", Top, Equal),
        row!(public::CLOCK_RADIUS, "public", "wall_clock", Half, Equal),
        row!(public::SIDEBOARD_HALF, "public", "sideboard", Half, Equal),
        row!(public::SIDEBOARD_TOP, "public", "sideboard", Top, Covers),
        row!(public::HATCH_HALF, "public", "serving_hatch", Half, Equal),
        row!(public::NOTICES_HALF, "public", "notice_board", Half, Covers),
        row!(
            public::BASKET_DROP,
            "public",
            "hanging_basket",
            Drop,
            Covers,
            0.01
        ),
        row!(
            public::BASKET_REACH,
            "public",
            "hanging_basket",
            Radius,
            Covers,
            0.01
        ),
        row!(
            room_style::CHANDELIER_DROP,
            "public",
            "chandelier",
            Drop,
            Covers
        ),
        row!(
            room_style::CHANDELIER_REACH,
            "public",
            "chandelier",
            Radius,
            Equal
        ),
        // tools/models/service.py
        row!(service::NICHE_HALF, "service", "niche", Half, Equal),
        row!(service::NICHE_TOP, "service", "niche", Top, Covers),
        row!(service::FRIEZE_DEPTH, "service", "frieze", Top, Equal),
        row!(
            service::LANTERN_DROP,
            "service",
            "bath_lantern",
            Drop,
            Covers
        ),
        // Rounded up past the lantern's arms.
        row!(
            service::LANTERN_REACH,
            "service",
            "bath_lantern",
            Radius,
            Covers,
            0.015
        ),
        row!(
            service::FASCIA_DEEP,
            "service",
            "gallery_fascia",
            Drop,
            Equal
        ),
        row!(service::LINE_BROAD, "service", "court_line", Drop, Equal),
        row!(
            service::RACK_DROP,
            "service",
            "pan_rack",
            Drop,
            Covers,
            0.01
        ),
        row!(service::DRESSER_HALF, "service", "dresser", Half, Equal),
        row!(service::DRESSER_TOP, "service", "dresser", Top, Equal),
        // A bay the bars stand in, a margin either side.
        row!(
            service::BAR_BAY,
            "service",
            "wall_bars",
            Long,
            Inside,
            0.015
        ),
        row!(service::HOLE_BAY, "service", "pigeonholes", Long, Equal),
        row!(service::SACK_TOP, "service", "mail_sack", Top, Equal),
        row!(service::WHEEL_HALF, "service", "wheel_stand", Half, Covers),
        row!(service::WHEEL_TOP, "service", "wheel_stand", Top, Covers),
        row!(service::CASE_HALF, "service", "chart_case", Half, Equal),
        row!(
            service::CASE_TOP,
            "service",
            "chart_case",
            Top,
            Covers,
            0.015
        ),
        row!(service::DADO_HEIGHT, "service", "moorish_dado", Top, Equal),
        // tools/models/corridors.py, machinery.py's fire buckets, doors.py
        row!(
            corridor::LIFEBELT_RADIUS,
            "corridors",
            "lifebelt",
            Half,
            Covers
        ),
        row!(corridor::PLATE_HIGH, "corridors", "sign_plate", Tall, Equal),
        row!(corridor::FRAME_SIDE, "doors", "wood_frame_bar", Left, Equal),
        // The rack's foot sits a few millimetres under its shelf.
        row!(
            wall_dresser::BUCKETS_FOOT,
            "machinery",
            "fire_buckets",
            Foot,
            Equal,
            0.01
        ),
        row!(
            wall_dresser::BUCKETS_FOOT + wall_dresser::BUCKETS_HIGH,
            "machinery",
            "fire_buckets",
            Top,
            Covers
        ),
        row!(
            wall_dresser::BUCKETS_HALF,
            "machinery",
            "fire_buckets",
            Half,
            Equal
        ),
        row!(door::BAR, "doors", "steel_frame_bar", Tall, Equal),
        row!(door::CORNER, "doors", "steel_frame_corner", Right, Equal),
        row!(door::BAND, "doors", "steel_frame_bar", Left, Equal),
        // tools/models/furniture.py's leftovers, holds.py, machinery.py
        row!(
            furniture::CLOTH_HEM,
            "furniture",
            "table_cloth",
            Foot,
            Equal
        ),
        row!(furniture::LEG_MADE, "furniture", "table_leg", Top, Equal),
        row!(
            engine_gratings::PANEL,
            "machinery",
            "floor_grating",
            Long,
            Equal
        ),
        // A lashing hook past the rack's one end.
        row!(hold::RACK_LENGTH, "holds", "cargo_rack", Long, Equal, 0.01),
        row!(FRONT_DEPTH, "machinery", "boiler_front", Out, Inside),
        row!(FRONT_CIRCLE, "machinery", "boiler_front", Long, Equal),
        row!(
            machinery::SHELL_MADE,
            "machinery",
            "boiler_shell",
            Long,
            Equal
        ),
        // tools/models/mooring.py: a coil's box is loose round its fakes.
        row!(
            -mooring::bitts_box().position.x,
            "mooring",
            "mooring_bitts",
            Left,
            Equal
        ),
        row!(
            mooring::bitts_box().end().x,
            "mooring",
            "mooring_bitts",
            Right,
            Equal
        ),
        row!(
            -mooring::bitts_box().position.y,
            "mooring",
            "mooring_bitts",
            Back,
            Equal
        ),
        row!(
            mooring::bitts_box().end().y,
            "mooring",
            "mooring_bitts",
            Out,
            Equal
        ),
        row!(mooring::BITTS_TALL, "mooring", "mooring_bitts", Top, Equal),
        row!(
            -mooring::coil_box().position.x,
            "mooring",
            "rope_coil",
            Left,
            Covers,
            0.02
        ),
        row!(
            mooring::coil_box().end().x,
            "mooring",
            "rope_coil",
            Right,
            Covers,
            0.02
        ),
        row!(
            -mooring::coil_box().position.y,
            "mooring",
            "rope_coil",
            Back,
            Covers,
            0.02
        ),
        row!(
            mooring::coil_box().end().y,
            "mooring",
            "rope_coil",
            Out,
            Covers,
            0.02
        ),
        row!(mooring::COIL_TALL, "mooring", "rope_coil", Top, Inside),
        row!(mooring::HAWSE_RADIUS, "mooring", "deck_pipe", Radius, Equal),
        row!(mooring::PIPE_RISE, "mooring", "deck_pipe", Top, Equal),
        row!(mooring::CHAIN_HALF, "mooring", "chain_cable", Side, Covers),
        row!(
            mooring::CHAIN_TALL,
            "mooring",
            "chain_cable",
            Top,
            Covers,
            0.01
        ),
        // tools/models/masts.py, ports.py, vents.py
        row!(
            masts::MADE_FOR + rig::CROSSTREE_REACH,
            "masts",
            "mast_crosstree",
            Half,
            Equal
        ),
        row!(port_parts::WIDE, "ports", "window_broken", Long, Equal),
        row!(port_parts::HIGH, "ports", "window_broken", Tall, Equal),
        row!(vent::COWL_TALL, "vents", "cowl_vent", Top, Inside),
        row!(vent::MUSHROOM_TALL, "vents", "mushroom_vent", Top, Equal),
        // tools/models/rigging.py, sails.py
        row!(rig_line::LINE_MADE, "rigging", "rig_wire", Tall, Equal),
        row!(rig_line::BOOM_MADE, "rigging", "derrick_boom", Tall, Equal),
        row!(
            rig_line::SPREADER_MADE,
            "rigging",
            "aerial_spreader",
            Deep,
            Equal
        ),
        row!(
            rig_line::GOOSENECK_TALL,
            "rigging",
            "gooseneck_band",
            Right,
            Equal
        ),
        // The hook's point curls a little past HOOK_TALL.
        row!(rig::HOOK_TALL, "rigging", "hook_block", Left, Equal, 0.015),
        row!(sail::DEADEYE_SPAN, "sails", "deadeyes", Right, Equal),
        // The deadeyes' section is a polygon: its flats fall short of its round.
        row!(sail::DEADEYES_THICK, "sails", "deadeyes", Tall, Equal, 0.01),
        row!(rig_line::YARD_MADE, "sails", "yard", Deep, Equal, 0.015),
        row!(sail::CHANNEL_MADE, "sails", "channel", Out, Equal),
        // Its iron rim stands outside TOP_HALF.
        row!(sail::TOP_HALF, "sails", "mast_top", Half, Equal, 0.025),
        // tools/models/machinery.py's steam line: a pipe banded at its ends.
        row!(
            steam_lines::MADE_RADIUS,
            "machinery",
            "steam_pipe",
            Side,
            Equal,
            0.01
        ),
        row!(
            steam_lines::VALVE_LENGTH,
            "machinery",
            "steam_valve",
            Long,
            Equal
        ),
        // tools/models/stairs.py
        row!(stair::TREAD_DEEP, "stairs", "stair_tread", Deep, Equal),
        row!(stair::TREAD_THICK, "stairs", "stair_tread", Drop, Equal),
        row!(
            stair::STRINGER_DEEP,
            "stairs",
            "stair_stringer",
            Tall,
            Equal
        ),
        // tools/models/titanic.py: a window's frame laps its hole by 5 cm all round.
        row!(
            titanic::SCREEN_MADE.x + 0.1,
            "titanic",
            "screen_window",
            Long,
            Equal
        ),
        row!(
            titanic::BRIDGE_MADE.x + 0.1,
            "titanic",
            "bridge_window",
            Long,
            Equal
        ),
        // tools/models/propeller.py, ports.py
        row!(
            stern::BLADE_REACH + stern::HUB,
            "propeller",
            "wing_propeller",
            Top,
            Equal
        ),
        row!(
            stern::BLADE_REACH + stern::HUB,
            "propeller",
            "middle_propeller",
            Top,
            Equal
        ),
        row!(port::DEADLIGHT, "ports", "porthole_inner", Top, Equal),
    ];

    boxed!(
        rows,
        titanic::TELEGRAPH_MADE,
        "titanic",
        "engine_telegraph",
        Inside
    );

    rows.push(row!(
        life::BARREL.wide,
        "deck_life",
        "barrel",
        Long,
        Covers,
        0.07
    ));
    rows.push(row!(
        life::BARREL.deep,
        "deck_life",
        "barrel",
        Deep,
        Covers,
        0.07
    ));
    rows.push(row!(
        life::BARREL.tall,
        "deck_life",
        "barrel",
        Top,
        Covers,
        0.07
    ));
    rows.push(row!(
        life::FISH_BOXES.wide,
        "deck_life",
        "fish_boxes",
        Long,
        Covers,
        0.07
    ));
    rows.push(row!(
        life::FISH_BOXES.deep,
        "deck_life",
        "fish_boxes",
        Deep,
        Covers,
        0.07
    ));
    rows.push(row!(
        life::FISH_BOXES.tall,
        "deck_life",
        "fish_boxes",
        Top,
        Covers,
        0.07
    ));
    rows.push(row!(
        life::LUGGAGE.wide,
        "deck_life",
        "luggage",
        Long,
        Covers,
        0.07
    ));
    rows.push(row!(
        life::LUGGAGE.deep,
        "deck_life",
        "luggage",
        Deep,
        Covers,
        0.07
    ));
    rows.push(row!(
        life::LUGGAGE.tall,
        "deck_life",
        "luggage",
        Top,
        Covers,
        0.07
    ));
    rows.push(row!(
        life::FOLDED.wide,
        "deck_life",
        "folded_chairs",
        Long,
        Covers,
        0.07
    ));
    rows.push(row!(
        life::FOLDED.deep,
        "deck_life",
        "folded_chairs",
        Deep,
        Covers,
        0.07
    ));
    rows.push(row!(
        life::FOLDED.tall,
        "deck_life",
        "folded_chairs",
        Top,
        Covers,
        0.07
    ));
    rows.push(row!(
        life::CHAIR.wide,
        "deck_life",
        "steamer_chair",
        Long,
        Covers,
        0.07
    ));
    rows.push(row!(
        life::CHAIR.deep,
        "deck_life",
        "steamer_chair",
        Deep,
        Covers,
        0.07
    ));
    rows.push(row!(
        life::CHAIR.tall,
        "deck_life",
        "steamer_chair",
        Top,
        Covers,
        0.07
    ));
    rows.push(row!(
        life::MOP.wide,
        "deck_life",
        "mop_bucket",
        Long,
        Covers,
        0.07
    ));
    rows.push(row!(
        life::MOP.deep,
        "deck_life",
        "mop_bucket",
        Deep,
        Covers,
        0.07
    ));
    rows.push(row!(
        life::MOP.tall,
        "deck_life",
        "mop_bucket",
        Top,
        Covers,
        0.07
    ));
    rows.push(row!(
        life::NET.wide,
        "deck_life",
        "trawl_net",
        Long,
        Covers,
        0.07
    ));
    rows.push(row!(
        life::NET.deep,
        "deck_life",
        "trawl_net",
        Deep,
        Covers,
        0.07
    ));
    rows.push(row!(
        life::NET.tall,
        "deck_life",
        "trawl_net",
        Top,
        Covers,
        0.07
    ));
    rows.push(row!(
        life::SACKS.wide,
        "deck_life",
        "coal_sacks",
        Long,
        Covers,
        0.07
    ));
    rows.push(row!(
        life::SACKS.deep,
        "deck_life",
        "coal_sacks",
        Deep,
        Covers,
        0.07
    ));
    rows.push(row!(
        life::SACKS.tall,
        "deck_life",
        "coal_sacks",
        Top,
        Covers,
        0.07
    ));
    rows.push(row!(
        life::CREELS.wide,
        "deck_life",
        "creels",
        Long,
        Covers,
        0.07
    ));
    rows.push(row!(
        life::CREELS.deep,
        "deck_life",
        "creels",
        Deep,
        Covers,
        0.07
    ));
    rows.push(row!(
        life::CREELS.tall,
        "deck_life",
        "creels",
        Top,
        Covers,
        0.07
    ));
    rows.push(row!(
        poles::STAFF_TALL,
        "deck_life",
        "ensign_staff",
        Top,
        Equal,
        0.08
    ));
    rows.push(row!(
        poles::MAST_TALL,
        "deck_life",
        "signal_mast",
        Top,
        Equal,
        0.12
    ));
    rows.push(row!(
        poles::YARD_HALF,
        "deck_life",
        "signal_mast",
        Half,
        Equal,
        0.05
    ));
    // tools/models/deck.py: a bench's back stands over the seat its box is made to.
    boxed!(rows, deck::SKYLIGHT_BOX, "deck", "skylight_bay", Equal);
    boxed!(rows, deck::END_BOX, "deck", "skylight_end", Equal);
    boxed!(rows, deck::LOCKER_BOX, "deck", "locker_bay", Equal);
    rows.push(row!(
        furniture_boxes::BENCH_BOX.x,
        "deck",
        "deck_bench",
        Long,
        Inside
    ));
    rows.push(row!(
        furniture_boxes::BENCH_BOX.y,
        "deck",
        "deck_bench",
        Deep,
        Inside
    ));
    boxed!(rows, deck::HATCH_BOX, "deck", "hatch_cover", Equal);
    boxed!(rows, deck::POST_BOX, "deck", "towing_post", Inside);
    boxed!(rows, deck::CASING_BOX, "deck", "skylight_casing", Equal);

    // tools/models/furniture.py: a settee's and an armchair's backs stand over their seats.
    boxed!(
        rows,
        furniture_boxes::CLOTH_BOX,
        "furniture",
        "table_cloth",
        Equal
    );
    boxed!(
        rows,
        furniture_boxes::CARD_TABLE_BOX,
        "furniture",
        "card_table",
        Equal
    );
    boxed!(
        rows,
        furniture_boxes::DESK_BOX,
        "furniture",
        "writing_desk",
        Equal
    );
    boxed!(
        rows,
        furniture_boxes::MESS_BOX,
        "furniture",
        "mess_table",
        Equal
    );
    boxed!(
        rows,
        furniture_boxes::SEAT_BOX,
        "furniture",
        "bench_seat",
        Equal
    );
    rows.push(row!(
        furniture_boxes::SETTEE_BOX.x,
        "furniture",
        "settee",
        Long,
        Equal
    ));
    rows.push(row!(
        furniture_boxes::SETTEE_BOX.y,
        "furniture",
        "settee",
        Deep,
        Equal
    ));
    rows.push(row!(
        furniture_boxes::ARMCHAIR_BOX.x,
        "furniture",
        "armchair",
        Long,
        Equal
    ));
    rows.push(row!(
        furniture_boxes::ARMCHAIR_BOX.y,
        "furniture",
        "armchair",
        Deep,
        Equal
    ));
    boxed!(
        rows,
        furniture_boxes::COUNTER_BOX,
        "furniture",
        "counter_bay",
        Equal
    );
    boxed!(
        rows,
        furniture_boxes::RANGE_BOX,
        "furniture",
        "range_bay",
        Equal
    );
    rows.push(row!(
        room_dressing::SHELF_HALF,
        "furnishings",
        "wall_shelf",
        Half,
        Equal
    ));
    rows.push(row!(
        room_dressing::SHELF_TOP,
        "furnishings",
        "wall_shelf",
        Top,
        Equal
    ));
    // tools/models/furnishings.py: each made to its box, the oven its doors' handles proud of it.
    boxed!(
        rows,
        furniture_boxes::WATER_CLOSET_BOX,
        "furnishings",
        "water_closet",
        Equal
    );
    boxed!(
        rows,
        furniture_boxes::BATHTUB_BOX,
        "furnishings",
        "bathtub",
        Equal
    );
    boxed!(
        rows,
        furniture_boxes::WASH_BASIN_BOX,
        "furnishings",
        "wash_basin",
        Equal
    );
    boxed!(
        rows,
        furniture_boxes::LINEN_SHELVES_BOX,
        "furnishings",
        "linen_shelves",
        Equal
    );
    boxed!(
        rows,
        furniture_boxes::GYM_ROWER_BOX,
        "furnishings",
        "gym_rower",
        Equal
    );
    boxed!(
        rows,
        furniture_boxes::GYM_CYCLE_BOX,
        "furnishings",
        "gym_cycle",
        Equal
    );
    boxed!(
        rows,
        furniture_boxes::GYM_HORSE_BOX,
        "furnishings",
        "gym_horse",
        Equal
    );
    boxed!(
        rows,
        furniture_boxes::BARBER_CHAIR_BOX,
        "furnishings",
        "barber_chair",
        Equal
    );
    rows.push(row!(
        furniture_boxes::BAKE_OVEN_BOX.x,
        "furnishings",
        "bake_oven",
        Long,
        Equal
    ));
    rows.push(row!(
        furniture_boxes::BAKE_OVEN_BOX.z,
        "furnishings",
        "bake_oven",
        Top,
        Equal
    ));
    boxed!(
        rows,
        furniture_boxes::CRATE_BOX,
        "furniture",
        "stores_crate",
        Equal
    );
    boxed!(
        rows,
        furniture_boxes::APPARATUS_BOX,
        "furniture",
        "apparatus",
        Equal
    );
    boxed!(
        rows,
        furniture_boxes::BERTH_BOX,
        "furniture",
        "berth",
        Equal
    );

    // tools/models/holds.py and machinery.py
    boxed!(rows, lower::SHAFT_BOX, "holds", "shaft_run", Equal);
    boxed!(rows, lower::PLUMMER_BOX, "holds", "plummer_block", Inside);
    boxed!(rows, lower::STEERING_BOX, "holds", "steering_engine", Equal);
    boxed!(rows, lower::BIN_BOX, "holds", "chain_bin", Equal);
    // A fitting on the tank's face, and the bay's, stands a few millimetres proud of its box.
    boxed!(
        rows,
        furniture_boxes::TANK_BOX,
        "holds",
        "tank_body",
        Inside,
        0.01
    );
    boxed!(
        rows,
        machinery::BAY_BOX,
        "machinery",
        "engine_bay",
        Inside,
        0.01
    );
    boxed!(
        rows,
        furniture_boxes::AUXILIARY_BOX,
        "machinery",
        "aux_machine",
        Equal
    );
    boxed!(
        rows,
        machinery::CONDENSER_BOX,
        "machinery",
        "condenser",
        Equal
    );
    boxed!(
        rows,
        machinery::SHELL_BOX,
        "machinery",
        "boiler_shell",
        Inside
    );
    boxed!(
        rows,
        machinery::UPTAKE_BOX,
        "machinery",
        "boiler_uptake",
        Equal
    );
    boxed!(
        rows,
        machinery::TURBINE_BOX,
        "machinery",
        "lp_turbine",
        Equal
    );

    // tools/models/workrooms.py: a knob, a handle or a post's foot may stand a little proud.
    const PROUD: f64 = 0.055;
    for (value, part) in [
        (furniture_boxes::BUNK_BOX, "crew_bunk"),
        (furniture_boxes::STORE_RACK_BOX, "store_rack"),
        (furniture_boxes::STORE_RACK_BOX, "rack_tins"),
        (furniture_boxes::STORE_RACK_BOX, "rack_loaves"),
        (furniture_boxes::STORE_RACK_BOX, "rack_bottles"),
        (furniture_boxes::STORE_RACK_BOX, "rack_lamps"),
        (furniture_boxes::STORE_RACK_BOX, "rack_paint"),
        (furniture_boxes::BAR_COUNTER_BOX, "bar_counter"),
        (furniture_boxes::COAT_RACK_BOX, "coat_rack"),
        (furniture_boxes::WARDROBE_BOX, "wardrobe"),
        (furniture_boxes::SINK_BOX, "scullery_sink"),
        (furniture_boxes::PRINTING_PRESS_BOX, "printing_press"),
        (furniture_boxes::TYPE_CABINET_BOX, "type_cabinet"),
        (furniture_boxes::DRYING_HORSE_BOX, "drying_horse"),
        (furniture_boxes::ASH_HOIST_BOX, "ash_hoist"),
        (furniture_boxes::SAFE_BOX, "iron_safe"),
        (furniture_boxes::BUTCHER_BLOCK_BOX, "butcher_block"),
        (furniture_boxes::PHOTO_BENCH_BOX, "photo_bench"),
        (furniture_boxes::DYNAMO_BOX, "dynamo_set"),
        (hold_dressing::COAL_SIZE, "coal_heap"),
        (hold_dressing::GOODS_SIZE, "goods_sack"),
    ] {
        for (axis, value, measure) in [
            ("x", value.x, Measure::Long),
            ("y", value.y, Measure::Deep),
            ("z", value.z, Measure::Top),
        ] {
            rows.push(Row {
                name: format!("{part}'s box.{axis}"),
                value: value as f64,
                file: "workrooms",
                part,
                measure,
                fit: Fit::Inside,
                tolerance: PROUD,
            });
        }
    }
    // A vice stands out of the bench, a crank out of the cleaner, and the hamper has two handles.
    boxed!(
        rows,
        furniture_boxes::WORK_BENCH_BOX,
        "workrooms",
        "work_bench",
        Inside,
        0.13
    );
    boxed!(
        rows,
        furniture_boxes::KNIFE_CLEANER_BOX,
        "workrooms",
        "knife_cleaner",
        Inside,
        0.14
    );
    boxed!(
        rows,
        furniture_boxes::HAMPER_BOX,
        "workrooms",
        "laundry_hamper",
        Inside,
        0.11
    );
    rows.extend([
        row!(
            room_dressing::TOWEL_HALF,
            "workrooms",
            "towel_rail",
            Half,
            Equal
        ),
        row!(
            room_dressing::TOWEL_TOP,
            "workrooms",
            "towel_rail",
            Top,
            Inside
        ),
        row!(
            room_dressing::TOOLS_HALF,
            "workrooms",
            "tool_board",
            Half,
            Equal
        ),
        row!(
            room_dressing::TOOLS_TOP,
            "workrooms",
            "tool_board",
            Top,
            Equal
        ),
        // A shaft's run is closed by a plate its own height, narrower than its casing.
        row!(lower::SHAFT_BOX.y, "holds", "shaft_end", Deep, Inside),
        row!(lower::SHAFT_BOX.z, "holds", "shaft_end", Top, Equal),
    ]);

    // tools/models/salons.py: a seat's box is only as high as its seat.
    for (value, part, tall) in [
        (furniture_boxes::ARMCHAIR_BOX, halls::TUB_CHAIR, false),
        (furniture_boxes::ARMCHAIR_BOX, halls::WING_CHAIR, false),
        (furniture_boxes::ARMCHAIR_BOX, halls::CLUB_CHAIR, false),
        (furniture_boxes::ARMCHAIR_BOX, halls::SALON_CHAIR, false),
        (furniture_boxes::ARMCHAIR_BOX, halls::CANE_CHAIR, false),
        (furniture_boxes::SETTEE_BOX, halls::LOUNGE_SETTEE, false),
        (furniture_boxes::SETTEE_BOX, halls::CANE_SETTEE, false),
        (halls::SMALL_TABLE_BOX, halls::LOUNGE_TABLE, true),
        (halls::SMALL_TABLE_BOX, halls::ROUND_TABLE, true),
        (furniture_boxes::CARD_TABLE_BOX, halls::PEDESTAL_TABLE, true),
        (furniture_boxes::FIREPLACE_BOX, halls::FIREPLACE, false),
        (
            furniture_boxes::UPRIGHT_PIANO_BOX,
            halls::UPRIGHT_PIANO,
            true,
        ),
        (furniture_boxes::GRAND_PIANO_BOX, halls::GRAND_PIANO, false),
    ] {
        let mut sizes = vec![("x", value.x, Measure::Long), ("y", value.y, Measure::Deep)];
        if tall {
            sizes.push(("z", value.z, Measure::Top));
        }
        rows.extend(sizes.into_iter().map(|(axis, value, measure)| Row {
            name: format!("{part}'s box.{axis}"),
            value: value as f64,
            file: "salons",
            part,
            measure,
            fit: Fit::Inside,
            tolerance: DEFAULT,
        }));
    }
    for (lamp, file) in [
        (halls::ELECTROLIER, "public"),
        (halls::BOWL, "salons"),
        (halls::CLUSTER, "salons"),
        (halls::HOLDER, "salons"),
    ] {
        for (what, value, measure) in [
            ("drop", lamp.drop, Measure::Drop),
            ("reach", lamp.reach, Measure::Radius),
        ] {
            rows.push(Row {
                name: format!("{}'s {what}", lamp.part),
                value,
                file,
                part: lamp.part,
                measure,
                fit: Fit::Covers,
                tolerance: DEFAULT,
            });
        }
    }
    rows.extend([
        row!(OVERMANTEL, "salons", "fireplace", Top, Covers),
        row!(OVERMANTEL, "salons", "smoking_fireplace", Top, Covers),
        row!(public::TAPESTRY_HALF, "salons", "tapestry", Half, Covers),
        row!(public::TAPESTRY_TALL, "salons", "tapestry", Top, Covers),
        // Its longest leaf points between the axes a part is measured along.
        row!(
            halls::PALM_REACH,
            "salons",
            "palm_stand",
            Radius,
            Covers,
            0.03
        ),
    ]);
    rows.push(row!(
        casement_places::CURTAINED_REACH.half,
        "salons",
        "casement_curtains",
        Half,
        Covers
    ));
    for (file, part, reach) in [
        (
            "salons",
            casement_places::CASEMENT,
            casement_places::SQUARE_REACH,
        ),
        (
            "salons",
            casement_places::ARCHED,
            casement_places::ARCHED_REACH,
        ),
        (
            "salons",
            casement_places::LEADED,
            casement_places::ARCHED_REACH,
        ),
        (
            "salons",
            casement_places::STAINED[0],
            casement_places::ARCHED_REACH,
        ),
        (
            "salons",
            casement_places::STAINED[1],
            casement_places::ARCHED_REACH,
        ),
        ("boatdeck", port_parts::ARCH, port::HALL_REACH),
        ("boatdeck", port_parts::TALL, port::HALL_REACH),
    ] {
        for (what, value, measure) in [
            ("half", reach.half, Measure::Half),
            ("under", reach.under, Measure::Drop),
            ("over", reach.over, Measure::Top),
        ] {
            rows.push(Row {
                name: format!("{part}'s {what}"),
                value,
                file,
                part,
                measure,
                fit: Fit::Covers,
                tolerance: DEFAULT,
            });
        }
    }
    // tools/models/boatdeck.py: a davit's head and toe are read at their middles.
    rows.extend([
        row!(
            houses::RAIL_BAY / 2.0,
            "boatdeck",
            "storm_rail",
            Half,
            Equal
        ),
        row!(houses::RAIL_OUT, "boatdeck", "storm_rail", Out, Covers),
        row!(houses::RAIL_OUT, "boatdeck", "storm_rail_end", Out, Covers),
        row!(davits::HEAD[2], "boatdeck", "welin_davit", Top, Equal, 0.03),
        row!(davits::TOE, "boatdeck", "welin_davit", Out, Equal, 0.03),
        row!(
            davits::BLOCK_TALL,
            "boatdeck",
            "fall_block",
            Top,
            Equal,
            0.03
        ),
    ]);

    // tools/models/gear.py: each part made to its blocker's box, which it is scaled to.
    for &(name, part, made) in &gear::NAMED {
        let round = [
            gear::CAPSTAN_BED,
            gear::CAPSTAN_BARREL,
            gear::STEAM_CYLINDER,
            gear::WILDCAT,
            gear::CRANE_PEDESTAL,
            gear::CRUTCH_POST,
        ]
        .contains(&part);
        let (across, deep) = if round {
            (Measure::Half, Measure::Side)
        } else {
            (Measure::Long, Measure::Deep)
        };
        for (axis, value, measure) in [
            ("x", made.x, across),
            ("y", made.y, deep),
            ("z", made.z, Measure::Top),
        ] {
            rows.push(Row {
                name: format!("gear_fittings::NAMED[{name:?}].{axis}"),
                value: value as f64,
                file: "gear",
                part: gear_part(part),
                measure,
                fit: Fit::Inside,
                tolerance: DEFAULT,
            });
        }
    }
    rows.push(row!(gear::CRUTCH.x, "gear", "crutch_head", Half, Inside));
    rows.push(row!(gear::CRUTCH.y, "gear", "crutch_head", Side, Inside));
    rows.push(row!(gear::CRUTCH.z, "gear", "crutch_head", Top, Inside));
    rows
}

fn gear_part(part: &str) -> &'static str {
    [
        gear::CAPSTAN_BED,
        gear::CAPSTAN_BARREL,
        gear::BEDPLATE,
        gear::STEAM_CYLINDER,
        gear::WINDLASS_CASE,
        gear::WINCH_FRAME,
        gear::WILDCAT,
        gear::ELECTRIC_WINCH,
        gear::CRANE_PEDESTAL,
        gear::CRANE_HOUSE,
        gear::CRANE_JIB,
        gear::CRUTCH_POST,
        gear::CRUTCH_HEAD,
        gear::DOCKING_WHEEL,
    ]
    .into_iter()
    .find(|p| *p == part)
    .expect("a gear part")
}

fn gather(node: &gltf::Node, to: Mat4, buffers: &[gltf::buffer::Data], into: &mut Option<Bounds>) {
    let to = to * Mat4::from_cols_array_2d(&node.transform().matrix());
    take(node, to, buffers, into);
    for child in node.children() {
        gather(&child, to, buffers, into);
    }
}

fn take(node: &gltf::Node, to: Mat4, buffers: &[gltf::buffer::Data], into: &mut Option<Bounds>) {
    let Some(mesh) = node.mesh() else { return };
    for primitive in mesh.primitives() {
        let reader = primitive.reader(|b| Some(&buffers[b.index()]));
        for p in reader.read_positions().expect("positions") {
            let p = to.transform_point3(Vec3::from(p));
            let b = into.get_or_insert(Bounds { lo: p, hi: p });
            b.lo = b.lo.min(p);
            b.hi = b.hi.max(p);
        }
    }
}

/// A part is a root node, read without its own transform, which only places it in the file.
fn parts(file: &str) -> HashMap<String, Bounds> {
    let path = format!(
        "{}/../../assets/models/{file}.glb",
        env!("CARGO_MANIFEST_DIR")
    );
    let (doc, buffers, _) = gltf::import(&path).unwrap_or_else(|e| panic!("{path}: {e}"));
    let mut out = HashMap::new();
    for scene in doc.scenes() {
        for node in scene.nodes() {
            let mut bounds = None;
            take(&node, Mat4::IDENTITY, &buffers, &mut bounds);
            for child in node.children() {
                gather(&child, Mat4::IDENTITY, &buffers, &mut bounds);
            }
            if let (Some(name), Some(bounds)) = (node.name(), bounds) {
                out.insert(name.to_string(), bounds);
            }
        }
    }
    out
}

#[test]
fn every_size_as_made_is_its_models() {
    let mut files: HashMap<&str, HashMap<String, Bounds>> = HashMap::new();
    let mut wrong = Vec::new();
    let rows = rows();
    for row in &rows {
        let parts = files.entry(row.file).or_insert_with(|| parts(row.file));
        let bounds = parts
            .get(row.part)
            .unwrap_or_else(|| panic!("{}: no part {} in {}.glb", row.name, row.part, row.file));
        let model = row.measure.of(*bounds);
        let over = row.value - model;
        let fits = match row.fit {
            Fit::Equal => over.abs() <= row.tolerance + READ,
            Fit::Covers => -DEFAULT - READ <= over && over <= row.tolerance + READ,
            Fit::Inside => -over <= row.tolerance + READ,
        };
        if !fits {
            wrong.push(format!(
                "{}: {:.4}, but {}.glb's {} {:?} is {:.4} ({:?}, within {})",
                row.name, row.value, row.file, row.part, row.measure, model, row.fit, row.tolerance
            ));
        }
    }
    assert!(rows.len() > 150, "only {} rows", rows.len());
    assert!(
        wrong.is_empty(),
        "{} of {} sizes off their models:\n{}",
        wrong.len(),
        rows.len(),
        wrong.join("\n")
    );
}

/// Drawn unscaled: a body meets the box her data has there.
#[test]
fn her_hoods_and_spare_boats_are_as_big_as_their_boxes() {
    let layout = crate::common::ship("titanic");
    let models = parts("boatdeck");
    for (name, part, count) in [
        (titanic::FAN_HOOD, titanic::HOOD, 8),
        (titanic::COLLAPSIBLE, titanic::FLOAT, 2),
    ] {
        let model = models[part];
        let size = (model.hi - model.lo).as_dvec3();
        // A hood looks along her, a boat's side to her side.
        let (long, wide) = if part == titanic::HOOD {
            (size.z, size.x)
        } else {
            (size.x, size.z)
        };
        let boxes: Vec<_> = (layout.blockers.iter())
            .filter(|b| b.name == name)
            .collect();
        assert_eq!(boxes.len(), count, "{name}");
        for held in boxes {
            let plan = held.area.size;
            for (held, drawn) in [
                (plan.x, long),
                (plan.y, wide),
                (held.top - held.bottom, f64::from(model.hi.y)),
            ] {
                assert!((held - drawn).abs() < 0.13, "{name}: {held}, {drawn} drawn");
            }
        }
    }
}
