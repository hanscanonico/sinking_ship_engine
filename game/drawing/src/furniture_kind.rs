//! A room's floor box as drawn (Godot's FurnitureDressing.Piece, Unity's `FurnitureKind`).

use sim::ship_blocker::ShipBlocker;
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum FurnitureKind {
    Table,
    CardTable,
    WritingDesk,
    MessTable,
    Bench,
    Settee,
    Armchair,
    Counter,
    Range,
    Apparatus,
    /// The apparatus's shape in a working space: its stores, in stacked crates.
    Stores,
    Berth,
    WaterCloset,
    Bathtub,
    WashBasin,
    LinenShelves,
    BakeOven,
    GymRower,
    GymCycle,
    GymHorse,
    /// A desk's: it stands before it and faces it.
    Chair,
    /// A barber's: it stands before a basin and faces it.
    BarberChair,
    /// Her crew's: two iron berths, one over the other.
    Bunk,
    /// Shelves to a head's height, holding what their room is named for.
    StoreRack,
    /// It stands a barman's lane before his bottles and faces away from them.
    BarCounter,
    CoatRack,
    Wardrobe,
    WorkBench,
    Sink,
    PrintingPress,
    TypeCabinet,
    DryingHorse,
    Hamper,
    AshHoist,
    KnifeCleaner,
    Safe,
    ButcherBlock,
    PhotoBench,
    Dynamo,
    Pump,
    Tank,
    /// Its box is as high as its shelf; its overmantel is drawn over it (`OVERMANTEL`).
    Fireplace,
    UprightPiano,
    /// Its keys are at the end of it its stool stands before.
    GrandPiano,
    /// On its stand, in its pot; its leaves reach out over its box.
    Palm,
}

/// How high over its floor a fireplace's overmantel is drawn: nothing hangs there.
pub const OVERMANTEL: f64 = 2.44;

impl FurnitureKind {
    pub const ALL: [FurnitureKind; 45] = [
        FurnitureKind::Table,
        FurnitureKind::CardTable,
        FurnitureKind::WritingDesk,
        FurnitureKind::MessTable,
        FurnitureKind::Bench,
        FurnitureKind::Settee,
        FurnitureKind::Armchair,
        FurnitureKind::Counter,
        FurnitureKind::Range,
        FurnitureKind::Apparatus,
        FurnitureKind::Stores,
        FurnitureKind::Berth,
        FurnitureKind::WaterCloset,
        FurnitureKind::Bathtub,
        FurnitureKind::WashBasin,
        FurnitureKind::LinenShelves,
        FurnitureKind::BakeOven,
        FurnitureKind::GymRower,
        FurnitureKind::GymCycle,
        FurnitureKind::GymHorse,
        FurnitureKind::Chair,
        FurnitureKind::BarberChair,
        FurnitureKind::Bunk,
        FurnitureKind::StoreRack,
        FurnitureKind::BarCounter,
        FurnitureKind::CoatRack,
        FurnitureKind::Wardrobe,
        FurnitureKind::WorkBench,
        FurnitureKind::Sink,
        FurnitureKind::PrintingPress,
        FurnitureKind::TypeCabinet,
        FurnitureKind::DryingHorse,
        FurnitureKind::Hamper,
        FurnitureKind::AshHoist,
        FurnitureKind::KnifeCleaner,
        FurnitureKind::Safe,
        FurnitureKind::ButcherBlock,
        FurnitureKind::PhotoBench,
        FurnitureKind::Dynamo,
        FurnitureKind::Pump,
        FurnitureKind::Tank,
        FurnitureKind::Fireplace,
        FurnitureKind::UprightPiano,
        FurnitureKind::GrandPiano,
        FurnitureKind::Palm,
    ];

