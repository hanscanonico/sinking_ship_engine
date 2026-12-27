//! A room's kind: by its name when that says, else by its machinery, else by shape and place.

use crate::furniture_kind::FurnitureKind;
use crate::her_walls;
use crate::room_kind::RoomKind;
use sim::ship_blocker::{BlockerShape, ShipBlocker};
use sim::ship_layout::ShipLayout;
use sim::ship_room::ShipRoom;

/// A room narrower than this is a passage or a cuddy.
pub(crate) const CORRIDOR: f64 = 1.8;

/// A room below her main deck this big or bigger is a hold.
pub(crate) const HOLD_AREA: f64 = 40.0;

/// A room over her main deck this big or bigger is a saloon.
pub(crate) const SALOON_AREA: f64 = 15.0;

/// A box on a room's floor taller than this is machinery, not furniture.
pub const FURNITURE_HEIGHT: f64 = 1.2;

/// How near its floor a box stands to stand on it.
pub(crate) const ON_FLOOR: f64 = 0.05;

/// First match wins; `named` cuts "officer" and "engineer" first (officers' rooms are no office).
const WORDS: &[(&str, RoomKind)] = &[
    ("dining", RoomKind::Dining),
    ("staircase", RoomKind::Staircase),
    ("deck corridor", RoomKind::FirstCorridor),
    ("berths", RoomKind::Berths),
    ("quarters", RoomKind::Berths),
    ("cabins", RoomKind::Berths),
    ("stateroom", RoomKind::Cabin),
    ("printer's room", RoomKind::Service),
    ("'s room", RoomKind::Cabin),
    ("s' room", RoomKind::Cabin),
    ("'s cabin", RoomKind::Cabin),
    ("s' cabin", RoomKind::Cabin),
    ("third-class room", RoomKind::Cabin),
    ("hospital", RoomKind::Berths),
    ("'s mess", RoomKind::Saloon),
    ("s' mess", RoomKind::Saloon),
    ("sitting room", RoomKind::Saloon),
    ("lavatory", RoomKind::Service),
    ("pantry", RoomKind::Service),
    ("servery", RoomKind::Service),
    ("cloak room", RoomKind::Service),
    ("darkroom", RoomKind::Service),
    ("marconi room", RoomKind::Service),
    ("silent room", RoomKind::Service),
    ("chart room", RoomKind::Service),
    ("navigating room", RoomKind::Service),
    ("vestibule", RoomKind::Passage),
    ("promenade", RoomKind::Saloon),
    ("tank room", RoomKind::Tank),
    ("machinery room", RoomKind::Tank),
    ("galley", RoomKind::Service),
    ("gymnasium", RoomKind::Service),
    ("office", RoomKind::Service),
    ("shop", RoomKind::Service),
    ("surgery", RoomKind::Service),
    ("lamp room", RoomKind::Service),
    ("linen room", RoomKind::Service),
    ("drying room", RoomKind::Service),
    ("potato", RoomKind::Service),
    ("ash place", RoomKind::Service),
    ("instrument room", RoomKind::Service),
    ("wardrobe room", RoomKind::Service),
    ("bake", RoomKind::Service),
    ("bread room", RoomKind::Service),
    ("vegetable", RoomKind::Service),
    ("larder", RoomKind::Service),
    ("knives", RoomKind::Service),
    ("cold store", RoomKind::Service),
    ("wash place", RoomKind::Service),
    ("w.c.", RoomKind::Service),
    ("t.r.s.", RoomKind::Service),
    ("room marked l", RoomKind::Service),
    ("café", RoomKind::Public),
    ("restaurant", RoomKind::Public),
    ("lounge", RoomKind::Public),
    ("smoking", RoomKind::Public),
    ("reading", RoomKind::Public),
    ("reception", RoomKind::Public),
    ("entrance", RoomKind::Public),
    ("general room", RoomKind::Public),
    ("open space", RoomKind::Public),
    ("library", RoomKind::Public),
    ("double bottom", RoomKind::Tank),
    ("side passage", RoomKind::Tank),
    ("peak tank", RoomKind::Tank),
    ("passage", RoomKind::Passage),
    ("ladder", RoomKind::Passage),
    ("stair", RoomKind::Passage),
    ("landing", RoomKind::Passage),
    ("shaft tunnel", RoomKind::Shaft),
    ("steering gear", RoomKind::Steering),
    ("chain locker", RoomKind::Locker),
    ("car deck", RoomKind::Vehicle),
    ("store", RoomKind::Hold),
    ("bunker", RoomKind::Hold),
    ("coal", RoomKind::Hold),
    ("coke", RoomKind::Hold),
    ("engine", RoomKind::Engine),
    ("stokehold", RoomKind::Engine),
    ("dynamo", RoomKind::Engine),
    ("switchboard", RoomKind::Engine),
    ("evaporator", RoomKind::Engine),
    ("pump room", RoomKind::Engine),
    ("hold", RoomKind::Hold),
    ("baggage", RoomKind::Hold),
    ("mail room", RoomKind::Hold),
    ("specie room", RoomKind::Hold),
    ("wheelhouse", RoomKind::Helm),
    ("pilothouse", RoomKind::Helm),
    ("corridor", RoomKind::Passage),
    ("road", RoomKind::Passage),
    ("bar", RoomKind::Saloon),
    ("saloon", RoomKind::Saloon),
    ("boiler", RoomKind::Boiler),
    ("bath", RoomKind::Bath),
    ("court", RoomKind::Squash),
    ("lobby", RoomKind::Passage),
];

