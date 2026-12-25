//! Each seat's figure, from the seat alone and none of it the sim's; colours rgba in gamma space.

use crate::maths::{gamma, lerp_colour, linear};
use glam::Vec4;

/// The linear grey a tinted part's map is written about (ADR 0003).
pub(crate) const GREY: f32 = 0.5;

pub const SKIN_SLOT: &str = "Skin";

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

pub const HAIR_STYLES: [&str; 4] = ["Hair", "HairCrop", "HairSlick", BALD];

pub const CAPPED: &str = "Capped";

pub const MOUSTACHE: &str = "Moustache";

/// Made on the figures at load, in no file (the client's `trimmings`, ADR 0163).
pub const BEARD: &str = "Beard";
pub const FULL_BEARD: &str = "FullBeard";
/// After a style's name: short hair where it is cut away to go under a cap.
pub const SCALP: &str = "Scalp";
pub const BELT: &str = "Belt";
pub const BUCKLE: &str = "Buckle";
pub const CHAIN: &str = "Chain";
pub const NECKERCHIEF: &str = "Neckerchief";
pub const CHEMISETTE: &str = "Chemisette";
pub const BROOCH: &str = "Brooch";
pub const SPECTACLES: &str = "Spectacles";
/// The slot of what is made of it: a chain, a buckle, a brooch, spectacles' rims.
pub const BRASS: &str = "Brass";

/// Only the film's people wear these (`Costume`, ADR 0369).
pub const GREATCOAT: &str = "Greatcoat";
pub const PEAKED: &str = "Peaked";
pub const KNITTED: &str = "Knitted";
pub const MUFFLER: &str = "Muffler";
pub const LIFEBELT: &str = "Lifebelt";
/// After a garment's name: the same as it lies under a lifebelt, borne by it where that hides it.
pub const BELTED: &str = "Belted";
pub const TEETH: &str = "Teeth";
pub const TONGUE: &str = "Tongue";
/// A woman's hair as 1912 wore it, in her own's place: a style, so it is cut for her hat.
pub const POMPADOUR: &str = "Pompadour";
/// After a style's name, and their slot: its hair laid in locks, on a bare head in its place.
pub const LOCKS: &str = "Locks";
/// Brows in single hairs, over those painted on a face; and a moustache's, in its own's place.
pub const BROW_LOCKS: &str = "BrowLocks";
pub const MOUSTACHE_LOCKS: &str = "MoustacheLocks";
/// Skin seen between the hairs of a brow: what is painted under them as dark as they are is a bar.
const BROW_SKIN: Vec4 = rgb(0.52, 0.36, 0.28);
/// The same as the sea left it, and the figures and styles it is made for (film_hair.py).
const SOAKED_LOCKS: &str = "SoakedLocks";
const SOAKS: [(usize, &str); 2] = [(MAN, SLICK), (SLENDER, POMPADOUR)];
/// The one style that is in locks below a hat as well.
const SLICK: &str = "HairSlick";
const IN_LOCKS: [&str; 2] = [POMPADOUR, SLICK];
const CAPPED_IN_LOCKS: &str = "HairSlickCapped";
const CAPPED_LOCKS: &str = "HairSlickCappedLocks";
/// A greatcoat's buttons, and an officer's badge and the rings round his sleeves.
pub const GILT: &str = "Gilt";
/// A dress bow, in a suit's tie's place; and its shirt with the collar torn off it.
const SUIT_BOW: &str = "SuitBow";
const SUIT_OPEN: &str = "SuitOpen";

/// Of no use to a seat: let go of once no film is to play.
pub fn filmed_only(part: &str) -> bool {
    let costume = [GREATCOAT, PEAKED, KNITTED, MUFFLER, LIFEBELT, TEETH, TONGUE];
    costume.contains(&part)
        || [SUIT_BOW, SUIT_OPEN].contains(&part)
        || part.starts_with(POMPADOUR)
        || part.ends_with(LOCKS)
        || part.ends_with(BELTED)
}