    /// `ShipBlocker::name`.
    pub fn name(self) -> &'static str {
        match self {
            FurnitureKind::Table => "table",
            FurnitureKind::CardTable => "card_table",
            FurnitureKind::WritingDesk => "writing_desk",
            FurnitureKind::MessTable => "mess_table",
            FurnitureKind::Bench => "bench",
            FurnitureKind::Settee => "settee",
            FurnitureKind::Armchair => "armchair",
            FurnitureKind::Counter => "counter",
            FurnitureKind::Range => "range",
            FurnitureKind::Apparatus => "apparatus",
            FurnitureKind::Stores => "stores",
            FurnitureKind::Berth => "berth",
            FurnitureKind::WaterCloset => "water_closet",
            FurnitureKind::Bathtub => "bathtub",
            FurnitureKind::WashBasin => "wash_basin",
            FurnitureKind::LinenShelves => "linen_shelves",
            FurnitureKind::BakeOven => "bake_oven",
            FurnitureKind::GymRower => "gym_rower",
            FurnitureKind::GymCycle => "gym_cycle",
            FurnitureKind::GymHorse => "gym_horse",
            FurnitureKind::Chair => "chair",
            FurnitureKind::BarberChair => "barber_chair",
            FurnitureKind::Bunk => "bunk",
            FurnitureKind::StoreRack => "store_rack",
            FurnitureKind::BarCounter => "bar_counter",
            FurnitureKind::CoatRack => "coat_rack",
            FurnitureKind::Wardrobe => "wardrobe",
            FurnitureKind::WorkBench => "work_bench",
            FurnitureKind::Sink => "sink",
            FurnitureKind::PrintingPress => "printing_press",
            FurnitureKind::TypeCabinet => "type_cabinet",
            FurnitureKind::DryingHorse => "drying_horse",
            FurnitureKind::Hamper => "hamper",
            FurnitureKind::AshHoist => "ash_hoist",
            FurnitureKind::KnifeCleaner => "knife_cleaner",
            FurnitureKind::Safe => "safe",
            FurnitureKind::ButcherBlock => "butcher_block",
            FurnitureKind::PhotoBench => "photo_bench",
            FurnitureKind::Dynamo => "dynamo",
            FurnitureKind::Pump => "pump",
            FurnitureKind::Tank => "tank",
            FurnitureKind::Fireplace => "fireplace",
            FurnitureKind::UprightPiano => "upright_piano",
            FurnitureKind::GrandPiano => "grand_piano",
            FurnitureKind::Palm => "palm",
        }
    }

    pub fn named(name: &str) -> Option<FurnitureKind> {
        FurnitureKind::ALL
            .into_iter()
            .find(|kind| kind.name() == name)
    }

    /// Free-standing: the match has it as a prop that is pushed, slides and floats (ADR 0255).
    pub fn loose(self) -> bool {
        matches!(
            self,
            FurnitureKind::Table
                | FurnitureKind::CardTable
                | FurnitureKind::WritingDesk
                | FurnitureKind::MessTable
                | FurnitureKind::Bench
                | FurnitureKind::Settee
                | FurnitureKind::Armchair
                | FurnitureKind::Chair
        )
    }

    /// Drawn facing out of its room's nearest wall.
    pub fn against_a_wall(self) -> bool {
        matches!(
            self,
            FurnitureKind::WaterCloset
                | FurnitureKind::Bathtub
                | FurnitureKind::WashBasin
                | FurnitureKind::LinenShelves
                | FurnitureKind::BakeOven
                | FurnitureKind::Bunk
                | FurnitureKind::StoreRack
                | FurnitureKind::CoatRack
                | FurnitureKind::Wardrobe
                | FurnitureKind::WorkBench
                | FurnitureKind::Sink
                | FurnitureKind::PrintingPress
                | FurnitureKind::TypeCabinet
                | FurnitureKind::DryingHorse
                | FurnitureKind::Hamper
                | FurnitureKind::AshHoist
                | FurnitureKind::KnifeCleaner
                | FurnitureKind::Safe
                | FurnitureKind::ButcherBlock
                | FurnitureKind::PhotoBench
                | FurnitureKind::Dynamo
                | FurnitureKind::Pump
                | FurnitureKind::Tank
                | FurnitureKind::Fireplace
                | FurnitureKind::UprightPiano
        )
    }

    /// Sat round.
    pub fn is_table(self) -> bool {
        matches!(
            self,
            FurnitureKind::Table
                | FurnitureKind::CardTable
                | FurnitureKind::WritingDesk
                | FurnitureKind::MessTable
        )
    }

    /// Played sitting: its stool faces it.
    pub fn played(self) -> bool {
        matches!(
            self,
            FurnitureKind::UprightPiano | FurnitureKind::GrandPiano
        )
    }
}

/// A WC's cubicle: a partition either side, standing out from its wall past the WC's front.
pub const PARTITION: &str = "wc_partition";

/// Every box her data names for a piece of furniture: all of them this module's own.
pub fn is_furnished(blocker: &ShipBlocker) -> bool {
    FurnitureKind::named(&blocker.name).is_some() || blocker.name == PARTITION
}

/// One of those that leaves what hangs on the wall behind it seen: any but a fireplace.
pub(crate) fn stands_before(blocker: &ShipBlocker) -> bool {
    is_furnished(blocker) && blocker.name != FurnitureKind::Fireplace.name()
}
