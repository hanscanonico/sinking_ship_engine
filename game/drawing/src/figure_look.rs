//! Each seat's figure, from the seat alone and none of it the sim's; colours rgba in gamma space.

use crate::maths::{gamma, lerp_colour, linear};
use glam::Vec4;

/// The linear grey a tinted part's map is written about (ADR 0003).
pub(crate) const GREY: f32 = 0.5;

pub(crate) const SKIN_SLOT: &str = "Skin";

/// By file name, `assets/figures/NAME.glb`, in this order.
pub const FIGURES: [&str; 7] = [
    "person", "woman", "stout", "slight", "broad", "fuller", "slender",
];

/// Seats before a look comes round again: as many as a ship has at most.
pub const ROUND: i32 = 16;

pub(crate) const MAN: usize = 0;
pub(crate) const WOMAN: usize = 1;
pub const STOUT: usize = 2;
pub const SLIGHT: usize = 3;
pub(crate) const BROAD: usize = 4;
pub(crate) const FULLER: usize = 5;
pub(crate) const SLENDER: usize = 6;

/// Unity's `SeatFigure.Far`: PART_LOD1 is PART with fewer faces.
pub const FAR: &str = "_LOD1";

pub fn woman_of(figure: usize) -> bool {
    figure == WOMAN || figure == FULLER || figure == SLENDER
}

pub(crate) const OUTFITS: [&str; 3] = ["Hand", "Jacket", "Suit"];

/// Each a mesh named for its outfit and the piece (HandFront, SuitCollar).
pub(crate) const PIECES: [&str; 6] = ["Front", "Band", "Collar", "Tie", "Waistcoat", "Cuffs"];

pub const BOWLER: &str = "Bowler";

/// The hand's shirt cut away where a waistcoat covers it.
pub(crate) const VESTED: &str = "Vested";

pub const BLOUSE: &str = "Blouse";
pub const SKIRT: &str = "Skirt";

/// No mesh at all, under a cap or not.
pub const BALD: &str = "Bald";

pub(crate) const HAIR_STYLES: [&str; 4] = ["Hair", "HairCrop", "HairSlick", BALD];

pub const CAPPED: &str = "Capped";

pub const MOUSTACHE: &str = "Moustache";

/// Blend shapes on the body, in groups of which a seat takes one or none.
pub const FACES: [&[&str]; 4] = [
    &["JawWide", "JawNarrow"],
    &["NoseLong", "NoseBroad", "NoseSmall"],
    &["CheekBones", "Gaunt", "Jowls"],
    &["ChinOut"],
];

/// Share of the whole target a face goes toward each shape it takes.
pub const FACE_WEIGHT: f32 = 0.6;

const HEADS: [usize; 16] = [2, 0, 1, 0, 0, 3, 1, 2, 0, 3, 2, 0, 3, 0, 0, 1];

const WHISKERED: [bool; 16] = [
    true, false, true, false, false, true, true, false, true, true, true, false, true, true, false,
    false,
];

const fn rgb(r: f32, g: f32, b: f32) -> Vec4 {
    Vec4::new(r, g, b, 1.0)
}

pub(crate) const COLOURS: [Vec4; 8] = [
    rgb(0.55, 0.16, 0.12),
    rgb(0.13, 0.25, 0.45),
    rgb(0.62, 0.50, 0.18),
    rgb(0.18, 0.38, 0.22),
    rgb(0.42, 0.22, 0.45),
    rgb(0.70, 0.42, 0.20),
    rgb(0.25, 0.45, 0.50),
    rgb(0.50, 0.50, 0.48),
];

const WHO: [usize; 16] = [
    MAN, WOMAN, STOUT, SLIGHT, SLENDER, BROAD, MAN, STOUT, FULLER, SLIGHT, BROAD, WOMAN, STOUT,
    SLIGHT, SLENDER, MAN,
];

const HAIRS: [Vec4; 8] = [
    rgb(0.20, 0.13, 0.08),
    rgb(0.48, 0.47, 0.45),
    rgb(0.50, 0.38, 0.20),
    rgb(0.07, 0.06, 0.05),
    rgb(0.30, 0.19, 0.10),
    rgb(0.62, 0.61, 0.58),
    rgb(0.42, 0.20, 0.10),
    rgb(0.13, 0.10, 0.08),
];

const TROUSERS: [Vec4; 4] = [
    rgb(0.16, 0.15, 0.14),
    rgb(0.26, 0.22, 0.17),
    rgb(0.20, 0.20, 0.22),
    rgb(0.30, 0.27, 0.22),
];

