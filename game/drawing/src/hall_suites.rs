//! What her halls are furnished with, each as it was photographed (tools/models/salons.py).

use crate::furniture_fittings::{ARMCHAIR_BOX, CARD_TABLE_BOX, SETTEE_BOX};
use crate::furniture_kind::FurnitureKind;
use crate::lamp_hang::CHANDELIER_LIGHT;
use crate::public_fittings::{self, Style};
use crate::room_furniture::Piece;
use crate::room_kinds::{self, Says};
use glam::Vec3 as GVec3;

pub const TUB_CHAIR: &str = "tub_chair";
pub const LOUNGE_SETTEE: &str = "lounge_settee";
pub const LOUNGE_TABLE: &str = "lounge_table";
pub const WING_CHAIR: &str = "wing_chair";
pub const CLUB_CHAIR: &str = "club_chair";
pub const PEDESTAL_TABLE: &str = "pedestal_table";
pub const SALON_CHAIR: &str = "salon_chair";
pub const CANE_CHAIR: &str = "cane_chair";
pub const CANE_SETTEE: &str = "cane_settee";
pub const ROUND_TABLE: &str = "round_table";
pub const FIREPLACE: &str = "fireplace";
/// Under a seascape in mahogany, where the others have a mirror.
pub const SMOKING_FIREPLACE: &str = "smoking_fireplace";
pub const UPRIGHT_PIANO: &str = "upright_piano";
pub const GRAND_PIANO: &str = "grand_piano";
pub const PALM: &str = "palm_stand";

pub const SMALL_TABLE_BOX: GVec3 = GVec3::new(0.7, 0.7, 0.7);
/// To its shelf.
pub const FIREPLACE_BOX: GVec3 = GVec3::new(1.9, 0.42, 1.2);
pub const UPRIGHT_PIANO_BOX: GVec3 = GVec3::new(1.5, 0.62, 1.3);
pub const GRAND_PIANO_BOX: GVec3 = GVec3::new(1.5, 2.1, 1.0);
/// Its stand, its pot and the foot of its stems.
pub const PALM_BOX: GVec3 = GVec3::new(0.45, 0.45, 1.0);
/// Metres its leaves reach from its middle.
pub const PALM_REACH: f64 = 0.69;

/// Metres under its mount it comes down and is lit, and about it that it reaches.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HallLamp {
    pub part: &'static str,
    pub drop: f64,
    pub reach: f64,
    pub light: f64,
}

const fn lamp_of(part: &'static str, drop: f64, reach: f64, light: f64) -> HallLamp {
    HallLamp {
        part,
        drop,
        reach,
        light,
    }
}

pub const ELECTROLIER: HallLamp = lamp_of(
    public_fittings::CHANDELIER,
    public_fittings::CHANDELIER_DROP,
    public_fittings::CHANDELIER_REACH,
    CHANDELIER_LIGHT as f64,
);
pub const BOWL: HallLamp = lamp_of("bowl_light", 0.35, 0.335, 0.21);
pub const CLUSTER: HallLamp = lamp_of("tulip_cluster", 0.31, 0.425, 0.2);
pub const HOLDER: HallLamp = lamp_of("holder_light", 0.22, 0.1, 0.16);

const LAMPS: [&HallLamp; 4] = [&ELECTROLIER, &BOWL, &CLUSTER, &HOLDER];

/// The lamp a part is, where it is a hall's.
pub fn lamp(part: &str) -> Option<&'static HallLamp> {
    LAMPS.into_iter().find(|lamp| lamp.part == part)
}

/// What a hall's deckhead lamps are; None leaves them the fleet's globes.
pub(crate) fn overhead(style: Style, name: &str) -> Option<&'static HallLamp> {
    let second = room_kinds::says(name, Says::SecondClass);
    match style {
        Style::Lounge => Some(&ELECTROLIER),
        Style::Smoking if !second => Some(&CLUSTER),
        Style::Landing | Style::Entrance if !second => Some(&BOWL),
        Style::Reading | Style::Reception | Style::Restaurant => Some(&BOWL),
        Style::Landing | Style::Entrance | Style::Smoking => Some(&HOLDER),
        Style::Cafe | Style::Third => Some(&HOLDER),
        Style::Saloon => None,
    }
}

/// One armchair in this many of a smoking room has wings.
const WINGED: usize = 4;

/// The part a hall's piece is drawn with and the box it is made to; None where it is the fleet's.
pub fn part(piece: &Piece) -> Option<(&'static str, GVec3)> {
    let name = &piece.room.name;
    let says = |what: Says| room_kinds::says(name, what);
    if says(Says::ThirdClass) {
        return None;
    }
    let style = public_fittings::style_named(name);
    let second = says(Says::SecondClass);
    match piece.kind {
        FurnitureKind::Armchair => {
            let part = match style {
                Style::Lounge => TUB_CHAIR,
                Style::Smoking if !second && piece.index.is_multiple_of(WINGED) => WING_CHAIR,
                Style::Smoking => CLUB_CHAIR,
                Style::Reading => SALON_CHAIR,
                Style::Reception => CANE_CHAIR,
                _ if says(Says::PalmCourt) => CANE_CHAIR,
                _ if says(Says::Sitting) => SALON_CHAIR,
                _ => return None,
            };
            Some((part, ARMCHAIR_BOX))
        }
        FurnitureKind::Settee => {
            let part = match style {
                Style::Entrance if second => CANE_SETTEE,
                Style::Entrance | Style::Landing | Style::Lounge | Style::Reading => LOUNGE_SETTEE,
                _ if says(Says::Sitting) => LOUNGE_SETTEE,
                _ => return None,
            };
            Some((part, SETTEE_BOX))
        }
        FurnitureKind::Table => {
            let part = match style {
                Style::Lounge | Style::Reading => LOUNGE_TABLE,
                Style::Reception | Style::Cafe => ROUND_TABLE,
                _ if says(Says::PalmCourt) || says(Says::Promenade) => ROUND_TABLE,
                _ => return None,
            };
            Some((part, SMALL_TABLE_BOX))
        }
        FurnitureKind::CardTable if style == Style::Smoking && !second => {
            Some((PEDESTAL_TABLE, CARD_TABLE_BOX))
        }
        FurnitureKind::Fireplace if style == Style::Smoking => {
            Some((SMOKING_FIREPLACE, FIREPLACE_BOX))
        }
        _ => None,
    }
}