/// A narrow room is a passage with 2+ `doorways`, else a cuddy; with none given, a passage.
pub fn of(
    layout: &ShipLayout,
    mut doorways: Option<&mut dyn FnMut(usize) -> i32>,
) -> Vec<RoomKind> {
    let machinery: Vec<&ShipBlocker> = layout
        .blockers
        .iter()
        .filter(|b| {
            b.shape == BlockerShape::Box
                && !her_walls::is_wall(b)
                && b.top - b.bottom > FURNITURE_HEIGHT
                && FurnitureKind::named(&b.name).is_none()
        })
        .collect();

    let mut top_floor = f64::NEG_INFINITY;
    let mut wheelhouse = false;
    for room in &layout.rooms {
        top_floor = top_floor.max(room.floor_height);
        wheelhouse = wheelhouse || says(&room.name, Says::Wheelhouse);
    }

    (0..layout.rooms.len())
        .map(|index| {
            kind_of(
                index,
                &layout.rooms[index],
                &machinery,
                top_floor,
                wheelhouse,
                &mut doorways,
            )
        })
        .collect()
}

pub fn named(name: &str) -> Option<RoomKind> {
    let named = name
        .to_lowercase()
        .replace("officer", "")
        .replace("engineer", "");
    WORDS
        .iter()
        .find(|(word, _)| named.contains(word))
        .map(|&(_, kind)| kind)
}

/// What a room's name says past its kind: her rooms' English words read in one place.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Says {
    FirstClass,
    SecondClass,
    ThirdClass,
    Officers,
    Parlour,
    Promenade,
    Dining,
    Smoking,
    Barber,
    Galley,
    Gymnasium,
    Post,
    TurkishBath,
    SwimmingBath,
    Gallery,
    Fish,
    Coal,
    Sails,
    Mail,
    Baggage,
    Bosun,
    Stokehold,
    Mess,
    Crew,
    Working,
    Stateroom,
    Office,
    Laid,
    Turbine,
    Wheelhouse,
    Bridge,
    Washing,
    Provisions,
    DeckChairs,
    Workroom,
    Workshop,
    Switchboard,
    Cold,
    Meat,
    Bread,
    Lamps,
    Paint,
    Drink,
    Hospital,
    Jars,
    Carpenter,
    Sitting,
    PalmCourt,
}