/// Whether a lifebelt goes on over it, as film_wear.py's `WORN_UNDER` has it.
pub fn lies_under_a_belt(part: &str) -> bool {
    let garments = ["Suit", "Jacket", GREATCOAT, BLOUSE];
    let pieces = ["", "Front", "Open", "Tie", "Collar", "Waistcoat"];
    let piece = garments.iter().find_map(|on| part.strip_prefix(on));
    piece.is_some_and(|piece| pieces.contains(&piece))
}

/// Blend shapes on the body, in groups of which a seat takes one or none.
pub const FACES: [&[&str]; 4] = [
    &["JawWide", "JawNarrow"],
    &["NoseLong", "NoseBroad", "NoseSmall"],
    &["CheekBones", "Gaunt", "Jowls"],
    &["ChinOut"],
];

/// Share of the whole target a face goes toward each shape it takes.
pub const FACE_WEIGHT: f32 = 0.6;

/// A figure's face of the film's own, worn whole in the place of those (film_faces.py's `SCULPTS`).
pub const SCULPTED: &str = "Sculpted";

/// Whether a shape is how a face is built, not a way it moves.
pub fn is_built(shape: &str) -> bool {
    shape == SCULPTED || FACES.iter().any(|group| group.contains(&shape))
}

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

/// Linear, times the skin's own colour, by seat round.
const COMPLEXIONS: [Vec4; 16] = [
    rgb(0.96, 0.86, 0.80),
    rgb(1.00, 0.95, 0.92),
    rgb(1.00, 0.88, 0.82),
    rgb(0.46, 0.32, 0.23),
    rgb(1.00, 0.97, 0.95),
    rgb(0.95, 0.80, 0.72),
    rgb(0.90, 0.76, 0.66),
    rgb(0.74, 0.58, 0.46),
    rgb(0.78, 0.63, 0.50),
    rgb(0.88, 0.72, 0.61),
    rgb(1.00, 0.90, 0.85),
    rgb(0.62, 0.46, 0.34),
    rgb(1.00, 0.84, 0.77),
    rgb(0.97, 0.87, 0.81),
    rgb(1.00, 0.93, 0.88),
    rgb(0.25, 0.165, 0.12),
];

const BROWN: Vec4 = rgb(0.115, 0.052, 0.020);
const DARK: Vec4 = rgb(0.045, 0.022, 0.011);
const HAZEL: Vec4 = rgb(0.170, 0.110, 0.042);
const BLUE: Vec4 = rgb(0.100, 0.185, 0.300);
const GREY_IRIS: Vec4 = rgb(0.165, 0.195, 0.215);
const GREEN: Vec4 = rgb(0.110, 0.165, 0.085);

/// Linear, by seat round.
const IRISES: [Vec4; 16] = [
    BROWN, BLUE, GREY_IRIS, DARK, GREEN, BLUE, HAZEL, BROWN, HAZEL, GREY_IRIS, BLUE, DARK, GREEN,
    GREY_IRIS, BLUE, DARK,
];

/// By seat round; a woman's never read.
const BEARDS: [Beard; 16] = [
    Beard::Shadow,
    Beard::Shaven,
    Beard::Shadow,
    Beard::Shadow,
    Beard::Shaven,
    Beard::Full,
    Beard::Stubble,
    Beard::Short,
    Beard::Shaven,
    Beard::Stubble,
    Beard::Short,
    Beard::Shaven,
    Beard::Full,
    Beard::Shadow,
    Beard::Shaven,
    Beard::Stubble,
];

const SPECTACLED: [bool; 16] = [
    false, false, false, false, false, false, false, false, false, false, false, false, true, true,
    false, false,
];

const KERCHIEFS: [Vec4; 4] = [
    rgb(0.48, 0.07, 0.06),
    rgb(0.10, 0.16, 0.34),
    rgb(0.50, 0.36, 0.10),
    rgb(0.46, 0.08, 0.07),
];