const SHIRTS: [Vec4; 4] = [
    rgb(0.80, 0.79, 0.75),
    rgb(0.74, 0.69, 0.58),
    rgb(0.52, 0.56, 0.60),
    rgb(0.62, 0.61, 0.58),
];

const FELTS: [Vec4; 4] = [
    rgb(0.06, 0.055, 0.05),
    rgb(0.22, 0.15, 0.10),
    rgb(0.10, 0.12, 0.20),
    rgb(0.40, 0.39, 0.37),
];

const WAISTCOATS: [Vec4; 4] = [
    rgb(0.22, 0.15, 0.10),
    rgb(0.20, 0.20, 0.21),
    rgb(0.11, 0.13, 0.22),
    rgb(0.30, 0.26, 0.20),
];

const TIES: [Vec4; 4] = [
    rgb(0.20, 0.05, 0.06),
    rgb(0.06, 0.08, 0.18),
    rgb(0.03, 0.03, 0.03),
    rgb(0.05, 0.13, 0.08),
];

const SKINS: [i32; 8] = [1, 2, 0, 0, 1, 2, 1, 0];
const CAPS: [bool; 8] = [true, true, false, false, false, true, true, true];

const VESTS: [bool; 8] = [true, false, false, false, false, false, true, false];

/// Share of the sim's body (1.70 m to the crown).
const HEIGHTS: [f32; 8] = [1.0, 0.975, 0.99, 0.965, 1.0, 0.98, 0.97, 0.99];
const WOMENS: [f32; 8] = [0.94, 0.93, 0.955, 0.945, 0.935, 0.95, 0.94, 0.93];

#[derive(Clone, Debug, PartialEq)]
pub struct FigureLook {
    pub figure: usize,
    pub is_woman: bool,
    pub outfit: &'static str,
    pub feet: &'static str,
    pub cap: bool,
    pub braces: bool,
    pub waistcoat: bool,
    /// 0 young, 1 grown, 2 old a man's; 3 to 5 a woman's the same.
    pub skin: i32,
    pub hair: Vec4,
    /// Coat or blouse, trousers or skirt, shirt, boots, and cap or hat.
    pub upper: Vec4,
    pub lower: Vec4,
    pub shirt: Vec4,
    pub leather: Vec4,
    pub cloth: Vec4,
    pub vest: Vec4,
    pub tie: Vec4,
    /// Share of the sim's body: nobody is taller than that.
    pub height: f32,
    /// A woman's is always her hair put up, "Hair".
    pub hair_style: &'static str,
    pub moustached: bool,
    /// Index in each group of FACES, or -1 for none.
    jaw: i32,
    nose: i32,
    cheeks: i32,
    chin: i32,
}

/// How a figure's material slot is lit (ADR 0039); Plain is lit as the standard.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Matter {
    Skin,
    Hair,
    Eye,
    Wool,
    Cotton,
    Linen,
    Silk,
    Felt,
    Plain,
}

/// By the word after the dot, as `FigureLook::tint` reads it; the same on every seat.
pub fn matter_of(slot: &str) -> Matter {
    let part = match slot.find('.') {
        Some(dot) => &slot[dot + 1..],
        None => slot,
    };
    match part {
        SKIN_SLOT => Matter::Skin,
        "Eyes" => Matter::Eye,
        "Hair" | "HairUp" | "HairCrop" | "HairSlick" | "Brows" | MOUSTACHE => Matter::Hair,
        "Coat" | "Trousers" | "Skirt" | "Waistcoat" | "Cap" => Matter::Wool,
        "Shirt" | "Bodice" | "Braces" | "Stockings" => Matter::Cotton,
        "Collar" => Matter::Linen,
        "Tie" | "Ribbon" | "Hatband" => Matter::Silk,
        "Hat" | BOWLER => Matter::Felt,
        _ => Matter::Plain,
    }
}

/// Unity's `Color.grayscale`.
pub(crate) fn grayscale(colour: Vec4) -> f32 {
    (0.299 * colour.x) + (0.587 * colour.y) + (0.114 * colour.z)
}

fn wrap(seat: i32, count: i32) -> usize {
    (((seat % count) + count) % count) as usize
}

