//! What a low box on a room's floor is drawn as (RoomFurniture): the Godot game's
//! FurnitureDressing.Piece, with the tables told apart by the room they stand in and a working
//! space's apparatus its stack of stores (Unity's `FurnitureKind`).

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
}
