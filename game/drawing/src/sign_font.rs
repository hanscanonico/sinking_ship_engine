//! Playfair Display glyphs baked into one picture for her door signs; UVs are v up.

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

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Glyph {
    pub uv: Rect,
    /// In ems: left, bottom over the baseline, width, height.
    pub boxed: Rect,
    /// In ems.
    pub advance: f32,
}

#[derive(Clone, Debug)]
pub struct SignFont {
    characters: Vec<char>,
    uvs: Vec<Rect>,
    /// In ems: left, bottom over the baseline, width, height.
    boxes: Vec<Rect>,
    /// In ems.
    advances: Vec<f32>,
    /// A capital's height over the baseline, in ems.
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

    pub fn glyph(&self, letter: char) -> Option<Glyph> {
        let index = self.characters.iter().position(|&c| c == letter)?;
        Some(Glyph {
            uv: self.uvs[index],
            boxed: self.boxes[index],
            advance: self.advances[index],
        })
    }

    /// In ems.
    pub fn width(&self, words: &str) -> f32 {
        words
            .chars()
            .map(|letter| self.glyph(letter).map_or(SPACE, |glyph| glyph.advance))
            .sum()
    }
}
