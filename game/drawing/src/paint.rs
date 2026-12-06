//! What her faces and her models' parts are painted in (Unity's `ShipPaint`, `Finish`,
//! `Lining`): one material each, in these orders.

/// The paints a ship is drawn in: one material each, in this order. The first of them are what
/// a face is given as it is drawn; the last are what a face inside her takes from the room it
/// looks into (RoomLining).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum ShipPaint {
    /// The planks of a weather deck's top.
    Deck,
    /// A deck's underside and her shell's inside: white-painted plate.
    Ceiling,
    /// Houses, walls and hatches: white-painted plate.
    House,
    /// Her topsides, over the boot line: black.
    Hull,
    /// Her bottom, under the boot line: red oxide.
    HullBottom,
    /// A funnel: buff.
    Funnel,
    /// A funnel's top: black.
    FunnelTop,
    /// Ladders, stair stringers, masts and deck gear: dark painted iron.
    Steel,
    /// Stair treads and crates: worn planks.
    Tread,
    /// Railings: white painted iron.
    Rail,
    /// The walls and deckhead of a room people live in: white matchboard.
    CabinWall,
    /// The floor of a room people live in: dark boards.
    CabinFloor,
    /// The sides, bulkheads and deckhead of a hold, a store or a tank: worn steel.
    HoldWall,
    /// The floor of a hold or a store: worn planks.
    HoldFloor,
    /// The floor of her engine room and stokehold: chequer plate.
    EngineFloor,
    /// Dark panelled wood: a cabin's dado, a smoking room's mahogany, a wheelhouse's teak.
    Panelling,
    /// Oak panelling: her grand staircase's landings and her entrances.
    OakPanelling,
    /// Pine matchboard: third class's berths.
    Pine,
    /// White glazed tile: a bath's walls, a galley's, a pantry's, a lavatory's.
    WallTile,
    /// Chequered floor tile: a bath's floor.
    FloorTile,
    /// Red quarry tile: the floor of a room of her service.
    QuarryTile,
    /// Red carpet: a first-class corridor, dining saloon or public room.
    Carpet,
    /// The walls and deckhead of her engine and boiler rooms, shaft tunnel and steering gear.
    EngineWall,
    /// A hold's sides, bulkheads and deckhead: rough timber.
    HoldLining,
}

impl ShipPaint {
    pub const COUNT: usize = 24;

    pub const ALL: [ShipPaint; Self::COUNT] = [
        ShipPaint::Deck,
        ShipPaint::Ceiling,
        ShipPaint::House,
        ShipPaint::Hull,
        ShipPaint::HullBottom,
        ShipPaint::Funnel,
        ShipPaint::FunnelTop,
        ShipPaint::Steel,
        ShipPaint::Tread,
        ShipPaint::Rail,
        ShipPaint::CabinWall,
        ShipPaint::CabinFloor,
        ShipPaint::HoldWall,
        ShipPaint::HoldFloor,
        ShipPaint::EngineFloor,
        ShipPaint::Panelling,
        ShipPaint::OakPanelling,
        ShipPaint::Pine,
        ShipPaint::WallTile,
        ShipPaint::FloorTile,
        ShipPaint::QuarryTile,
        ShipPaint::Carpet,
        ShipPaint::EngineWall,
        ShipPaint::HoldLining,
    ];

    /// Its place in the order, as a `MeshBuilder` paint.
    pub fn index(self) -> usize {
        self as usize
    }

    pub fn from_index(index: usize) -> Option<ShipPaint> {
        Self::ALL.get(index).copied()
    }
}

/// The finishes a model's part is drawn in: a part's mesh is named PART.FINISH
/// (tools/models/kit.py), and the model kit holds one material for each, in this order.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Finish {
    /// Cast and wrought iron under dark paint.
    Iron,
    /// Iron under white paint.
    White,
    /// Polished brass.
    Brass,
    /// Clear glass.
    Glass,
    /// Opal glass: a lamp's globe, which glows as bright as its lamp is.
    Opal,
    /// A filament lamp's bulb, which glows as bright as its lamp is.
    Glow,
    /// Varnished hardwood.
    Wood,
    /// Worn planks.
    Tread,
    /// A pane with the dark behind it.
    Dark,
    /// Chequer plate.
    Plate,
    /// Weathered canvas and manila.
    Canvas,
    /// Old ice under a crust of snow.
    Ice,
    /// White linen.
    Linen,
    /// Green baize.
    Baize,
    /// A saloon's plush.
    Upholstery,
    /// Dark leather.
    Leather,
    /// The dark of a bore with its glass gone.
    Bore,
    /// Broken glass, green at its edges.
    Shard,
    /// Bright polished steel.
    Bright,
    /// Coal.
    Coal,
    /// A furnace's fire, which glows of itself.
    Fire,
    /// Signal red paint.
    Signal,
    /// Yellow deck paint.
    Lane,
    /// Silvered glass.
    Mirror,
    /// Navy wool serge.
    Serge,
    /// A sign's letters in ink.
    Letters,
    /// Blue glazed tile.
    Faience,
    /// Green glazed tile.
    Celadon,
    /// A pane seen from inside her with the open air behind it. Never a model's own.
    Daylight,
    /// A notice's letters in signal red. Never a model's own.
    RedLetters,
    /// Tarred hatch tarpaulin. Never a model's own.
    Tarpaulin,
    /// A laid table's white damask. Never a model's own.
    Damask,
    /// A pane seen from outside her with a lit room behind it. Never a model's own.
    Lamplit,
    /// A house's pane seen from the open air with no room of her data's behind it: the dark of
    /// a room, glowing as her lit ports do at night (ADR 0043). Never a model's own.
    Curtained,
    /// A blind drawn down behind a house's pane, glowing as her lit ports do at night (ADR
    /// 0043). Never a model's own.
    Blind,
    /// A deck lamp's bulb and glass on a house's wall, glowing as her lit ports do at night
    /// (ADR 0043). Never a model's own.
    DeckLamp,
}

