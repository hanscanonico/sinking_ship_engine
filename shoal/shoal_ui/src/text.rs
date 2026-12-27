//! Text layout in logical pixels, no GPU: kerning, greedy wrapping, alignment.

use crate::font::{FontId, Fonts};
use crate::geom::Color;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Align {
    #[default]
    Left,
    Center,
    Right,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum VAlign {
    #[default]
    Top,
    Middle,
    Bottom,
}

/// A soft drop shadow, as CSS's `text-shadow: x y blur color`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TextShadow {
    pub offset: [f32; 2],
    pub blur: f32,
    pub color: Color,
}

/// Drawn under the glyphs.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TextOutline {
    pub width: f32,
    pub color: Color,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TextStyle {
    pub font: FontId,
    /// The em size, as CSS `font-size`.
    pub size: f32,
    pub color: Color,
    pub align: Align,
    /// Multiplies the font's natural line height.
    pub line_height: f32,
    /// As CSS `letter-spacing`.
    pub letter_spacing: f32,
    /// Every digit the widest digit's advance, so numbers do not jitter as they change.
    pub tabular_digits: bool,
    pub shadow: Option<TextShadow>,
    pub outline: Option<TextOutline>,
}

impl TextStyle {
    pub fn new(font: FontId, size: f32, color: Color) -> Self {
        Self {
            font,
            size,
            color,
            align: Align::Left,
            line_height: 1.0,
            letter_spacing: 0.0,
            tabular_digits: false,
            shadow: None,
            outline: None,
        }
    }

    pub fn align(mut self, a: Align) -> Self {
        self.align = a;
        self
    }

    pub fn color(mut self, c: Color) -> Self {
        self.color = c;
        self
    }

    pub fn size(mut self, s: f32) -> Self {
        self.size = s;
        self
    }

    pub fn font(mut self, f: FontId) -> Self {
        self.font = f;
        self
    }

    pub fn shadow(mut self, x: f32, y: f32, blur: f32, color: Color) -> Self {
        self.shadow = Some(TextShadow {
            offset: [x, y],
            blur,
            color,
        });
        self
    }

    pub fn outline(mut self, width: f32, color: Color) -> Self {
        self.outline = Some(TextOutline { width, color });
        self
    }

    pub fn tabular(mut self) -> Self {
        self.tabular_digits = true;
        self
    }

