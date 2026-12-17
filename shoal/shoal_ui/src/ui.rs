//! [`UiContext`] lives between frames; [`Ui`] is one frame's drawing, in logical pixels.

use glam::Vec2;

use crate::draw::{DrawList, ImageId, Painter, TurnedBox};
use crate::font::Fonts;
use crate::geom::{Color, Rect};
use crate::glyphs::{Effect, GlyphCache, GlyphKey, SUBPIXEL_STEPS};
use crate::text::{self, TextLayout, TextStyle, VAlign};
use crate::widgets::{Input, WidgetMemory};

/// Doubles up to ATLAS_MAX_SIZE before it evicts.
pub const ATLAS_SIZE: u32 = 1024;
pub const ATLAS_MAX_SIZE: u32 = 4096;

/// A nine-sliced picture: `border` of its pixels in from each side, `scale` logical ones to each.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Slice {
    pub image: ImageId,
    pub size: [u32; 2],
    pub border: f32,
    pub scale: f32,
}

/// A box's face and its moulding, both grey, tinted by the fill and the border.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Skin {
    pub body: Slice,
    pub rim: Slice,
}

pub struct UiContext {
    pub fonts: Fonts,
    pub(crate) glyphs: GlyphCache,
    pub(crate) mem: WidgetMemory,
}

impl UiContext {
    pub fn new(fonts: Fonts) -> Self {
        Self::with_atlas(fonts, ATLAS_SIZE, ATLAS_MAX_SIZE)
    }

    pub fn with_atlas(fonts: Fonts, size: u32, max_size: u32) -> Self {
        Self {
            fonts,
            glyphs: GlyphCache::new(size, max_size),
            mem: WidgetMemory::default(),
        }
    }

    /// `size` in physical pixels, `scale` physical pixels per logical one.
    pub fn begin(&mut self, size: [u32; 2], scale: f32, input: Input) -> Ui<'_> {
        self.glyphs.atlas.next_frame();
        let (pressed, released) = self.mem.begin(&input);
        let scale = if scale > 0.0 { scale } else { 1.0 };
        Ui {
            ctx: self,
            painter: Painter::new(size),
            scale,
            size: Vec2::new(size[0] as f32, size[1] as f32) / scale,
            input,
            pressed,
            released,
            clip_stack: Vec::new(),
        }
    }

    pub fn layout(&mut self, text: &str, style: &TextStyle, max_width: Option<f32>) -> TextLayout {
        text::layout(&mut self.fonts, text, style, max_width)
    }

    pub fn measure(&mut self, text: &str, style: &TextStyle, max_width: Option<f32>) -> Vec2 {
        self.layout(text, style, max_width).size()
    }

    /// Rasterizations: each size, sub-pixel offset and effect counts.
    pub fn cached_glyphs(&self) -> usize {
        self.glyphs.count()
    }

    pub fn atlas(&self) -> &crate::atlas::Atlas<GlyphKey> {
        &self.glyphs.atlas
    }

    pub(crate) fn atlas_mut(&mut self) -> &mut crate::atlas::Atlas<GlyphKey> {
        &mut self.glyphs.atlas
    }

    /// A text's widget spans it end to end: a long line merely under a button is not the button's.
    pub fn labels(&self) -> Vec<Label> {
        // Text a pixel or two wider than its button, from the glyphs' side bearings, is its.
        const SLACK: f32 = 2.0;
        self.mem
            .prev_texts
            .iter()
            .filter(|(text, _)| !text.trim().is_empty())
            .map(|(text, rect)| {
                let y = rect.y + rect.h * 0.5;
                let left = Vec2::new(rect.x + SLACK.min(rect.w * 0.5), y);
                let right = Vec2::new(rect.x + rect.w - SLACK.min(rect.w * 0.5), y);
                let hit = self
                    .mem
                    .prev_hits
                    .iter()
                    .filter(|r| r.contains(left) && r.contains(right))
                    .min_by(|a, b| (a.w * a.h).total_cmp(&(b.w * b.h)));
                Label {
                    text: text.trim().to_string(),
                    rect: hit.copied().unwrap_or(*rect),
                    pressable: hit.is_some(),
                }
            })
            .collect()
    }

    pub fn focused(&self) -> Option<crate::widgets::Id> {
        self.mem.focused
    }

    /// In the frame last built.
    pub fn hovered(&self) -> Option<crate::widgets::Id> {
        self.mem.hovered
    }

    pub fn set_focus(&mut self, id: Option<crate::widgets::Id>) {
        self.mem.focused = id;
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Label {
    pub text: String,
    pub rect: Rect,
    pub pressable: bool,
}

pub struct Ui<'a> {
    pub(crate) ctx: &'a mut UiContext,
    pub(crate) painter: Painter,
    pub(crate) scale: f32,
    size: Vec2,
    pub(crate) input: Input,
    pub(crate) pressed: bool,
    pub(crate) released: bool,
    clip_stack: Vec<[f32; 4]>,
}