/// A lifebelt's canvas: new, worn, yellowed in its locker, grimed.
const CANVASES: [Vec4; 4] = [
    rgb(0.78, 0.75, 0.67),
    rgb(0.69, 0.66, 0.58),
    rgb(0.72, 0.67, 0.55),
    rgb(0.60, 0.58, 0.52),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Beard {
    Shaven,
    /// A shaven jaw by evening.
    Shadow,
    Stubble,
    Short,
    Full,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Figured {
    #[default]
    Plain,
    Pinstripe,
    Stripe,
    Herringbone,
    Check,
    Spots,
}

/// A cloth's figure: metres from one repeat to the next, and how far its yarn is dark or pale.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Woven {
    pub figured: Figured,
    pub repeat: f32,
    /// -1 black, 1 white.
    pub contrast: f32,
}

const fn woven(figured: Figured, repeat: f32, contrast: f32) -> Woven {
    Woven {
        figured,
        repeat,
        contrast,
    }
}

const PLAIN: Woven = woven(Figured::Plain, 0.0, 0.0);

/// What a person of the film's wears over its look, or in the place of some of it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Costume {
    /// In the jacket's place, over its trousers.
    pub greatcoat: bool,
    /// `PEAKED` or `KNITTED`, in the place of its own; none leaves its own.
    pub hat: Option<&'static str>,
    pub muffler: Option<Vec4>,
    pub lifebelt: bool,
    /// No figure woven in any cloth.
    pub plain: bool,
    /// Buttons and badge of gilt, or of horn.
    pub gilt: bool,
    /// A suit's tie a dress bow.
    pub bow: bool,
    /// Bare hair as the sea left it, a man's collar and tie gone, and a lady's lace.
    pub soaked: bool,
    /// The face `SCULPTED` for its figure.
    pub sculpted: bool,
}

const SUITINGS: [Woven; 4] = [
    woven(Figured::Pinstripe, 0.020, 0.32),
    woven(Figured::Herringbone, 0.016, -0.34),
    woven(Figured::Check, 0.065, 0.10),
    woven(Figured::Herringbone, 0.022, 0.14),
];

const SHIRTINGS: [Woven; 4] = [
    woven(Figured::Check, 0.024, 0.34),
    PLAIN,
    woven(Figured::Check, 0.036, -0.42),
    woven(Figured::Stripe, 0.016, 0.38),
];

const BLOUSES: [Woven; 4] = [
    woven(Figured::Pinstripe, 0.016, 0.50),
    woven(Figured::Spots, 0.026, 0.55),
    PLAIN,
    woven(Figured::Stripe, 0.018, 0.22),
];

const SKIRTS: [Woven; 4] = [
    woven(Figured::Check, 0.090, 0.12),
    PLAIN,
    woven(Figured::Herringbone, 0.030, -0.30),
    woven(Figured::Pinstripe, 0.030, 0.16),
];

const VESTINGS: [Woven; 4] = [
    woven(Figured::Check, 0.034, 0.16),
    woven(Figured::Herringbone, 0.014, -0.40),
    woven(Figured::Pinstripe, 0.014, 0.28),
    woven(Figured::Check, 0.022, -0.30),
];

const TIES_WOVEN: [Woven; 4] = [
    woven(Figured::Spots, 0.012, 0.55),
    woven(Figured::Stripe, 0.014, 0.30),
    woven(Figured::Spots, 0.016, 0.40),
    PLAIN,
];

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
    /// Linear, times its skin's own colour.
    pub complexion: Vec4,
    /// 0 to 1: cheeks, nose and ears reddened by the wind.
    pub flush: f32,
    /// Linear.
    pub iris: Vec4,
    pub beard: Beard,
    pub kerchief: Vec4,
    /// None on every seat of the game's.
    pub costume: Option<Costume>,
    spectacled: bool,
    chemisette: bool,
    /// Seat round: which of each cloth's figures it wears.
    round: usize,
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

