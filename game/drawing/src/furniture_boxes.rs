//! How large each piece of room furniture is as modelled.

use crate::furniture_kind::FurnitureKind;
use glam::Vec3 as GVec3;

/// Long (its X), deep (its Y) and high, as tools/models/furniture.py makes each part.
pub const CLOTH_BOX: GVec3 = GVec3::new(0.8, 0.8, 0.72);
pub const CARD_TABLE_BOX: GVec3 = GVec3::new(0.9, 0.9, 0.75);
pub const DESK_BOX: GVec3 = GVec3::new(1.2, 0.65, 0.76);
pub const MESS_BOX: GVec3 = GVec3::new(4.0, 1.0, 0.75);
pub const SEAT_BOX: GVec3 = GVec3::new(1.0, 0.5, 0.45);
pub const SETTEE_BOX: GVec3 = GVec3::new(2.0, 0.8, 0.45);
pub const ARMCHAIR_BOX: GVec3 = GVec3::new(0.8, 0.8, 0.45);
pub const COUNTER_BOX: GVec3 = GVec3::new(1.0, 0.7, 1.0);
pub const RANGE_BOX: GVec3 = GVec3::new(1.2, 1.2, 0.9);
pub const CRATE_BOX: GVec3 = GVec3::new(0.7, 0.7, 0.6);
pub const APPARATUS_BOX: GVec3 = GVec3::new(1.5, 0.7, 1.0);
pub const WATER_CLOSET_BOX: GVec3 = GVec3::new(0.5, 0.7, 1.0);
pub const BATHTUB_BOX: GVec3 = GVec3::new(1.7, 0.75, 0.6);
pub const WASH_BASIN_BOX: GVec3 = GVec3::new(0.6, 0.5, 1.0);
pub const LINEN_SHELVES_BOX: GVec3 = GVec3::new(1.0, 0.5, 1.15);
pub const BAKE_OVEN_BOX: GVec3 = GVec3::new(1.6, 1.2, 1.2);
pub const GYM_ROWER_BOX: GVec3 = GVec3::new(2.0, 0.7, 0.6);
pub const GYM_CYCLE_BOX: GVec3 = GVec3::new(1.5, 0.5, 1.2);
pub const GYM_HORSE_BOX: GVec3 = GVec3::new(1.2, 0.6, 1.15);
pub(crate) const CHAIR_BOX: GVec3 = GVec3::new(0.41, 0.43, 0.91);
pub const BARBER_CHAIR_BOX: GVec3 = GVec3::new(0.66, 0.86, 1.16);

/// As tools/models/workrooms.py makes them.
pub const BUNK_BOX: GVec3 = GVec3::new(1.9, 0.7, 1.6);
pub const STORE_RACK_BOX: GVec3 = GVec3::new(1.0, 0.45, 1.9);
pub const BAR_COUNTER_BOX: GVec3 = GVec3::new(1.0, 0.6, 1.1);
pub const COAT_RACK_BOX: GVec3 = GVec3::new(1.2, 0.5, 1.85);
pub const WARDROBE_BOX: GVec3 = GVec3::new(1.0, 0.55, 2.0);
pub const WORK_BENCH_BOX: GVec3 = GVec3::new(1.8, 0.7, 0.95);
pub const SINK_BOX: GVec3 = GVec3::new(1.4, 0.6, 1.15);
pub const PRINTING_PRESS_BOX: GVec3 = GVec3::new(0.95, 1.0, 1.45);
pub const TYPE_CABINET_BOX: GVec3 = GVec3::new(0.9, 0.55, 1.15);
pub const DRYING_HORSE_BOX: GVec3 = GVec3::new(1.5, 0.5, 1.7);
pub const HAMPER_BOX: GVec3 = GVec3::new(0.8, 0.55, 0.65);
pub const ASH_HOIST_BOX: GVec3 = GVec3::new(1.0, 0.9, 1.6);
pub const KNIFE_CLEANER_BOX: GVec3 = GVec3::new(0.7, 0.55, 1.3);
pub const SAFE_BOX: GVec3 = GVec3::new(0.75, 0.7, 1.25);
pub const BUTCHER_BLOCK_BOX: GVec3 = GVec3::new(0.9, 0.65, 0.95);
pub const PHOTO_BENCH_BOX: GVec3 = GVec3::new(1.4, 0.6, 1.2);
pub const DYNAMO_BOX: GVec3 = GVec3::new(2.4, 1.0, 1.5);