impl<'a> Ui<'a> {
    pub fn screen(&self) -> Rect {
        Rect::new(0.0, 0.0, self.size.x, self.size.y)
    }

    pub fn scale(&self) -> f32 {
        self.scale
    }

    pub fn input(&self) -> &Input {
        &self.input
    }

    pub fn layer<R>(&mut self, z: i32, f: impl FnOnce(&mut Self) -> R) -> R {
        let old = self.painter.layer();
        self.painter.set_layer(z);
        let r = f(self);
        self.painter.set_layer(old);
        r
    }

    /// Within the current clip.
    pub fn push_clip(&mut self, rect: Rect) {
        let s = self.scale;
        let c = self.painter.clip;
        self.clip_stack.push(c);
        self.painter.clip = [
            (rect.x * s).round().max(c[0]),
            (rect.y * s).round().max(c[1]),
            (rect.right() * s).round().min(c[2]),
            (rect.bottom() * s).round().min(c[3]),
        ];
    }

    pub fn pop_clip(&mut self) {
        if let Some(c) = self.clip_stack.pop() {
            self.painter.clip = c;
        }
    }

    pub fn clip<R>(&mut self, rect: Rect, f: impl FnOnce(&mut Self) -> R) -> R {
        self.push_clip(rect);
        let r = f(self);
        self.pop_clip();
        r
    }

    pub fn clip_rect(&self) -> Rect {
        let c = self.painter.clip;
        let s = self.scale;
        Rect::new(c[0] / s, c[1] / s, (c[2] - c[0]) / s, (c[3] - c[1]) / s)
    }

    pub fn rect(&mut self, rect: Rect, color: Color, radius: f32) {
        let s = self.scale;
        self.painter.shape(
            TurnedBox {
                center: rect.center() * s,
                axis: Vec2::X,
                half: rect.size() * 0.5 * s,
            },
            radius * s,
            0.0,
            color,
            None,
        );
    }

    /// Inside `rect`'s edge.
    pub fn rect_border(&mut self, rect: Rect, color: Color, radius: f32, width: f32) {
        if width <= 0.0 {
            return;
        }
        let s = self.scale;
        self.painter.shape(
            TurnedBox {
                center: rect.center() * s,
                axis: Vec2::X,
                half: rect.size() * 0.5 * s,
            },
            radius * s,
            width * s,
            color,
            None,
        );
    }

    pub fn panel(
        &mut self,
        rect: Rect,
        fill: Color,
        border: Color,
        border_width: f32,
        radius: f32,
    ) {
        self.rect(rect, fill, radius);
        self.rect_border(rect, border, radius, border_width);
    }

    pub fn circle(&mut self, center: Vec2, radius: f32, color: Color) {
        self.rect(
            Rect::centered(center, Vec2::splat(radius * 2.0)),
            color,
            radius,
        );
    }

    /// Centred on `radius`.
    pub fn ring(&mut self, center: Vec2, radius: f32, width: f32, color: Color) {
        let outer = radius + width * 0.5;
        self.rect_border(
            Rect::centered(center, Vec2::splat(outer * 2.0)),
            color,
            outer,
            width,
        );
    }