/// Of a part: a bare dry head's hair, whose line every other of that head's keeps to.
pub fn is_head_in_locks(part: &str) -> bool {
    part.strip_suffix(LOCKS)
        .is_some_and(|style| IN_LOCKS.contains(&style))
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
        "Hair" | "HairUp" | "HairCrop" | "HairSlick" | "Brows" | MOUSTACHE | BEARD | LOCKS => {
            Matter::Hair
        }
        "Coat" | "Trousers" | "Skirt" | "Waistcoat" | "Cap" => Matter::Wool,
        PEAKED | KNITTED | MUFFLER | "PeakedBand" => Matter::Wool,
        "Shirt" | "Bodice" | "Braces" | "Stockings" | NECKERCHIEF => Matter::Cotton,
        "Collar" | CHEMISETTE | LIFEBELT => Matter::Linen,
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
        // A suit's is of one cloth with it.
        let vest = if suit {
            upper
        } else {
            WAISTCOATS[at % WAISTCOATS.len()]
        };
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
            complexion: COMPLEXIONS[round as usize],
            flush: [0.55, 0.25, 0.75, 0.15, 0.35, 0.8, 0.5, 0.45][at],
            iris: IRISES[round as usize],
            beard: if is_woman {
                Beard::Shaven
            } else {
                BEARDS[round as usize]
            },
            kerchief: KERCHIEFS[at % KERCHIEFS.len()],
            costume: None,
            spectacled: SPECTACLED[round as usize],
            chemisette: is_woman && round % 3 != 2,
            round: round as usize,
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

    /// Of each of `FACES`' groups the shape it takes, -1 none.
    pub fn take_features(&mut self, taken: [i32; 4]) {
        [self.jaw, self.nose, self.cheeks, self.chin] = taken;
    }

    pub fn face(&self, shape: &str) -> f32 {
        if shape == SCULPTED {
            let worn = self.costume.is_some_and(|costume| costume.sculpted);
            return f32::from(u8::from(worn));
        }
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

    /// What its costume says of a part; none leaves it to the look.
    fn costumed(&self, part: &str) -> Option<bool> {
        let costume = self.costume?;
        let hat = matches!(part, "Cap" | BOWLER | "Hat");
        // Its shirt is seen between the coat's lapels.
        let coated = matches!(part, "Jacket" | "JacketWaistcoat" | "JacketCuffs");
        let throat = matches!(part, "JacketCollar" | "JacketTie");
        let suited = self.outfit == "Suit";
        let starched = matches!(part, "SuitCollar" | "SuitFront" | "SuitTie" | "JacketTie");
        // One with none of its own keeps its dry hair rather than go bald.
        let sodden = costume.soaked && SOAKS.contains(&(self.figure, self.hair_style));
        match part {
            GREATCOAT => Some(costume.greatcoat),
            PEAKED | KNITTED => Some(costume.hat == Some(part)),
            MUFFLER => Some(costume.muffler.is_some()),
            LIFEBELT => Some(costume.lifebelt),
            TEETH | TONGUE | BROW_LOCKS => Some(true),
            MOUSTACHE_LOCKS => Some(self.moustached),
            MOUSTACHE => Some(false),
            _ if part.strip_suffix(LOCKS) == Some(self.hair_style) => Some(!self.cap && !sodden),
            _ if part.strip_suffix(SOAKED_LOCKS) == Some(self.hair_style) => {
                Some(!self.cap && sodden)
            }
            _ if part == self.hair_style && IN_LOCKS.contains(&part) => Some(false),
            CAPPED_LOCKS => Some(self.cap && self.hair_style == SLICK),
            CAPPED_IN_LOCKS => Some(false),
            _ if hat && costume.hat.is_some() => Some(false),
            _ if coated && costume.greatcoat => Some(false),
            SUIT_BOW => Some(suited && costume.bow && !costume.soaked),
            SUIT_OPEN => Some(suited && costume.soaked),
            _ if starched && costume.soaked => Some(false),
            "SuitTie" if costume.bow => Some(false),
            // Of one under a lifebelt only its edges are seen, that lay on a starched front.
            "SuitWaistcoat" if costume.soaked && costume.lifebelt => Some(false),
            _ if throat && costume.greatcoat && costume.muffler.is_some() => Some(false),
            _ => None,
        }
    }

    /// By the mesh's name less any _LOD1.
    pub fn wears(&self, part: &str) -> bool {
        let belted = self.costume.is_some_and(|costume| costume.lifebelt);
        match part.strip_suffix(BELTED) {
            Some(garment) => belted && self.has_on(garment),
            None => !(belted && lies_under_a_belt(part)) && self.has_on(part),
        }
    }

    fn has_on(&self, part: &str) -> bool {
        if let Some(worn) = self.costumed(part) {
            return worn;
        }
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
            || (self.cap && part.strip_suffix(SCALP) == Some(self.hair_style))
            || (part == "Cap" && self.cap && !self.is_woman && !suit)
            || (part == BOWLER && self.cap && suit)
            || (part == "Hat" && self.cap && self.is_woman)
            || (part == "Braces" && self.braces)
            || (part == SKIRT && self.is_woman)
            || (part == MOUSTACHE && self.moustached)
            || (part == BEARD && self.beard == Beard::Short)
            || (part == FULL_BEARD && self.beard == Beard::Full)
            || ((part == BELT || part == BUCKLE) && self.is_woman)
            || (part == CHAIN && self.waistcoat)
            || (part == NECKERCHIEF && self.outfit == "Hand" && !self.waistcoat)
            || ((part == CHEMISETTE || part == BROOCH) && self.chemisette)
            || (part == SPECTACLES && self.spectacled)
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
            "Brows" if self.costume.is_some() => Self::over(self.hair.lerp(BROW_SKIN, 0.4)),
            "Hair" | "HairUp" | "HairCrop" | "HairSlick" | "Brows" | MOUSTACHE => {
                Self::over(self.hair)
            }
            BEARD | LOCKS => self.hair,
            NECKERCHIEF => self.kerchief,
            CHEMISETTE => rgb(0.86, 0.84, 0.78),
            BELT => rgb(0.13, 0.08, 0.05),
            BRASS => rgb(0.86, 0.70, 0.40),
            "Cap" | "Hat" => Self::over(self.cloth),
            "Ribbon" => {
                // No weave of its own, so drawn plain: the colour itself, not a tint over GREY.
                let ribbon = self.upper * 0.8;
                Vec4::new(ribbon.x, ribbon.y, ribbon.z, 1.0)
            }
            "Stockings" => rgb(0.035, 0.032, 0.032),
            "Waistcoat" => Self::over(self.vest),
            "Bowler" => Self::over(self.cloth),
            // Under a muffler no linen is worn: what is seen in the coat's front is a jersey.
            "Collar"
                if self
                    .costume
                    .is_some_and(|costume| costume.muffler.is_some()) =>
            {
                self.shirt
            }
            // Soaked, linen lets through what is under it.
            "Collar" if self.costume.is_some_and(|costume| costume.soaked) => rgb(0.78, 0.76, 0.72),
            "Collar" => rgb(0.80, 0.79, 0.76),
            "Tie" => self.tie,
            "Hatband" => rgb(0.02, 0.02, 0.02),
            "Buttons" => rgb(0.06, 0.05, 0.04),
            "Braces" => rgb(0.16, 0.11, 0.07),
            PEAKED | KNITTED => Self::over(self.cloth),
            "PeakedBand" => Self::over(rgb(0.05, 0.05, 0.055)),
            "Patent" => rgb(0.025, 0.025, 0.03),
            GILT if self.costume.is_some_and(|costume| costume.gilt) => rgb(0.90, 0.72, 0.38),
            GILT => rgb(0.10, 0.09, 0.09),
            MUFFLER => Self::over(
                self.costume
                    .and_then(|costume| costume.muffler)
                    .unwrap_or(self.kerchief),
            ),
            LIFEBELT => Self::over(CANVASES[(self.round + self.round / 4) % CANVASES.len()]),
            _ => Vec4::ONE,
        }
    }

    /// Its hair is drawn in locks, hair by hair, and stands in skin that shows as much.
    pub fn in_locks(&self) -> bool {
        self.costume.is_some()
            && IN_LOCKS.contains(&self.hair_style)
            && (self.hair_style == SLICK || !self.cap)
    }

    /// How dark a shaven jaw shows, 0 to 1.
    pub fn stubble(&self) -> f32 {
        match self.beard {
            _ if self.is_woman => 0.0,
            Beard::Shaven => 0.1,
            Beard::Shadow => 0.35,
            Beard::Stubble => 0.85,
            Beard::Short | Beard::Full => 0.7,
        }
    }

    pub fn woven(&self, slot: &str) -> Woven {
        let part = match slot.find('.') {
            Some(dot) => &slot[dot + 1..],
            None => slot,
        };
        if self.costume.is_some_and(|costume| costume.plain) {
            return PLAIN;
        }
        let of = |cloths: &[Woven; 4]| cloths[(self.round + self.round / 4) % 4];
        match (Self::set_of(slot), part) {
            ("Suit", "Coat" | "Trousers" | "Waistcoat") => of(&SUITINGS),
            ("Jacket", "Coat") => of(&[SUITINGS[3], PLAIN, SUITINGS[1], SUITINGS[2]]),
            ("Hand", "Shirt") => of(&SHIRTINGS),
            (_, "Bodice") => of(&BLOUSES),
            (_, "Skirt") => of(&SKIRTS),
            (_, "Waistcoat") => of(&VESTINGS),
            (_, "Cap") => of(&[VESTINGS[1], SUITINGS[2], VESTINGS[3], SUITINGS[1]]),
            (_, "Tie") => of(&TIES_WOVEN),
            (NECKERCHIEF, _) => woven(Figured::Spots, 0.024, 0.75),
            _ => PLAIN,
        }
    }

    /// The tint that brings a map written about GREY to a colour.
    pub fn over(wanted: Vec4) -> Vec4 {
        let lin = linear(wanted);
        let tint = gamma(Vec4::new(lin.x / GREY, lin.y / GREY, lin.z / GREY, 1.0));
        Vec4::new(tint.x, tint.y, tint.z, 1.0)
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
    fn a_costume_takes_the_place_of_what_it_covers_and_no_seat_wears_one() {
        let films = [
            GREATCOAT,
            PEAKED,
            KNITTED,
            MUFFLER,
            LIFEBELT,
            TEETH,
            TONGUE,
            BROW_LOCKS,
            MOUSTACHE_LOCKS,
            POMPADOUR,
            "PompadourCapped",
            "PompadourLocks",
            "HairSlickLocks",
            "PompadourSoakedLocks",
            "HairSlickSoakedLocks",
            CAPPED_LOCKS,
        ];
        for seat in 0..ROUND {
            let look = FigureLook::new(seat);
            assert!(films.iter().all(|part| !look.wears(part)), "{seat}");
        }
        assert!(films.iter().all(|part| filmed_only(part)));
        let mut lady = FigureLook::new(WOMAN as i32);
        (lady.hair_style, lady.cap) = (POMPADOUR, true);
        assert!(
            lady.wears("PompadourCapped") && !lady.wears(POMPADOUR) && !lady.wears("HairCapped")
        );
        lady.costume = Some(Costume::default());
        assert!(lady.wears("PompadourCapped") && !lady.wears("PompadourLocks"));
        lady.cap = false;
        assert!(lady.wears("PompadourLocks") && !lady.wears(POMPADOUR));
        assert!(!lady.wears("PompadourSoakedLocks"));
        lady.costume = Some(Costume {
            soaked: true,
            ..Costume::default()
        });
        assert!(!lady.wears("PompadourSoakedLocks") && lady.wears("PompadourLocks"));
        lady.figure = SLENDER;
        assert!(lady.wears("PompadourSoakedLocks") && !lady.wears("PompadourLocks"));
        let mut look = FigureLook::new(0);
        (look.outfit, look.cap) = ("Jacket", true);
        look.costume = Some(Costume {
            greatcoat: true,
            hat: Some(KNITTED),
            muffler: Some(rgb(0.4, 0.1, 0.1)),
            ..Costume::default()
        });
        assert!([GREATCOAT, KNITTED, MUFFLER, TEETH, BROW_LOCKS, "Body"]
            .iter()
            .all(|part| look.wears(part)));
        assert!(look.wears("JacketFront"), "seen between its lapels");
        assert_eq!(look.tint("Collar"), look.shirt, "a jersey");
        assert!(["Jacket", "Cap", "JacketTie", PEAKED, LIFEBELT]
            .iter()
            .all(|part| !look.wears(part)));
        look.costume = look.costume.map(|costume| Costume {
            lifebelt: true,
            ..costume
        });
        assert!([LIFEBELT, "GreatcoatBelted", "JacketFrontBelted", MUFFLER]
            .iter()
            .all(|part| look.wears(part)));
        assert!([GREATCOAT, "JacketFront", "JacketBelted", "SuitBelted"]
            .iter()
            .all(|part| !look.wears(part)));
        for moustached in [false, true] {
            look.moustached = moustached;
            assert!(look.wears(MOUSTACHE_LOCKS) == moustached && !look.wears(MOUSTACHE));
        }
        for style in ["Hair", "HairSlick"] {
            look.hair_style = style;
            let slick = style == "HairSlick";
            assert_eq!(look.wears(CAPPED_LOCKS), slick);
            assert_eq!(look.wears("HairCapped"), !slick);
            assert!(!look.wears(CAPPED_IN_LOCKS) && !look.wears("HairSlickLocks"));
        }
    }

    #[test]
    fn a_suit_is_worn_with_a_bow_at_dinner_and_open_once_the_sea_has_had_it() {
        assert!([SUIT_BOW, SUIT_OPEN].iter().all(|part| filmed_only(part)));
        let mut look = FigureLook::new(0);
        look.outfit = "Suit";
        assert!(look.wears("SuitTie") && !look.wears(SUIT_BOW) && !look.wears(SUIT_OPEN));
        let dressed = Costume {
            bow: true,
            ..Costume::default()
        };
        look.costume = Some(dressed);
        assert!(["SuitCollar", "SuitFront", SUIT_BOW]
            .iter()
            .all(|part| look.wears(part)));
        assert!(!look.wears("SuitTie") && !look.wears(SUIT_OPEN));
        look.costume = Some(Costume {
            soaked: true,
            ..dressed
        });
        assert!(look.wears(SUIT_OPEN) && look.wears("SuitWaistcoat"));
        assert!(["SuitCollar", "SuitFront", "SuitTie", SUIT_BOW]
            .iter()
            .all(|part| !look.wears(part)));
        look.costume = Some(Costume {
            soaked: true,
            lifebelt: true,
            ..dressed
        });
        assert!(look.wears("SuitOpenBelted") && !look.wears(SUIT_OPEN));
        assert!(!look.wears("SuitWaistcoatBelted"));
        look.outfit = "Jacket";
        assert!(!look.wears("SuitOpenBelted") && !look.wears(SUIT_BOW));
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
            ("Beard", Matter::Hair),
            ("Neckerchief", Matter::Cotton),
            ("Chemisette", Matter::Linen),
            ("Belt", Matter::Plain),
            ("Brass", Matter::Plain),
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
