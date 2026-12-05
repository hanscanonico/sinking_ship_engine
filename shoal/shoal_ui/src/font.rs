//! Fonts: TrueType/OpenType faces (variable ones pinned to a weight), their metrics and
//! pair kerning from GPOS (falling back to the old `kern` table).

use std::collections::HashMap;
use std::path::Path;

use ab_glyph::{Font as _, FontVec, GlyphId, VariableFont};

/// A font registered with [`Fonts`]: one face at one weight.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct FontId(pub u16);

#[derive(Debug)]
pub enum FontError {
    Io(std::io::Error),
    Invalid(String),
}

impl std::fmt::Display for FontError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            FontError::Io(e) => write!(f, "font file: {e}"),
            FontError::Invalid(s) => write!(f, "font: {s}"),
        }
    }
}

impl std::error::Error for FontError {}

/// Vertical metrics at a size, in the same unit as the size (logical pixels).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LineMetrics {
    /// Baseline to the top of the tallest glyphs (positive).
    pub ascent: f32,
    /// Baseline to the bottom of the lowest descenders (negative).
    pub descent: f32,
    pub line_gap: f32,
}

impl LineMetrics {
    /// The distance between two baselines at a line height of 1.
    pub fn line_height(&self) -> f32 {
        self.ascent - self.descent + self.line_gap
    }
}

pub(crate) struct Face {
    pub(crate) font: FontVec,
    pub(crate) name: String,
    units_per_em: f32,
    has_gpos_kern: bool,
    kern_cache: HashMap<(u16, u16), f32>,
    advance_cache: HashMap<u16, f32>,
}

impl Face {
    /// Kerning between two glyphs in font units.
    fn kern_units(&mut self, a: GlyphId, b: GlyphId) -> f32 {
        if let Some(&k) = self.kern_cache.get(&(a.0, b.0)) {
            return k;
        }
        let mut k = 0.0;
        if self.has_gpos_kern {
            if let Ok(face) = ttf_parser::Face::parse(self.font.as_slice(), 0) {
                k = gpos_pair_kern(&face, a.0, b.0).unwrap_or(0) as f32;
            }
        }
        if k == 0.0 {
            k = self.font.kern_unscaled(a, b);
        }
        self.kern_cache.insert((a.0, b.0), k);
        k
    }

    fn advance_units(&mut self, g: GlyphId) -> f32 {
        if let Some(&a) = self.advance_cache.get(&g.0) {
            return a;
        }
        let a = self.font.h_advance_unscaled(g);
        self.advance_cache.insert(g.0, a);
        a
    }

    /// The ab_glyph scale that makes the em `size` pixels (ab_glyph scales by ascent - descent).
    pub(crate) fn px_scale(&self, size: f32) -> ab_glyph::PxScale {
        ab_glyph::PxScale::from(size * self.font.height_unscaled() / self.units_per_em)
    }
}

/// Every font the UI can draw with.
#[derive(Default)]
pub struct Fonts {
    pub(crate) faces: Vec<Face>,
}

impl Fonts {
    pub fn new() -> Self {
        Self::default()
    }

    /// Register a font from its bytes. `weight` pins a variable font's `wght` axis
    /// (400 regular, 700 bold); it is ignored by a font without one.
    pub fn add(&mut self, bytes: Vec<u8>, weight: Option<f32>) -> Result<FontId, FontError> {
        let mut font =
            FontVec::try_from_vec(bytes).map_err(|e| FontError::Invalid(e.to_string()))?;
        if let Some(w) = weight {
            font.set_variation(b"wght", w);
        }
        let face = ttf_parser::Face::parse(font.as_slice(), 0)
            .map_err(|e| FontError::Invalid(e.to_string()))?;
        let units_per_em = face.units_per_em() as f32;
        let has_gpos_kern = face
            .tables()
            .gpos
            .map(|t| {
                t.features
                    .find(ttf_parser::Tag::from_bytes(b"kern"))
                    .is_some()
            })
            .unwrap_or(false);
        let name = face
            .names()
            .into_iter()
            .find(|n| n.name_id == ttf_parser::name_id::FULL_NAME && n.is_unicode())
            .and_then(|n| n.to_string())
            .unwrap_or_default();
        self.faces.push(Face {
            font,
            name,
            units_per_em,
            has_gpos_kern,
            kern_cache: HashMap::new(),
            advance_cache: HashMap::new(),
        });
        Ok(FontId(self.faces.len() as u16 - 1))
    }