impl Says {
    fn words(self) -> &'static [&'static str] {
        match self {
            Says::FirstClass => &["first"],
            Says::SecondClass => &["second-class"],
            Says::ThirdClass => &["third"],
            Says::Officers => &["officers"],
            Says::Parlour => &["parlour"],
            Says::Promenade => &["private promenade"],
            Says::Dining => &["dining"],
            Says::Smoking => &["smoking"],
            Says::Barber => &["barber"],
            Says::Galley => &["galley"],
            Says::Gymnasium => &["gymnasium"],
            Says::Post => &["post"],
            Says::TurkishBath => &["turkish"],
            Says::SwimmingBath => &["swimming"],
            Says::Gallery => &["gallery"],
            Says::Fish => &["fish"],
            Says::Coal => &["coal", "coke", "bunker"],
            Says::Sails => &["sail"],
            Says::Mail => &["mail", "baggage"],
            Says::Baggage => &["baggage"],
            Says::Bosun => &["bosun"],
            Says::Stokehold => &["stokehold"],
            Says::Mess => &["mess"],
            Says::Crew => &["quarters"],
            Says::Working => &["working"],
            // A traced stateroom (CabinDressing.STATEROOMS).
            Says::Stateroom => &["stateroom", "third-class room"],
            // LinerService.OFFICES: read with "officer" taken out (`service_fittings`).
            Says::Office => &[
                "office",
                "marconi room",
                "silent room",
                "chart room",
                "navigating room",
            ],
            // Where passengers dine or sit: their tables laid with a cloth.
            Says::Laid => &[
                "saloon",
                "lounge",
                "dining",
                "café",
                "cafe",
                "restaurant",
                "sitting room",
                "stateroom",
                "smoking",
                "reading",
            ],
            Says::Turbine => &["turbine"],
            Says::Wheelhouse => &["wheelhouse", "pilothouse"],
            Says::Bridge => &["wheelhouse", "pilothouse"],
            // Where her people wash: dressed as a washroom (`room_dressing`).
            Says::Washing => &["lavatory", "w.c.", "wash place", "room marked l"],
            // Stores her galleys draw on, kept as service rooms: stowed as a hold is (ADR 0256).
            Says::Provisions => &[
                "vegetable store",
                "potato store",
                "bread room",
                "larder",
                "cold store",
            ],
            Says::DeckChairs => &["deck chair"],
            // Worked in dry, as her offices are: paint and boards, no tile (ADR 0261).
            Says::Workroom => &[
                "carpenter's shop",
                "lamp room",
                "darkroom",
                "instrument room",
                "printer's room",
                "wardrobe room",
                "cloak room",
                "linen room",
            ],
            Says::Workshop => &["workshop"],
            Says::Switchboard => &["switchboard"],
            // Kept cold by her brine: lined white and piped (ADR 0266).
            Says::Cold => &[
                "beef store",
                "mutton store",
                "meat",
                "poultry",
                "fish store",
                "ice store",
                "ice cream",
                "milk",
                "butter",
                "egg store",
                "bacon",
                "fruit",
                "cold store",
                "refrigerated",
            ],
            // Hung from rails on hooks, not stowed (ADR 0267).
            Says::Meat => &[
                "beef",
                "mutton",
                "meat",
                "poultry",
                "bacon",
                "thawing",
                "butcher's shop",
            ],
            Says::Bread => &["bread", "bake"],
            Says::Lamps => &["lamp", "electrical"],
            // Kept in cans and drums: her paint, her engineers' oil.
            Says::Paint => &["paint", "engineers' store"],
            Says::Drink => &["champagne", "mineral water", "wine", "spirit"],
            Says::Hospital => &["hospital"],
            Says::Carpenter => &["carpenter's shop"],
            Says::Sitting => &["sitting room"],
            Says::PalmCourt => &["palm court"],
            // Food, physic or a photographer's bottles: what a shelf of jars belongs to.
            Says::Jars => &[
                "pantry",
                "servery",
                "surgery",
                "scullery",
                "darkroom",
                "bake",
                "bread",
                "larder",
                "vegetable",
                "store",
            ],
        }
    }
}

