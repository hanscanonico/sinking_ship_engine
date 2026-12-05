//! What a room of hers is (Unity's `RoomKind`).

/// What a room of hers is (RoomKinds): the Godot game's RoomDressing.Kind, in its order. A
/// liner's own kinds — a dining saloon, a public room, a grand staircase's landing, a
/// first-class corridor, a room of the ship's service, a block of berths, a boiler room, a
/// bath, a squash court — come by name; the rest by name or by shape.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum RoomKind {
    /// A narrow room that opens onto two rooms or more, or one named a passage, a corridor, a stair.
    Passage,
    /// A narrow room too small for furniture that opens onto fewer.
    Cuddy,
    /// An engine room or a stokehold: by name, or by the machinery standing in it.
    Engine,
    /// A hold, a store, a bunker: by name, or a large room below her main deck.
    Hold,
    /// A small room below her main deck.
    Steerage,
    /// Her wheelhouse: by name, or a small room on her top floor when none is named.
    Helm,
    /// A large room over her main deck, a mess, a bar, a suite's sitting room.
    Saloon,
    /// A small room over her main deck, a stateroom, a crew's or an officer's own room.
    Cabin,
    /// A liner's dining saloon.
    Dining,
    /// A liner's public room: her lounges, smoking and reading rooms, restaurant, café, entrances.
    Public,
    /// A landing of her grand staircase.
    Staircase,
    /// A first-class corridor: a deck corridor.
    FirstCorridor,
    /// A room of her service: a galley, a pantry, a lavatory, an office, a shop.
    Service,
    /// A block of berths: third class's, the officers' and the crew's quarters, a hospital.
    Berths,
    /// A liner's boiler room.
    Boiler,
    /// A bath: the Turkish bath, the swimming bath, a bathroom.
    Bath,
    /// A squash court.
    Squash,
    /// A tank, a double bottom, a side passage in her old voids, a tank or machinery room.
    Tank,
    /// A shaft tunnel.
    Shaft,
    /// The steering gear's room.
    Steering,
    /// A chain locker.
    Locker,
    /// A ferry's vehicle deck.
    Vehicle,
}
