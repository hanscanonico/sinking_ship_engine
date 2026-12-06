//! How one seat's figure is drawn, so the seats are people of 1912 and no two the same
//! (Unity's `FigureLook`): who it is — a man of middling build, a heavy man, a slight youth, a
//! broad stoker, or a woman of middling build, a fuller one or a slender one, each a body of
//! its own —; a man, buttoned to the throat whatever his class, as a deckhand or a steerage man
//! in a collarless shirt under a waistcoat or braces and a flat cap, a second-class passenger
//! in a Norfolk jacket over a waistcoat, a starched collar and a tie, or a first-class one in a
//! dark three-piece suit with a stiff wing collar, a black tie and a bowler or none; a woman in
//! a blouse and a long walking skirt, in a hat or with her hair put up; a young, a grown or an
//! old skin; the hair's colour; and the seat's own colour, which the coat, the shirt or the
//! blouse is in. All of it from the seat alone, and nothing of it the sim's: every figure fills
//! the one body the sim has.
//!
//! A part of the clothes the game tints is drawn in its own weave about a grey (GREY): its
//! tint is the colour wanted over that grey. The client gives each material slot of a baked
//! figure (ADR 0003: its tint slots are its materials' names) the colour `tint` says, each part
//! (mesh) only where `wears` says, and each blend shape of its body the weight `face` says.
//!
//! Colours are `Vec4` rgba in Unity's gamma space, as the C# `Color`s are; `linear` and
//! `gamma` convert as Unity's `Color.linear` and `Color.gamma` do.

use glam::Vec4;

/// The linear grey a tinted part's map is written about.
pub const GREY: f32 = 0.5;

pub const SKIN_SLOT: &str = "Skin";

/// The figures, by their files' names (`assets/figures/NAME.glb`), in this order.
pub const FIGURES: [&str; 7] = [
    "person", "woman", "stout", "slight", "broad", "fuller", "slender",
];

/// How many seats there are before a look comes round again: as many as a ship has at most.
pub const ROUND: i32 = 16;

pub const MAN: usize = 0;
pub const WOMAN: usize = 1;
pub const STOUT: usize = 2;
pub const SLIGHT: usize = 3;
pub const BROAD: usize = 4;
pub const FULLER: usize = 5;
pub const SLENDER: usize = 6;

/// What a thinned mesh's name ends on (`SeatFigure.Far`): PART_LOD1 is PART with fewer faces.
pub const FAR: &str = "_LOD1";

/// Whether a figure of FIGURES is a woman's: the woman, the fuller or the slender one.
pub fn woman_of(figure: usize) -> bool {
    figure == WOMAN || figure == FULLER || figure == SLENDER
}

/// The sets of clothes a man may wear, by their mesh's name in his file.
pub const OUTFITS: [&str; 3] = ["Hand", "Jacket", "Suit"];

/// What each of a man's outfits is buttoned up with, each a mesh named for its outfit and the
/// piece (HandFront, SuitCollar).
pub const PIECES: [&str; 6] = ["Front", "Band", "Collar", "Tie", "Waistcoat", "Cuffs"];

/// What a first-class man wears where another wears a flat cap.
pub const BOWLER: &str = "Bowler";

/// The hand's shirt and trousers again with the shirt cut away where a waistcoat covers it.
pub const VESTED: &str = "Vested";

/// A woman's: her blouse, and the long skirt made for it.
pub const BLOUSE: &str = "Blouse";
pub const SKIRT: &str = "Skirt";

/// A bald man's head of hair: no mesh at all, under a cap or not.
pub const BALD: &str = "Bald";

/// A man's heads of hair, each a mesh of his file (and the same again cut under a cap, CAPPED).
pub const HAIR_STYLES: [&str; 4] = ["Hair", "HairCrop", "HairSlick", BALD];

/// What hair under a cap is cut to: the same hair less what the cap covers.
pub const CAPPED: &str = "Capped";

/// A man's moustache: hair cards over his upper lip, a mesh of his file.
pub const MOUSTACHE: &str = "Moustache";

