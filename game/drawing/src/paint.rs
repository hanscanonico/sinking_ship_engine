//! Her paints and her models' finishes (Unity's `ShipPaint`, `Finish`, `Lining`), in order.

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum ShipPaint {
    Deck,
    /// A deck's underside and her shell's inside: white-painted plate.
    Ceiling,
    House,
    /// Her topsides, over the boot line: black.
    Hull,
    /// Her bottom, under the boot line: red oxide.
    HullBottom,
    Funnel,
    FunnelTop,
    /// Ladders, stair stringers, masts and deck gear: dark painted iron.
    Steel,
    /// Stair treads and crates: worn planks.
    Tread,
    Rail,
    CabinWall,
    CabinFloor,
    /// The sides, bulkheads and deckhead of a hold, a store or a tank: worn steel.
    HoldWall,
    HoldFloor,
    /// Engine room and stokehold: chequer plate.
    EngineFloor,
    /// A cabin's dado, a smoking room's mahogany, a wheelhouse's teak.
    Panelling,
    /// Her grand staircase's landings and her entrances.
    OakPanelling,
    /// Third class's berths.
    Pine,
    /// A bath's walls, a galley's, a pantry's, a lavatory's.
    WallTile,
    FloorTile,
    /// Red quarry tile: the floor of a room of her service.
    QuarryTile,
    /// A first-class corridor, dining saloon or public room.
    Carpet,
    /// Engine and boiler rooms, shaft tunnel and steering gear.
    EngineWall,
    /// A hold's sides, bulkheads and deckhead: rough timber.
    HoldLining,
    /// A balustrade's handrail and newels: polished oak.
    Joinery,
    /// A balustrade's bosses: gilt.
    Gilt,
    /// A liner's masts and booms: brown.
    Mast,
}

impl ShipPaint {
    pub const COUNT: usize = 27;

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
        ShipPaint::Joinery,
        ShipPaint::Gilt,
        ShipPaint::Mast,
    ];

    /// Its place in the order, as a `MeshBuilder` paint.
    pub fn index(self) -> usize {
        self as usize
    }
}

/// A part's mesh is named PART.FINISH (tools/models/kit.py); the kit holds a material each.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Finish {
    /// Iron under dark paint.
    Iron,
    /// Iron under white paint.
    White,
    Brass,
    Glass,
    /// A lamp's globe, which glows as bright as its lamp is.
    Opal,
    /// A filament lamp's bulb, which glows as bright as its lamp is.
    Glow,
    Wood,
    Tread,
    /// A pane with the dark behind it.
    Dark,
    Plate,
    Canvas,
    /// Old ice under a crust of snow.
    Ice,
    Linen,
    Baize,
    Upholstery,
    Leather,
    /// The dark of a bore with its glass gone.
    Bore,
    /// Broken glass, green at its edges.
    Shard,
    Bright,
    Coal,
    /// A furnace's fire, which glows of itself.
    Fire,
    Signal,
    /// Yellow deck paint.
    Lane,
    Mirror,
    Serge,
    Letters,
    /// Blue glazed tile.
    Faience,
    /// Green glazed tile.
    Celadon,
    /// A pane seen from inside her with the open air behind it. Never a model's own.
    Daylight,
    /// Never a model's own (nor any finish after it but Hemp, Painting, Silver, Clear and Oak).
    RedLetters,
    Tarpaulin,
    Damask,
    /// A pane seen from outside her with a lit room behind it.
    Lamplit,
    /// A house's pane with no room of her data's behind it, lit at night (ADR 0043).
    Curtained,
    /// A blind behind a house's pane, lit at night (ADR 0043).
    Blind,
    /// A deck lamp on a house's wall, lit at night (ADR 0043).
    DeckLamp,
    /// Sacking and tarred rope, a model's own.
    Hemp,
    /// An oil painting's canvas, a model's own.
    Painting,
    Silver,
    /// A pane in a hole, the one glass seen through (ADR 0385); a model's own.
    Clear,
    /// The first class's carved oak, a model's own; Wood is mahogany.
    Oak,
}

impl Finish {
    pub const COUNT: usize = 41;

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
        Finish::Hemp,
        Finish::Painting,
        Finish::Silver,
        Finish::Clear,
        Finish::Oak,
    ];

    /// By the name a model part's mesh carries after its dot (C#'s enum name).
    pub fn named(name: &str) -> Option<Finish> {
        Self::ALL.iter().copied().find(|f| format!("{f:?}") == name)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Lining {
    pub wall: ShipPaint,
    pub floor: ShipPaint,
    pub overhead: ShipPaint,
    /// The walls' paint under the dado rail; `None` for one paint from floor to deckhead.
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