    /// Round caps.
    pub fn line(&mut self, a: Vec2, b: Vec2, width: f32, color: Color) {
        let s = self.scale;
        let (a, b) = (a * s, b * s);
        let d = b - a;
        let len = d.length();
        let axis = if len > 1e-6 { d / len } else { Vec2::X };
        let hw = width * s * 0.5;
        self.painter.shape(
            TurnedBox {
                center: (a + b) * 0.5,
                axis,
                half: Vec2::new(len * 0.5 + hw, hw),
            },
            hw,
            0.0,
            color,
            None,
        );
    }

    pub fn polyline(&mut self, points: &[Vec2], width: f32, color: Color, closed: bool) {
        for w in points.windows(2) {
            self.line(w[0], w[1], width, color);
        }
        if closed && points.len() > 2 {
            self.line(points[points.len() - 1], points[0], width, color);
        }
    }

    /// `uv` is (u0, v0, u1, v1); `tint` multiplies.
    pub fn image(&mut self, rect: Rect, image: ImageId, uv: [f32; 4], tint: Color) {
        self.image_rounded(rect, image, uv, tint, 0.0);
    }

    pub fn image_rounded(
        &mut self,
        rect: Rect,
        image: ImageId,
        uv: [f32; 4],
        tint: Color,
        radius: f32,
    ) {
        let s = self.scale;
        self.painter.shape(
            TurnedBox {
                center: rect.center() * s,
                axis: Vec2::X,
                half: rect.size() * 0.5 * s,
            },
            radius * s,
            0.0,
            tint,
            Some((image, uv)),
        );
    }

    /// The whole image, `size` logical pixels, its right turned by `turned` radians (clockwise).
    pub fn image_turned(
        &mut self,
        center: Vec2,
        size: Vec2,
        turned: f32,
        image: ImageId,
        tint: Color,
    ) {
        let s = self.scale;
        self.painter.shape(
            TurnedBox {
                center: center * s,
                axis: Vec2::from_angle(turned),
                half: size * 0.5 * s,
            },
            0.0,
            0.0,
            tint,
            Some((image, [0.0, 0.0, 1.0, 1.0])),
        );
    }

    pub fn slice(&mut self, rect: Rect, slice: &Slice, tint: Color) {
        let border = [slice.border; 4];
        self.nine_slice(rect, slice.image, slice.size, border, slice.scale, tint);
    }

    /// `panel`, or with a skin its two pictures tinted by the same colours.
    pub fn skinned(
        &mut self,
        rect: Rect,
        fill: Color,
        border: Color,
        (border_width, radius): (f32, f32),
        skin: Option<&Skin>,
    ) {
        if let Some(skin) = skin {
            self.slice(rect, &skin.body, fill);
            self.slice(rect, &skin.rim, border);
        } else {
            self.panel(rect, fill, border, border_width, radius);
        }
    }

    /// `border` left, top, right, bottom in image pixels; `border_scale` logical per image pixel.
    pub fn nine_slice(
        &mut self,
        rect: Rect,
        image: ImageId,
        image_size: [u32; 2],
        border: [f32; 4],
        border_scale: f32,
        tint: Color,
    ) {
        let (iw, ih) = (image_size[0] as f32, image_size[1] as f32);
        let u = [0.0, border[0] / iw, 1.0 - border[2] / iw, 1.0];
        let v = [0.0, border[1] / ih, 1.0 - border[3] / ih, 1.0];
        let (l, t, r, b) = (
            border[0] * border_scale,
            border[1] * border_scale,
            border[2] * border_scale,
            border[3] * border_scale,
        );
        // On whole physical pixels: two soft edges meeting on a part of one show as a seam.
        let s = self.scale;
        let whole = |v: f32| (v * s).round() / s;
        let xs = [rect.x, rect.x + l, rect.right() - r, rect.right()].map(whole);
        let ys = [rect.y, rect.y + t, rect.bottom() - b, rect.bottom()].map(whole);
        for j in 0..3 {
            for i in 0..3 {
                let cell = Rect::new(xs[i], ys[j], xs[i + 1] - xs[i], ys[j + 1] - ys[j]);
                if cell.is_empty() {
                    continue;
                }
                self.image(cell, image, [u[i], v[j], u[i + 1], v[j + 1]], tint);
            }
        }
    }