/// The faces a figure may take, each a blend shape (morph) on its body, in groups of which a
/// seat takes one or none: its jaw, its nose, its cheeks, and a chin out or not.
pub const FACES: [&[&str]; 4] = [
    &["JawWide", "JawNarrow"],
    &["NoseLong", "NoseBroad", "NoseSmall"],
    &["CheekBones", "Gaunt", "Jowls"],
    &["ChinOut"],
];

/// How far a seat's face goes toward each shape it takes, of the whole target's.
pub const FACE_WEIGHT: f32 = 0.6;

/// Each seat's head of hair (HAIR_STYLES), by seat, a man's.
const HEADS: [usize; 16] = [2, 0, 1, 0, 0, 3, 1, 2, 0, 3, 2, 0, 3, 0, 0, 1];

/// Which men wear a moustache, by seat as HEADS.
const WHISKERED: [bool; 16] = [
    true, false, true, false, false, true, true, false, true, true, true, false, true, true, false,
    false,
];

const fn rgb(r: f32, g: f32, b: f32) -> Vec4 {
    Vec4::new(r, g, b, 1.0)
}

/// The seats' colours, each a dye of the time.
pub const COLOURS: [Vec4; 8] = [
    rgb(0.55, 0.16, 0.12),
    rgb(0.13, 0.25, 0.45),
    rgb(0.62, 0.50, 0.18),
    rgb(0.18, 0.38, 0.22),
    rgb(0.42, 0.22, 0.45),
    rgb(0.70, 0.42, 0.20),
    rgb(0.25, 0.45, 0.50),
    rgb(0.50, 0.50, 0.48),
];

/// Who each of sixteen seats is, in FIGURES' order.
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

/// A shirt under a jacket: bleached cotton, unbleached, a blue-grey flannel, a twill's grey.
const SHIRTS: [Vec4; 4] = [
    rgb(0.80, 0.79, 0.75),
    rgb(0.74, 0.69, 0.58),
    rgb(0.52, 0.56, 0.60),
    rgb(0.62, 0.61, 0.58),
];

/// A woman's hat: black felt, a brown, a navy, a dove grey.
const FELTS: [Vec4; 4] = [
    rgb(0.06, 0.055, 0.05),
    rgb(0.22, 0.15, 0.10),
    rgb(0.10, 0.12, 0.20),
    rgb(0.40, 0.39, 0.37),
];

/// A working man's waistcoat: a brown, a charcoal, a navy, a moleskin.
const WAISTCOATS: [Vec4; 4] = [
    rgb(0.22, 0.15, 0.10),
    rgb(0.20, 0.20, 0.21),
    rgb(0.11, 0.13, 0.22),
    rgb(0.30, 0.26, 0.20),
];

/// A second-class man's tie: a maroon, a navy, a black, a bottle green.
const TIES: [Vec4; 4] = [
    rgb(0.20, 0.05, 0.06),
    rgb(0.06, 0.08, 0.18),
    rgb(0.03, 0.03, 0.03),
    rgb(0.05, 0.13, 0.08),
];

const SKINS: [i32; 8] = [1, 2, 0, 0, 1, 2, 1, 0];
const CAPS: [bool; 8] = [true, true, false, false, false, true, true, true];

/// Which of the hands wear a waistcoat over the shirt; the others braces.
const VESTS: [bool; 8] = [true, false, false, false, false, false, true, false];

/// How tall each stands, as a share of the sim's body (1.70 m to the crown).
const HEIGHTS: [f32; 8] = [1.0, 0.975, 0.99, 0.965, 1.0, 0.98, 0.97, 0.99];
const WOMENS: [f32; 8] = [0.94, 0.93, 0.955, 0.945, 0.935, 0.95, 0.94, 0.93];

/// How one seat's figure is drawn.
#[derive(Clone, Debug, PartialEq)]
pub struct FigureLook {
    /// Which of FIGURES it is, and whether that is a woman.
    pub figure: usize,
    pub is_woman: bool,

    /// The mesh of its clothes, and of what is on its feet.
    pub outfit: &'static str,
    pub feet: &'static str,

    /// Whether a man wears a flat cap or a bowler, or a woman a hat.
    pub cap: bool,
    pub braces: bool,

    /// Whether a hand wears a waistcoat over his shirt (in place of braces showing).
    pub waistcoat: bool,