impl Finish {
    pub const COUNT: usize = 36;

    pub const ALL: [Finish; Self::COUNT] = [
        Finish::Iron,
        Finish::White,
        Finish::Brass,
        Finish::Glass,
        Finish::Opal,
        Finish::Glow,
        Finish::Wood,
        Finish::Tread,
        Finish::Dark,
        Finish::Plate,
        Finish::Canvas,
        Finish::Ice,
        Finish::Linen,
        Finish::Baize,
        Finish::Upholstery,
        Finish::Leather,
        Finish::Bore,
        Finish::Shard,
        Finish::Bright,
        Finish::Coal,
        Finish::Fire,
        Finish::Signal,
        Finish::Lane,
        Finish::Mirror,
        Finish::Serge,
        Finish::Letters,
        Finish::Faience,
        Finish::Celadon,
        Finish::Daylight,
        Finish::RedLetters,
        Finish::Tarpaulin,
        Finish::Damask,
        Finish::Lamplit,
        Finish::Curtained,
        Finish::Blind,
        Finish::DeckLamp,
    ];

    /// A finish by the name a model part's mesh carries after its dot (C#'s enum name).
    pub fn named(name: &str) -> Option<Finish> {
        Self::ALL.iter().copied().find(|f| format!("{f:?}") == name)
    }
}

/// What a room lines its walls, floor and deckhead with: a paint each, and a dado's — the paint
/// its walls take under the dado rail — where it has one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Lining {
    pub wall: ShipPaint,
    pub floor: ShipPaint,
    pub overhead: ShipPaint,
    /// The walls' paint under the dado rail; `None` for walls one paint from floor to deckhead.
    pub dado: Option<ShipPaint>,
}

impl Lining {
    pub const fn new(
        wall: ShipPaint,
        floor: ShipPaint,
        overhead: ShipPaint,
        dado: Option<ShipPaint>,
    ) -> Self {
        Self {
            wall,
            floor,
            overhead,
            dado,
        }
    }

    /// The paint of a face of the room: its floor's, its deckhead's, or its walls' over the
    /// dado or under it.
    pub fn of(&self, floor: bool, overhead: bool, under_dado: bool) -> ShipPaint {
        if floor {
            return self.floor;
        }
        if overhead {
            return self.overhead;
        }
        match self.dado {
            Some(dado) if under_dado => dado,
            _ => self.wall,
        }
    }
}

impl std::fmt::Display for Lining {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{:?}", self.wall)?;
        if let Some(dado) = self.dado {
            write!(f, " over {dado:?}")?;
        }
        write!(
            f,
            ", {:?} underfoot, {:?} overhead",
            self.floor, self.overhead
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_orders_are_the_enums() {
        for (i, p) in ShipPaint::ALL.iter().enumerate() {
            assert_eq!(p.index(), i);
        }
        for (i, f) in Finish::ALL.iter().enumerate() {
            assert_eq!(*f as usize, i);
        }
        assert_eq!(Finish::named("Brass"), Some(Finish::Brass));
        assert_eq!(Finish::named("brass"), None);
    }

    #[test]
    fn a_lining_paints_its_dado_under_the_rail() {
        let cabin = Lining::new(
            ShipPaint::CabinWall,
            ShipPaint::CabinFloor,
            ShipPaint::Ceiling,
            Some(ShipPaint::Panelling),
        );
        assert_eq!(cabin.of(false, false, true), ShipPaint::Panelling);
        assert_eq!(cabin.of(false, false, false), ShipPaint::CabinWall);
        assert_eq!(cabin.of(true, false, true), ShipPaint::CabinFloor);
        assert_eq!(
            cabin.to_string(),
            "CabinWall over Panelling, CabinFloor underfoot, Ceiling overhead"
        );
    }
}
