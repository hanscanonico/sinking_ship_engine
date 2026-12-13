/// Godot's RoomDressing.Kind order; Dining, Public, Staircase, Service..Squash: by name only.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum RoomKind {
    /// Narrow and opening onto two rooms or more, or named a passage, a corridor, a stair.
    Passage,
    /// Narrow, too small for furniture, opening onto fewer.
    Cuddy,
    /// By name, or by the machinery standing in it.
    Engine,
    /// By name, or a large room below her main deck.
    Hold,
    /// A small room below her main deck.
    Steerage,
    /// By name, or a small room on her top floor when none is named.
    Helm,
    /// A large room over her main deck, a mess, a bar, a suite's sitting room.
    Saloon,
    /// A small room over her main deck, a stateroom, a crew's or an officer's own room.
    Cabin,
    Dining,
    /// Her lounges, smoking and reading rooms, restaurant, café, entrances.
    Public,
    /// A landing of her grand staircase.
    Staircase,
    /// A deck corridor.
    FirstCorridor,
    /// A galley, a pantry, a lavatory, an office, a shop.
    Service,
    /// Third class's, the officers' and the crew's quarters, a hospital.
    Berths,
    Boiler,
    /// The Turkish bath, the swimming bath, a bathroom.
    Bath,
    Squash,
    /// A tank, a double bottom, a side passage in her old voids.
    Tank,
    Shaft,
    Steering,
    Locker,
    /// A ferry's vehicle deck.
    Vehicle,
}