    /// Which skin of the kit's: 0 young, 1 grown, 2 old a man's, and 3 to 5 a woman's the same.
    pub skin: i32,
    pub hair: Vec4,

    /// The seat's colour as its coat, its shirt or her blouse has it, its trousers' or her
    /// skirt's, its boots' and its cap's or her hat's.
    pub upper: Vec4,
    pub lower: Vec4,
    pub shirt: Vec4,
    pub leather: Vec4,
    pub cloth: Vec4,

    /// A hand's waistcoat's wool, and a man's tie's silk.
    pub vest: Vec4,
    pub tie: Vec4,

    /// How tall it stands, as a share of the sim's body: nobody is taller than that.
    pub height: f32,

    /// Its head of hair, of HAIR_STYLES (a woman's is always her hair put up, "Hair").
    pub hair_style: &'static str,

    /// Whether a man wears a moustache.
    pub moustached: bool,

    /// Which shape of each group of FACES its face takes: its index there, or -1 for none.
    jaw: i32,
    nose: i32,
    cheeks: i32,
    chin: i32,
}

/// What a material slot of a figure is made of, for how it is lit (ADR 0039): skin, hair, an
/// eye, a cloth's weave, or plain (leather, horn, anything else, lit as the standard).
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

/// What a material slot is made of, by its name as `FigureLook::tint` reads it (the word after
/// the dot): the same on every figure and every seat.
pub fn matter_of(slot: &str) -> Matter {
    let part = match slot.find('.') {
        Some(dot) => &slot[dot + 1..],
        None => slot,
    };
    match part {
        SKIN_SLOT => Matter::Skin,
        "Eyes" => Matter::Eye,
        "Hair" | "HairUp" | "HairCrop" | "HairSlick" | "Brows" | MOUSTACHE => Matter::Hair,
        // A coat, a jacket's or a suit's, a hand's trousers, a waistcoat, a walking skirt and a
        // flat cap of tweed: woollen cloth.
        "Coat" | "Trousers" | "Skirt" | "Waistcoat" | "Cap" => Matter::Wool,
        // Shirts and a blouse's bodice, the braces' webbing, lisle stockings.
        "Shirt" | "Bodice" | "Braces" | "Stockings" => Matter::Cotton,
        "Collar" => Matter::Linen,
        "Tie" | "Ribbon" | "Hatband" => Matter::Silk,
        "Hat" | BOWLER => Matter::Felt,
        _ => Matter::Plain,
    }
}

/// Unity's `Color.grayscale`.
pub fn grayscale(colour: Vec4) -> f32 {
    (0.299 * colour.x) + (0.587 * colour.y) + (0.114 * colour.z)
}

/// Unity's `Mathf.GammaToLinearSpace`: the sRGB curve.
pub fn gamma_to_linear(value: f32) -> f32 {
    if value <= 0.04045 {
        value / 12.92
    } else if value < 1.0 {
        ((value + 0.055) / 1.055).powf(2.4)
    } else {
        value.powf(2.2)
    }
}

/// Unity's `Mathf.LinearToGammaSpace`.
pub fn linear_to_gamma(value: f32) -> f32 {
    if value <= 0.0 {
        0.0
    } else if value <= 0.003_130_8 {
        12.92 * value
    } else if value < 1.0 {
        (1.055 * value.powf(1.0 / 2.4)) - 0.055
    } else {
        value.powf(1.0 / 2.2)
    }
}

/// Unity's `Color.linear`: rgb from gamma to linear, alpha kept.
pub fn linear(colour: Vec4) -> Vec4 {
    Vec4::new(
        gamma_to_linear(colour.x),
        gamma_to_linear(colour.y),
        gamma_to_linear(colour.z),
        colour.w,
    )
}

/// Unity's `Color.gamma`.
pub fn gamma(colour: Vec4) -> Vec4 {
    Vec4::new(
        linear_to_gamma(colour.x),
        linear_to_gamma(colour.y),
        linear_to_gamma(colour.z),
        colour.w,
    )
}

