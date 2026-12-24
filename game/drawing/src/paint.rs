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
    /// A grand staircase's walls, a second-class entrance's: oak in standing panels.
    OakPanels,
    /// A first-class stateroom's walls, a saloon's: white enamel in standing panels.
    WhitePanels,
    /// A cabin's dado, a restaurant's walls, a wheelhouse's: walnut in standing panels.
    WalnutPanels,
    /// A smoking room's walls: mahogany panels inlaid with mother-of-pearl.
    InlaidPanels,
    /// Oak where no panel fits: a doorway's reveal, a wall's end.
    Oak,
    /// Mahogany where no panel fits.
    Mahogany,
    /// A grand staircase's floor: cream linoleum ruled in dark lines, a star where they cross.
    HallLino,
    /// A smoking room's floor: blue and red linoleum tiles.
    SmokingLino,
    /// The second class's floor: brown linoleum in diamonds.
    SecondLino,
    /// A first-class dining saloon's floor: linoleum in eight-pointed stars.
    SaloonLino,
    /// A lounge's carpet: green, its leaves close in tone.
    LoungeCarpet,
    /// A reception room's carpet: dark, its palmettes red and gold.
    ReceptionCarpet,
    /// A stateroom's carpet, a reading room's: one colour.
    PlainCarpet,
    /// A lounge's deckhead: white plaster in square panels.
    PanelledPlaster,
    /// A reception room's deckhead: white plaster strapwork.
    Strapwork,
    /// A fine room's deckhead between its beams, its cornice: plain white plaster.
    Plaster,
    /// A verandah's floor: chequers a stride across.
    Chequers,
    /// A private promenade's walls: dark timbers, white plaster between.
    Timbered,
    /// A gymnasium's floor: white linoleum, a dark square at each tile's corners.
    GymLino,
}

/// How a paint's picture is laid on a room's faces.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lay {
    /// By the ship's own metres: it has no figure to start or end.
    Hers,
    /// In bays, whole from corner to corner of a wall, standing on its floor.
    Bays,
    /// Outward from the middle of its room.
    Middle,
}

impl ShipPaint {
    pub const COUNT: usize = 44;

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
        ShipPaint::OakPanels,
        ShipPaint::WhitePanels,
        ShipPaint::WalnutPanels,
        ShipPaint::InlaidPanels,
        ShipPaint::Oak,
        ShipPaint::Mahogany,
        ShipPaint::HallLino,
        ShipPaint::SmokingLino,
        ShipPaint::SecondLino,
        ShipPaint::SaloonLino,
        ShipPaint::LoungeCarpet,
        ShipPaint::ReceptionCarpet,
        ShipPaint::PlainCarpet,
        ShipPaint::PanelledPlaster,
        ShipPaint::Strapwork,
        ShipPaint::Plaster,
        ShipPaint::Chequers,
        ShipPaint::Timbered,
        ShipPaint::GymLino,
    ];

    /// Its place in the order, as a `MeshBuilder` paint.
    pub fn index(self) -> usize {
        self as usize
    }

    pub fn lay(self) -> Lay {
        use ShipPaint as P;
        match self {
            P::OakPanels | P::WhitePanels | P::WalnutPanels | P::InlaidPanels | P::Timbered => {
                Lay::Bays
            }
            P::HallLino
            | P::SmokingLino
            | P::SecondLino
            | P::SaloonLino
            | P::LoungeCarpet
            | P::ReceptionCarpet
            | P::PanelledPlaster
            | P::Strapwork
            | P::Chequers
            | P::GymLino => Lay::Middle,
            _ => Lay::Hers,
        }
    }

    /// What a face too narrow for one of its panels is painted in: itself for all but a panelled one.
    pub fn unpanelled(self) -> ShipPaint {
        match self {
            ShipPaint::OakPanels => ShipPaint::Oak,
            ShipPaint::WalnutPanels | ShipPaint::InlaidPanels => ShipPaint::Mahogany,
            ShipPaint::WhitePanels | ShipPaint::Timbered => ShipPaint::Plaster,
            other => other,
        }
    }

    /// A deckhead worked in relief: it hides her beams.
    pub fn moulded(self) -> bool {
        matches!(self, ShipPaint::PanelledPlaster | ShipPaint::Strapwork)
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
    /// Never a model's own, nor is any finish after it that does not say it is.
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
    /// The pale linoleum of her grand staircases' steps, a model's own.
    Lino,
    /// Dark cast bronze, a model's own.
    Bronze,
    /// A dome's milk glass, the sky over it by day and her lamps behind it by night (ADR 0404).
    Milk,
    /// Her halls' figured cloth, a model's own.
    Brocade,
    /// Stained glass in lead, a model's own; lit as Milk is.
    PaleGlass,
    AmberGlass,
    SeaGlass,
    /// Her reception room's hunt in wools, a model's own.
    Tapestry,
    /// Her restaurant's lamp shades, a model's own; lit as Milk is.
    RoseSilk,
    /// A fiddle's spruce, maple and ebony, each part laid on its place in one picture; a model's own.
    Varnish,
}

impl Finish {
    pub const COUNT: usize = 51;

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
        Finish::Lino,
        Finish::Bronze,
        Finish::Milk,
        Finish::Brocade,
        Finish::PaleGlass,
        Finish::AmberGlass,
        Finish::SeaGlass,
        Finish::Tapestry,
        Finish::RoseSilk,
        Finish::Varnish,
    ];

    /// One picture laid whole over its mesh, whatever size it is drawn at.
    pub fn pictured(self) -> bool {
        matches!(self, Finish::Painting | Finish::Tapestry | Finish::Varnish)
    }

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
            Some(ShipPaint::WalnutPanels),
        );
        assert_eq!(cabin.of(false, false, true), ShipPaint::WalnutPanels);
        assert_eq!(cabin.of(false, false, false), ShipPaint::CabinWall);
        assert_eq!(cabin.of(true, false, true), ShipPaint::CabinFloor);
        assert_eq!(
            cabin.to_string(),
            "CabinWall over WalnutPanels, CabinFloor underfoot, Ceiling overhead"
        );
    }
}
