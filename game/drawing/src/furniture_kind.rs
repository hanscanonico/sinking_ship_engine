//! A room's low floor box as drawn (Godot's FurnitureDressing.Piece, Unity's `FurnitureKind`).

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
}

impl FurnitureKind {
    pub const ALL: [FurnitureKind; 22] = [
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
        )
    }
}