impl FigureLook {
    pub fn new(seat: i32) -> FigureLook {
        let at = wrap(seat, COLOURS.len() as i32);
        let figure = WHO[wrap(seat, ROUND)];
        let is_woman = woman_of(figure);
        let outfit = if is_woman {
            BLOUSE
        } else {
            OUTFITS[at % OUTFITS.len()]
        };
        let suit = outfit == "Suit";
        let feet = if suit { "Shoes" } else { "Boots" };
        let cap = CAPS[at];
        let waistcoat = outfit == "Hand" && VESTS[at];
        let braces = outfit == "Hand" && !waistcoat;
        let skin = SKINS[at] + if is_woman { 3 } else { 0 };
        let hair = HAIRS[at];

        // Cloth takes a dye duller than paint: the seat's colour drawn toward its own grey.
        let dye = lerp_colour(COLOURS[at], Vec4::ONE * grayscale(COLOURS[at]), 0.3) * 0.8;
        let upper = if suit { dye * 0.55 } else { dye };
        let lower = if suit {
            upper
        } else {
            TROUSERS[at % TROUSERS.len()]
        };
        let shirt = SHIRTS[at % SHIRTS.len()];
        let leather = if suit {
            rgb(0.20, 0.11, 0.06)
        } else {
            rgb(0.07, 0.06, 0.055)
        };
        let cloth = if is_woman {
            FELTS[at % FELTS.len()]
        } else if suit {
            FELTS[at % 2]
        } else {
            TROUSERS[(at + 1) % TROUSERS.len()]
        };
        let vest = WAISTCOATS[at % WAISTCOATS.len()];
        let tie = if suit {
            rgb(0.025, 0.025, 0.03)
        } else {
            TIES[at % TIES.len()]
        };
        let height = if is_woman { WOMENS[at] } else { HEIGHTS[at] };

        let round = wrap(seat, ROUND) as i32;
        let hair_style = if is_woman {
            "Hair"
        } else {
            HAIR_STYLES[HEADS[round as usize]]
        };
        let moustached = !is_woman && WHISKERED[round as usize];

        FigureLook {
            figure,
            is_woman,
            outfit,
            feet,
            cap,
            braces,
            waistcoat,
            skin,
            hair,
            upper,
            lower,
            shirt,
            leather,
            cloth,
            vest,
            tie,
            height,
            hair_style,
            moustached,
            jaw: (round % 3) - 1,
            nose: (((round * 3) + (round / 4)) % 4) - 1,
            cheeks: ((round * 5) + 1) % 4 - 1,
            chin: if (round * 7) % 3 == 0 { 0 } else { -1 },
        }
    }

    pub fn dressed(&self) -> String {
        if self.waistcoat {
            format!("{}{}", self.outfit, VESTED)
        } else {
            self.outfit.to_owned()
        }
    }

    pub fn face(&self, shape: &str) -> f32 {
        let taken = [self.jaw, self.nose, self.cheeks, self.chin];
        for (group, shapes) in FACES.iter().enumerate() {
            if let Some(at) = shapes.iter().position(|named| *named == shape) {
                return if taken[group] == at as i32 {
                    FACE_WEIGHT
                } else {
                    0.0
                };
            }
        }

        0.0
    }

    /// By the mesh's name less any _LOD1.
    pub fn wears(&self, part: &str) -> bool {
        let suit = self.outfit == "Suit";
        let hair = if self.cap {
            format!("{}{}", self.hair_style, CAPPED)
        } else {
            self.hair_style.to_owned()
        };
        part == "Body"
            || part == self.dressed()
            || part == self.feet
            || (self.hair_style != BALD && part == hair)
            || (part == "Cap" && self.cap && !self.is_woman && !suit)
            || (part == BOWLER && self.cap && suit)
            || (part == "Hat" && self.cap && self.is_woman)
            || (part == "Braces" && self.braces)
            || (part == SKIRT && self.is_woman)
            || (part == MOUSTACHE && self.moustached)
            || self.is_piece(part)
    }

    pub(crate) fn is_piece(&self, part: &str) -> bool {
        if self.is_woman || !part.starts_with(self.outfit) || part.len() == self.outfit.len() {
            return false;
        }

        let piece = &part[self.outfit.len()..];
        PIECES.contains(&piece) && (piece != "Waistcoat" || self.outfit != "Hand" || self.waistcoat)
    }

    /// Drawn on its own arms before its eyes (FirstPersonArms): nothing at its neck or chest.
    pub fn on_arms(&self, part: &str) -> bool {
        part == "Body"
            || part == self.dressed()
            || (part == format!("{}Cuffs", self.outfit) && self.is_piece(part))
    }

    pub fn set_of(slot: &str) -> &str {
        match slot.find('.') {
            Some(dot) => &slot[..dot],
            None => slot,
        }
    }

