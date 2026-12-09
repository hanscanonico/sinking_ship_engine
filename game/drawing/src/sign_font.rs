//! The letters her door signs are lettered in (Unity's `SignFont`): each glyph of Playfair
//! Display that a room's name may need, in English, French or Spanish, baked once into one
//! picture (the Letters finish's map), with where each is in it and how it stands on its line.
//! A sign's words are laid out from it as so many little quads (Lettering), gathered with her
//! fittings, so the Titanic's two thousand signs cost a few meshes and one material.
//!
//! Unity's was a `ScriptableObject` that its scene authoring filled; here a plain struct the
//! client fills from the baked picture's table (`fill`). Its UVs are as the picture was baked,
//! v up from the picture's foot; `lettering` flips them for wgpu, whose v runs down.

/// A rectangle as Unity's `Rect`: its least corner and its size.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

impl Rect {
    pub const fn new(x: f32, y: f32, width: f32, height: f32) -> Rect {
        Rect {
            x,
            y,
            width,
            height,
        }
    }

    pub(crate) fn x_max(&self) -> f32 {
        self.x + self.width
    }

    pub(crate) fn y_max(&self) -> f32 {
        self.y + self.height
    }
}

/// A glyph as SignFont holds it: its place in the picture, its box on its line in ems (left,
/// bottom over the baseline, width, height), and how far it moves the pen, in ems.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Glyph {
    pub uv: Rect,
    pub boxed: Rect,
    pub advance: f32,
}

#[derive(Clone, Debug)]
pub struct SignFont {
    /// The characters baked, a glyph each in the order of the arrays.
    characters: Vec<char>,
    /// Each glyph's place in the picture, in its UV.
    uvs: Vec<Rect>,
    /// Each glyph's box on its line, in ems: left, bottom over the baseline, width, height.
    boxes: Vec<Rect>,
    /// How far each glyph moves the pen along the line, in ems.
    advances: Vec<f32>,
    /// How high a capital stands over the baseline, in ems.
    capital: f32,
}

impl Default for SignFont {
    fn default() -> Self {
        SignFont {
            characters: Vec::new(),
            uvs: Vec::new(),
            boxes: Vec::new(),
            advances: Vec::new(),
            capital: 0.7,
        }
    }
}

/// The advance of a character that is not baked, in ems.
pub(crate) const SPACE: f32 = 0.25;

impl SignFont {
    pub fn capital(&self) -> f32 {
        self.capital
    }

    pub fn is_empty(&self) -> bool {
        self.characters.is_empty()
    }

    pub fn fill(
        &mut self,
        baked: &str,
        places: Vec<Rect>,
        glyphs: Vec<Rect>,
        moves: Vec<f32>,
        capital_height: f32,
    ) {
        self.characters = baked.chars().collect();
        self.uvs = places;
        self.boxes = glyphs;
        self.advances = moves;
        self.capital = capital_height;
    }

    /// A glyph's place in the picture, its box on the line and its advance, in ems; None for
    /// one not baked.
    pub fn glyph(&self, letter: char) -> Option<Glyph> {
        let index = self.characters.iter().position(|&c| c == letter)?;
        Some(Glyph {
            uv: self.uvs[index],
            boxed: self.boxes[index],
            advance: self.advances[index],
        })
    }

    /// How long a line of words is, in ems: a character not baked counts as a space.
    pub fn width(&self, words: &str) -> f32 {
        words
            .chars()
            .map(|letter| self.glyph(letter).map_or(SPACE, |glyph| glyph.advance))
            .sum()
    }
}