    /// Register a font file (see [`Fonts::add`]).
    pub fn load(
        &mut self,
        path: impl AsRef<Path>,
        weight: Option<f32>,
    ) -> Result<FontId, FontError> {
        let bytes = std::fs::read(path).map_err(FontError::Io)?;
        if bytes.starts_with(b"version https://git-lfs") {
            return Err(FontError::Invalid(
                "a Git LFS pointer, not a font: run `git lfs pull`".into(),
            ));
        }
        self.add(bytes, weight)
    }

    pub fn len(&self) -> usize {
        self.faces.len()
    }

    pub fn is_empty(&self) -> bool {
        self.faces.is_empty()
    }

    /// The font's full name from its `name` table.
    pub fn name(&self, id: FontId) -> &str {
        &self.faces[id.0 as usize].name
    }

    pub(crate) fn face(&self, id: FontId) -> &Face {
        &self.faces[id.0 as usize]
    }

    pub fn metrics(&self, id: FontId, size: f32) -> LineMetrics {
        let f = self.face(id);
        let k = size / f.units_per_em;
        LineMetrics {
            ascent: f.font.ascent_unscaled() * k,
            descent: f.font.descent_unscaled() * k,
            line_gap: f.font.line_gap_unscaled() * k,
        }
    }

    pub fn glyph(&self, id: FontId, c: char) -> u16 {
        self.face(id).font.glyph_id(c).0
    }

    /// The horizontal advance of a glyph at `size`.
    pub fn advance(&mut self, id: FontId, glyph: u16, size: f32) -> f32 {
        let f = &mut self.faces[id.0 as usize];
        f.advance_units(GlyphId(glyph)) * size / f.units_per_em
    }

    /// The pair kerning between two glyphs at `size` (negative pulls them together).
    pub fn kern(&mut self, id: FontId, a: u16, b: u16, size: f32) -> f32 {
        let f = &mut self.faces[id.0 as usize];
        f.kern_units(GlyphId(a), GlyphId(b)) * size / f.units_per_em
    }
}

/// The x-advance adjustment of the first glyph of a pair, from GPOS `kern` lookups
/// (pair adjustment, formats 1 and 2). Device and variation tables are ignored.
fn gpos_pair_kern(face: &ttf_parser::Face, a: u16, b: u16) -> Option<i16> {
    use ttf_parser::gpos::{PairAdjustment, PositioningSubtable};
    let gpos = face.tables().gpos?;
    let (a, b) = (ttf_parser::GlyphId(a), ttf_parser::GlyphId(b));
    // Every script's `kern` feature usually names the same lookups: apply each once.
    let mut lookups: Vec<u16> = gpos
        .features
        .into_iter()
        .filter(|f| f.tag == ttf_parser::Tag::from_bytes(b"kern"))
        .flat_map(|f| f.lookup_indices)
        .collect();
    lookups.sort_unstable();
    lookups.dedup();
    let mut total: Option<i16> = None;
    for li in lookups {
        let Some(lookup) = gpos.lookups.get(li) else {
            continue;
        };
        for sub in lookup.subtables.into_iter::<PositioningSubtable>() {
            let PositioningSubtable::Pair(pair) = sub else {
                continue;
            };
            let Some(index) = pair.coverage().get(a) else {
                continue;
            };
            let found = match pair {
                PairAdjustment::Format1 { sets, .. } => sets
                    .get(index)
                    .and_then(|set| set.get(b))
                    .map(|(v, _)| v.x_advance),
                PairAdjustment::Format2 {
                    classes, matrix, ..
                } => {
                    let classes = (classes.0.get(a), classes.1.get(b));
                    matrix.get(classes).map(|(v, _)| v.x_advance)
                }
            };
            // The first subtable that holds the pair ends its lookup, even at zero.
            if let Some(v) = found {
                total = Some(total.unwrap_or(0).saturating_add(v));
                break;
            }
        }
    }
    total
}