pub const BERTH_BOX: GVec3 = GVec3::new(BERTH_LENGTH as f32, BERTH_WIDTH as f32, BERTH_RISE as f32);

/// One bay's box for a piece drawn in bays.
pub fn made(kind: FurnitureKind) -> GVec3 {
    match kind {
        FurnitureKind::Table => CLOTH_BOX,
        FurnitureKind::CardTable => CARD_TABLE_BOX,
        FurnitureKind::WritingDesk => DESK_BOX,
        FurnitureKind::MessTable => MESS_BOX,
        FurnitureKind::Bench => SEAT_BOX,
        FurnitureKind::Settee => SETTEE_BOX,
        FurnitureKind::Armchair => ARMCHAIR_BOX,
        FurnitureKind::Counter => COUNTER_BOX,
        FurnitureKind::Range => RANGE_BOX,
        FurnitureKind::Apparatus => APPARATUS_BOX,
        FurnitureKind::Stores => CRATE_BOX,
        FurnitureKind::Berth => BERTH_BOX,
        FurnitureKind::WaterCloset => WATER_CLOSET_BOX,
        FurnitureKind::Bathtub => BATHTUB_BOX,
        FurnitureKind::WashBasin => WASH_BASIN_BOX,
        FurnitureKind::LinenShelves => LINEN_SHELVES_BOX,
        FurnitureKind::BakeOven => BAKE_OVEN_BOX,
        FurnitureKind::GymRower => GYM_ROWER_BOX,
        FurnitureKind::GymCycle => GYM_CYCLE_BOX,
        FurnitureKind::GymHorse => GYM_HORSE_BOX,
        FurnitureKind::Chair => CHAIR_BOX,
        FurnitureKind::BarberChair => BARBER_CHAIR_BOX,
        FurnitureKind::Bunk => BUNK_BOX,
        FurnitureKind::StoreRack => STORE_RACK_BOX,
        FurnitureKind::BarCounter => BAR_COUNTER_BOX,
        FurnitureKind::CoatRack => COAT_RACK_BOX,
        FurnitureKind::Wardrobe => WARDROBE_BOX,
        FurnitureKind::WorkBench => WORK_BENCH_BOX,
        FurnitureKind::Sink => SINK_BOX,
        FurnitureKind::PrintingPress => PRINTING_PRESS_BOX,
        FurnitureKind::TypeCabinet => TYPE_CABINET_BOX,
        FurnitureKind::DryingHorse => DRYING_HORSE_BOX,
        FurnitureKind::Hamper => HAMPER_BOX,
        FurnitureKind::AshHoist => ASH_HOIST_BOX,
        FurnitureKind::KnifeCleaner => KNIFE_CLEANER_BOX,
        FurnitureKind::Safe => SAFE_BOX,
        FurnitureKind::ButcherBlock => BUTCHER_BLOCK_BOX,
        FurnitureKind::PhotoBench => PHOTO_BENCH_BOX,
        FurnitureKind::Dynamo => DYNAMO_BOX,
        FurnitureKind::Pump => AUXILIARY_BOX,
        FurnitureKind::Tank => TANK_BOX,
        FurnitureKind::Fireplace => FIREPLACE_BOX,
        FurnitureKind::UprightPiano => UPRIGHT_PIANO_BOX,
        FurnitureKind::GrandPiano => GRAND_PIANO_BOX,
        FurnitureKind::Palm => PALM_BOX,
    }
}

pub const BERTH: &str = "berth";

/// To its shelf.
pub const FIREPLACE_BOX: GVec3 = GVec3::new(1.9, 0.42, 1.2);
pub const UPRIGHT_PIANO_BOX: GVec3 = GVec3::new(1.5, 0.62, 1.3);
pub const GRAND_PIANO_BOX: GVec3 = GVec3::new(1.5, 2.1, 1.0);

/// Its stand, its pot and the foot of its stems.
const PALM_BOX: GVec3 = GVec3::new(0.45, 0.45, 1.0);

pub const TANK_BOX: GVec3 = GVec3::new(2.0, 2.0, 1.5);

pub const AUXILIARY_BOX: GVec3 = GVec3::new(1.0, 1.0, 1.5);

pub const BENCH: &str = "deck_bench";
pub const BENCH_BOX: GVec3 = GVec3::new(1.8, 0.55, 0.45);

/// RoomDressing.BERTH, CabinDressing.BERTH_RISE.
pub(crate) const BERTH_LENGTH: f64 = 1.9;
pub(crate) const BERTH_WIDTH: f64 = 0.7;
pub(crate) const BERTH_RISE: f64 = 0.44;