    /// Its base colour's factor: white for a slot drawn in its own colours.
    pub fn tint(&self, slot: &str) -> Vec4 {
        let part = match slot.find('.') {
            Some(dot) => &slot[dot + 1..],
            None => slot,
        };
        match part {
            "Coat" | "Bodice" => Self::over(self.upper),
            "Shirt" => match Self::set_of(slot) {
                "Hand" => Self::over(self.upper),
                "Jacket" => Self::over(self.shirt),
                _ => Vec4::ONE,
            },
            "Trousers" | "Skirt" => Self::over(self.lower),
            "Leather" => Self::over(self.leather),
            "Hair" | "HairUp" | "HairCrop" | "HairSlick" | "Brows" | MOUSTACHE => {
                Self::over(self.hair)
            }
            "Cap" | "Hat" => Self::over(self.cloth),
            "Ribbon" => {
                // No weave of its own, so drawn plain: the colour itself, not a tint over GREY.
                let ribbon = self.upper * 0.8;
                Vec4::new(ribbon.x, ribbon.y, ribbon.z, 1.0)
            }
            "Stockings" => rgb(0.035, 0.032, 0.032),
            "Waistcoat" => Self::over(self.vest),
            "Bowler" => Self::over(self.cloth),
            "Collar" => rgb(0.80, 0.79, 0.76),
            "Tie" => self.tie,
            "Hatband" => rgb(0.02, 0.02, 0.02),
            "Buttons" => rgb(0.06, 0.05, 0.04),
            "Braces" => rgb(0.16, 0.11, 0.07),
            _ => Vec4::ONE,
        }
    }

    /// The tint that brings a map written about GREY to a colour.
    pub fn over(wanted: Vec4) -> Vec4 {
        let lin = linear(wanted);
        let tint = gamma(Vec4::new(lin.x / GREY, lin.y / GREY, lin.z / GREY, 1.0));
        Vec4::new(tint.x, tint.y, tint.z, 1.0)
    }

    pub fn worn<'a>(&self, meshes: impl IntoIterator<Item = &'a str>) -> Vec<&'a str> {
        meshes
            .into_iter()
            .filter(|mesh| self.wears(mesh.strip_suffix(FAR).unwrap_or(mesh)))
            .collect()
    }

    /// Weights 0 to 1 (Unity set them times a hundred).
    pub fn morphs(&self) -> Vec<(&'static str, f32)> {
        FACES
            .iter()
            .flat_map(|group| group.iter())
            .map(|shape| (*shape, self.face(shape)))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_tint_brings_its_grey_map_to_the_colour_wanted() {
        let wanted = rgb(0.55, 0.16, 0.12);
        let tint = linear(FigureLook::over(wanted)) * GREY;
        assert!((tint.x - linear(wanted).x).abs() < 1e-4);
        assert!((tint.z - linear(wanted).z).abs() < 1e-4);
    }

    #[test]
    fn each_slot_is_made_of_its_matter() {
        let slots = [
            ("Skin", Matter::Skin),
            ("Eyes", Matter::Eye),
            ("Brows", Matter::Hair),
            ("Hair", Matter::Hair),
            ("HairUp", Matter::Hair),
            ("HairCrop", Matter::Hair),
            ("HairSlick", Matter::Hair),
            ("Moustache", Matter::Hair),
            ("Hand.Shirt", Matter::Cotton),
            ("Jacket.Shirt", Matter::Cotton),
            ("Suit.Shirt", Matter::Cotton),
            ("Blouse.Bodice", Matter::Cotton),
            ("Braces", Matter::Cotton),
            ("Stockings", Matter::Cotton),
            ("Hand.Trousers", Matter::Wool),
            ("Jacket.Trousers", Matter::Wool),
            ("Suit.Trousers", Matter::Wool),
            ("Jacket.Coat", Matter::Wool),
            ("Suit.Coat", Matter::Wool),
            ("Waistcoat", Matter::Wool),
            ("Skirt", Matter::Wool),
            ("Cap", Matter::Wool),
            ("Collar", Matter::Linen),
            ("Tie", Matter::Silk),
            ("Ribbon", Matter::Silk),
            ("Hatband", Matter::Silk),
            ("Hat", Matter::Felt),
            ("Bowler", Matter::Felt),
            ("Boots.Leather", Matter::Plain),
            ("Shoes.Leather", Matter::Plain),
            ("Buttons", Matter::Plain),
            ("Anything", Matter::Plain),
        ];
        for (slot, matter) in slots {
            assert_eq!(matter_of(slot), matter, "{slot}");
        }
    }
}