    pub fn layout(&mut self, text: &str, style: &TextStyle, max_width: Option<f32>) -> TextLayout {
        self.ctx.layout(text, style, max_width)
    }

    pub fn measure(&mut self, text: &str, style: &TextStyle, max_width: Option<f32>) -> Vec2 {
        self.ctx.measure(text, style, max_width)
    }

    /// Unwrapped: lines break at `\n` only.
    pub fn text(&mut self, pos: Vec2, text: &str, style: &TextStyle) -> Rect {
        let lay = self.ctx.layout(text, style, None);
        self.draw_layout(pos, &lay, style);
        let rect = Rect::new(pos.x, pos.y, lay.width, lay.height);
        self.ctx.mem.texts.push((text.to_string(), rect));
        rect
    }

    /// Wrapped to `rect`'s width; aligned across by the style.
    pub fn text_in(
        &mut self,
        rect: Rect,
        text: &str,
        style: &TextStyle,
        valign: VAlign,
    ) -> TextLayout {
        let lay = self.ctx.layout(text, style, Some(rect.w));
        let y = match valign {
            VAlign::Top => rect.y,
            VAlign::Middle => rect.y + (rect.h - lay.height) * 0.5,
            VAlign::Bottom => rect.bottom() - lay.height,
        };
        self.draw_layout(Vec2::new(rect.x, y), &lay, style);
        self.ctx
            .mem
            .texts
            .push((text.to_string(), Rect::new(rect.x, y, rect.w, lay.height)));
        lay
    }

    /// Each pass (shadow, outline, fill) under the next across the whole string.
    pub fn draw_layout(&mut self, origin: Vec2, lay: &TextLayout, style: &TextStyle) {
        let s = self.scale;
        if let Some(sh) = style.shadow {
            let off = Vec2::new(sh.offset[0], sh.offset[1]) * s;
            let fx = Effect::blur(sh.blur * s);
            let fx = match (style.outline, fx) {
                // An outlined text's shadow is of the outlined shape.
                (Some(o), Effect::None) => Effect::dilate(o.width * s),
                (_, fx) => fx,
            };
            self.glyph_pass(origin, lay, style, off, fx, sh.color);
        }
        if let Some(o) = style.outline {
            self.glyph_pass(
                origin,
                lay,
                style,
                Vec2::ZERO,
                Effect::dilate(o.width * s),
                o.color,
            );
        }
        self.glyph_pass(origin, lay, style, Vec2::ZERO, Effect::None, style.color);
    }

    fn glyph_pass(
        &mut self,
        origin: Vec2,
        lay: &TextLayout,
        style: &TextStyle,
        offset: Vec2,
        effect: Effect,
        color: Color,
    ) {
        if color.is_transparent() {
            return;
        }
        let s = self.scale;
        let size = (style.size * s * 16.0).round() as u32;
        if size == 0 {
            return;
        }
        for g in &lay.glyphs {
            if g.ch == ' ' {
                continue;
            }
            let pen_x = (origin.x + g.x) * s + offset.x;
            let pen_y = ((origin.y + g.baseline) * s + offset.y).round();
            let ix = pen_x.floor();
            let sub = (((pen_x - ix) * SUBPIXEL_STEPS as f32) as u8).min(SUBPIXEL_STEPS - 1);
            let key = GlyphKey {
                font: style.font,
                glyph: g.glyph,
                size,
                subpixel: sub,
                effect,
            };
            let Some(cached) = self.ctx.glyphs.get(&self.ctx.fonts, key) else {
                continue;
            };
            let Some(slot) = cached.slot else {
                continue;
            };
            let rect = Rect::new(
                ix + cached.offset.0 as f32,
                pen_y + cached.offset.1 as f32,
                slot.w as f32,
                slot.h as f32,
            );
            let uv = [
                slot.x as f32,
                slot.y as f32,
                (slot.x + slot.w) as f32,
                (slot.y + slot.h) as f32,
            ];
            self.painter.glyph(rect, uv, color);
        }
    }

    pub fn finish(self) -> DrawList {
        self.ctx.mem.end(&self.input, self.pressed, self.released);
        self.painter.finish()
    }
}