/// Unity's `Color.Lerp`: the share clamped, every channel.
pub fn lerp_colour(from: Vec4, to: Vec4, share: f32) -> Vec4 {
    from.lerp(to, share.clamp(0.0, 1.0))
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
        // A suit is that as a dark cloth has it, and of one piece.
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

        // A face of its own from the seat alone, as its clothes are: a jaw, a nose, cheeks and
        // a chin, each in turn.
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

    /// The mesh of its outfit a figure is drawn in: its outfit, or a hand's in a waistcoat cut
    /// for it.
    pub fn dressed(&self) -> String {
        if self.waistcoat {
            format!("{}{}", self.outfit, VESTED)
        } else {
            self.outfit.to_owned()
        }
    }

    /// How far its face goes toward a blend shape of FACES, 0 to 1: none for one it does not
    /// take.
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

    /// Whether a mesh of its figure's file, by its name less any _LOD1, is worn by it.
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

    /// Whether a mesh is one of the pieces its outfit is buttoned up with (PIECES): a hand's
    /// waistcoat only on a hand who wears one.
    pub fn is_piece(&self, part: &str) -> bool {
        if self.is_woman || !part.starts_with(self.outfit) || part.len() == self.outfit.len() {
            return false;
        }

        let piece = &part[self.outfit.len()..];
        PIECES.contains(&piece) && (piece != "Waistcoat" || self.outfit != "Hand" || self.waistcoat)
    }

    /// Whether a mesh of its figure is drawn on its own arms before its eyes (FirstPersonArms):
    /// its body, its outfit and the cuffs at its sleeves; nothing at its neck or on its chest.
    pub fn on_arms(&self, part: &str) -> bool {
        part == "Body"
            || part == self.dressed()
            || (part == format!("{}Cuffs", self.outfit) && self.is_piece(part))
    }

    /// The first word of a material slot's name: the set whose material it is drawn in.
    pub fn set_of(slot: &str) -> &str {
        match slot.find('.') {
            Some(dot) => &slot[..dot],
            None => slot,
        }
    }

    /// What a material slot of the person's is tinted with on this figure (its base colour's
    /// factor): white for a slot drawn in its own colours.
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
                // A plain silk with no weave of its own: the colour itself, a shade under the seat's.
                let ribbon = self.upper * 0.8;
                Vec4::new(ribbon.x, ribbon.y, ribbon.z, 1.0)
            }
            // Black lisle, drawn plain: the colour itself.
            "Stockings" => rgb(0.035, 0.032, 0.032),
            "Waistcoat" => Self::over(self.vest),
            "Bowler" => Self::over(self.cloth),
            // Starched linen, drawn plain: the colour itself, a white a little off.
            "Collar" => rgb(0.80, 0.79, 0.76),
            "Tie" => self.tie,
            "Hatband" => rgb(0.02, 0.02, 0.02),
            // Horn and bone, drawn plain.
            "Buttons" => rgb(0.06, 0.05, 0.04),
            "Braces" => rgb(0.16, 0.11, 0.07),
            _ => Vec4::ONE,
        }
    }

    /// The tint that brings a map written about the grey to a colour.
    pub fn over(wanted: Vec4) -> Vec4 {
        let lin = linear(wanted);
        let tint = gamma(Vec4::new(lin.x / GREY, lin.y / GREY, lin.z / GREY, 1.0));
        Vec4::new(tint.x, tint.y, tint.z, 1.0)
    }

    /// The parts of a figure's file it wears, of its meshes' names: each PART kept when
    /// `wears` says, near (PART) and far (PART_LOD1, where it has one) alike.
    pub fn worn<'a>(&self, meshes: impl IntoIterator<Item = &'a str>) -> Vec<&'a str> {
        meshes
            .into_iter()
            .filter(|mesh| self.wears(mesh.strip_suffix(FAR).unwrap_or(mesh)))
            .collect()
    }

    /// Every blend shape of its body with the weight its face takes it at, 0 to 1 (Unity set
    /// it times a hundred): one per shape of FACES.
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

    /// Every slot of the figures' files (`assets/figures/*.glb`, their materials' names) made
    /// of what it is: the skin, the eyes, every head of hair, brows and moustache, and every
    /// piece of clothing a weave; only leather and horn plain.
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
