//! What a low box on a room's floor is drawn as (RoomFurniture): the Godot game's
//! FurnitureDressing.Piece, with the tables told apart by the room they stand in and a working
//! space's apparatus its stack of stores (Unity's `FurnitureKind`); a box named for a kind is it.

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum FurnitureKind {
    /// A table under its white cloth.
    Table,
    /// A smoking room's table, under its baize.
    CardTable,
    /// A reading and writing room's table: a writing desk facing into the room.
    WritingDesk,
    /// A long table in a crew's room or a dining saloon: a bare board on trestles, its benches under it.
    MessTable,
    /// A long low seat: a slatted bench on iron standards.
    Bench,
    /// A low seat as deep as a body sits: a settee, its back to its room's side or its table.
    Settee,
    /// A low seat no larger than a chair: an armchair facing its table.
    Armchair,
    /// A tall, narrow piece: a counter under a teak top.
    Counter,
    /// A tall, deep piece: a galley range.
    Range,
    /// A tall, short piece: a gymnasium's apparatus.
    Apparatus,
    /// The apparatus's shape in a working space: its stores, in stacked crates.
    Stores,
    /// A berth's box.
    Berth,
    /// A water closet: its pan, its seat, its cistern on the wall behind.
    WaterCloset,
    /// A roll-top bath on its feet.
    Bathtub,
    /// A glazed basin on its pedestal.
    WashBasin,
    /// An open press of shelves stacked with folded linen.
    LinenShelves,
    /// A baker's oven.
    BakeOven,
}

impl FurnitureKind {
    /// Every kind, in the order declared.
    pub const ALL: [FurnitureKind; 17] = [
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
    ];

    /// The name a box of her data goes by to be this kind (`ShipBlocker::name`).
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
        }
    }

    /// The kind a box's name says it is, or None.
    pub fn named(name: &str) -> Option<FurnitureKind> {
        FurnitureKind::ALL
            .into_iter()
            .find(|kind| kind.name() == name)
    }

    /// Whether it stands with its back to a wall of its room: drawn facing out of the nearest.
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