/// A parlour suite's rooms are; the captain's sitting room is not.
pub(crate) fn is_first_class(name: &str) -> bool {
    says(name, Says::FirstClass) || says(name, Says::Parlour) || name == "sitting room"
}

/// Where she serves drink: "bar" by itself, so no barber's shop, and not where its men sleep.
pub(crate) fn is_bar(name: &str) -> bool {
    let named = name.to_lowercase();
    let mut words = named.split(|letter: char| !letter.is_alphanumeric());
    words.any(|word| word == "bar") && !says(name, Says::Crew)
}

/// A room's name without its whereabouts: "…, D deck aft of O" and "…, D deck" are one name.
pub(crate) fn plain_name(name: &str) -> &str {
    name.split(',').next().unwrap_or(name)
}

/// Rooms a body would shut itself into: a cabin, a bathroom, a lavatory, a dormitory.
pub fn wants_a_door(room: &ShipRoom, kind: RoomKind) -> bool {
    match kind {
        RoomKind::Cabin | RoomKind::Berths => true,
        RoomKind::Bath => {
            !says(&room.name, Says::SwimmingBath) && !says(&room.name, Says::TurkishBath)
        }
        RoomKind::Service => says(&room.name, Says::Washing),
        _ => false,
    }
}

/// "officers' lavatory" is no office: the word is cut before the name is read.
pub fn is_office(name: &str) -> bool {
    says(&name.to_lowercase().replace("officer", ""), Says::Office)
}

pub fn says(name: &str, what: Says) -> bool {
    let named = name.to_lowercase();
    what.words().iter().any(|word| named.contains(word))
}

fn kind_of(
    index: usize,
    room: &ShipRoom,
    machinery: &[&ShipBlocker],
    top_floor: f64,
    wheelhouse: bool,
    doorways: &mut Option<&mut dyn FnMut(usize) -> i32>,
) -> RoomKind {
    if let Some(kind) = named(&room.name) {
        return kind;
    }

    for blocker in machinery {
        if (blocker.bottom - room.floor_height).abs() < ON_FLOOR
            && room.area.has_point(blocker.area.get_center())
        {
            return RoomKind::Engine;
        }
    }

    let size = room.area.size;
    if size.x.min(size.y) < CORRIDOR {
        let passage = match doorways {
            Some(count) => count(index) >= 2,
            None => true,
        };
        return if passage {
            RoomKind::Passage
        } else {
            RoomKind::Cuddy
        };
    }

    let area = size.x * size.y;
    if room.floor_height >= top_floor && area < SALOON_AREA && !wheelhouse {
        return RoomKind::Helm;
    }

    if room.floor_height < 0.0 {
        return if area >= HOLD_AREA {
            RoomKind::Hold
        } else {
            RoomKind::Steerage
        };
    }

    if area >= SALOON_AREA {
        RoomKind::Saloon
    } else {
        RoomKind::Cabin
    }
}

/// CabinDressing.BERTH_COUNTS.
const COUNTS: [(&str, i32); 9] = [
    ("single", 1),
    ("one", 1),
    ("two", 2),
    ("three", 3),
    ("four", 4),
    ("five", 5),
    ("six", 6),
    ("eight", 8),
    ("ten", 10),
];

pub fn is_stateroom(room: &ShipRoom) -> bool {
    says(&room.name, Says::Stateroom)
}

/// "three-berth …" gives 3; 0 when the name says none.
pub fn berths_named(room: &ShipRoom) -> i32 {
    let named = room.name.to_lowercase();
    let Some(dash) = named.find("-berth") else {
        return 0;
    };
    if dash == 0 {
        return 0;
    }
    let first = &named[..dash];
    COUNTS
        .iter()
        .find(|(word, _)| *word == first)
        .map_or(0, |&(_, count)| count)
}