    pub fn letter_spacing(mut self, s: f32) -> Self {
        self.letter_spacing = s;
        self
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LaidGlyph {
    pub ch: char,
    pub glyph: u16,
    /// Pen x from the layout's left edge.
    pub x: f32,
    /// From the layout's top edge.
    pub baseline: f32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct TextLine {
    /// Into [`TextLayout::glyphs`].
    pub start: usize,
    pub end: usize,
    /// After alignment.
    pub x: f32,
    /// Without trailing spaces.
    pub width: f32,
    pub baseline: f32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct TextLayout {
    pub glyphs: Vec<LaidGlyph>,
    pub lines: Vec<TextLine>,
    pub width: f32,
    pub height: f32,
    /// Aligned in: the wrap width when given, else `width`.
    pub box_width: f32,
    pub line_height: f32,
}

impl TextLayout {
    pub fn size(&self) -> glam::Vec2 {
        glam::Vec2::new(self.width, self.height)
    }

    /// For tests and debugging.
    pub fn line_strings(&self) -> Vec<String> {
        self.lines
            .iter()
            .map(|l| self.glyphs[l.start..l.end].iter().map(|g| g.ch).collect())
            .collect()
    }
}

struct Item {
    ch: char,
    glyph: u16,
    advance: f32,
    /// Tabular digits are centred in their advance.
    shift: f32,
    kern_before: f32,
}

fn breaks_after(c: char) -> bool {
    c == ' ' || c == '\t' || c == '-' || c == '\u{2014}' || c == '/'
}

fn shaped(fonts: &mut Fonts, text: &str, style: &TextStyle) -> Vec<Item> {
    let font = style.font;
    let size = style.size;
    let tab_advance = if style.tabular_digits {
        ('0'..='9')
            .map(|c| {
                let g = fonts.glyph(font, c);
                fonts.advance(font, g, size)
            })
            .fold(0.0, f32::max)
    } else {
        0.0
    };

    let mut items: Vec<Item> = Vec::with_capacity(text.len());
    let mut prev: Option<u16> = None;
    for ch in text.chars() {
        if ch == '\n' || ch == '\r' {
            items.push(Item {
                ch: '\n',
                glyph: 0,
                advance: 0.0,
                shift: 0.0,
                kern_before: 0.0,
            });
            prev = None;
            continue;
        }
        let ch = if ch == '\t' { ' ' } else { ch };
        let glyph = fonts.glyph(font, ch);
        let mut advance = fonts.advance(font, glyph, size);
        let mut shift = 0.0;
        if style.tabular_digits && ch.is_ascii_digit() {
            shift = (tab_advance - advance) * 0.5;
            advance = tab_advance;
        }
        let kern_before = match prev {
            Some(p) if !(style.tabular_digits && ch.is_ascii_digit()) => {
                fonts.kern(font, p, glyph, size)
            }
            _ => 0.0,
        };
        items.push(Item {
            ch,
            glyph,
            advance,
            shift,
            kern_before,
        });
        prev = Some(glyph);
    }
    items
}

/// Each line's items, greedily filled to `max_width`.
fn wrapped(items: &[Item], spacing: f32, max_width: Option<f32>) -> Vec<(usize, usize)> {
    let mut ranges: Vec<(usize, usize)> = Vec::new();
    let mut start = 0usize;
    let mut x = 0.0f32;
    let mut last_break: Option<usize> = None;
    let width_of = |s: usize, e: usize| -> f32 {
        let mut x = 0.0;
        for (k, it) in items[s..e].iter().enumerate() {
            if k > 0 {
                x += it.kern_before;
            }
            x += it.advance + spacing;
        }
        x
    };
    let mut i = 0usize;
    while i < items.len() {
        let it = &items[i];
        if it.ch == '\n' {
            ranges.push((start, i));
            start = i + 1;
            x = 0.0;
            last_break = None;
            i += 1;
            continue;
        }
        let kern = if i > start { it.kern_before } else { 0.0 };
        let is_space = it.ch == ' ';
        if let Some(max) = max_width {
            if !is_space && i > start && x + kern + it.advance > max + 0.01 {
                let at = match last_break {
                    Some(b) if b > start && b <= i => b,
                    _ => i,
                };
                ranges.push((start, at));
                start = at;
                // A soft break swallows the spaces it broke at.
                while start < items.len() && items[start].ch == ' ' {
                    start += 1;
                }
                last_break = None;
                x = width_of(start, i.max(start));
                if start > i {
                    i = start;
                    continue;
                }
            }
        }
        let kern = if i > start { it.kern_before } else { 0.0 };
        x += kern + it.advance + spacing;
        if breaks_after(it.ch) {
            last_break = Some(i + 1);
        }
        i += 1;
    }
    ranges.push((start, items.len()));
    ranges
}

pub fn layout(
    fonts: &mut Fonts,
    text: &str,
    style: &TextStyle,
    max_width: Option<f32>,
) -> TextLayout {
    let metrics = fonts.metrics(style.font, style.size);
    let line_h = metrics.line_height() * style.line_height;
    let spacing = style.letter_spacing;
    let items = shaped(fonts, text, style);
    let ranges = wrapped(&items, spacing, max_width);

    let mut glyphs = Vec::with_capacity(items.len());
    let mut lines = Vec::with_capacity(ranges.len());
    let half_leading = (line_h - (metrics.ascent - metrics.descent)) * 0.5;
    let mut widest = 0.0f32;
    for (n, &(s, e)) in ranges.iter().enumerate() {
        let baseline = n as f32 * line_h + half_leading + metrics.ascent;
        let line_start = glyphs.len();
        let mut x = 0.0f32;
        let mut ink_end = 0.0f32;
        for (k, it) in items[s..e].iter().enumerate() {
            if it.ch == '\n' {
                continue;
            }
            if k > 0 {
                x += it.kern_before;
            }
            glyphs.push(LaidGlyph {
                ch: it.ch,
                glyph: it.glyph,
                x: x + it.shift,
                baseline,
            });
            x += it.advance;
            if it.ch != ' ' {
                ink_end = x;
            }
            x += spacing;
        }
        widest = widest.max(ink_end);
        lines.push(TextLine {
            start: line_start,
            end: glyphs.len(),
            x: 0.0,
            width: ink_end,
            baseline,
        });
    }

    let box_width = max_width.unwrap_or(widest);
    for line in &mut lines {
        let dx = match style.align {
            Align::Left => 0.0,
            Align::Center => (box_width - line.width) * 0.5,
            Align::Right => box_width - line.width,
        };
        line.x = dx;
        for g in &mut glyphs[line.start..line.end] {
            g.x += dx;
        }
    }

    TextLayout {
        glyphs,
        height: lines.len() as f32 * line_h,
        lines,
        width: widest,
        box_width,
        line_height: line_h,
    }
}
