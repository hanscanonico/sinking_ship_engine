//! The frame builder: [`UiContext`] keeps what lives between frames (fonts, glyph atlas,
//! widget memory); [`Ui`] is one frame's drawing, in logical pixels.

use glam::Vec2;

use crate::draw::{DrawList, ImageId, Painter, TurnedBox};
use crate::font::Fonts;
use crate::geom::{Color, Rect};
use crate::glyphs::{Effect, GlyphCache, GlyphKey, SUBPIXEL_STEPS};
use crate::text::{self, TextLayout, TextStyle, VAlign};
use crate::widgets::{Input, WidgetMemory};

/// Default glyph atlas: starts at 1024², doubles up to 4096² before it evicts.
pub const ATLAS_SIZE: u32 = 1024;
pub const ATLAS_MAX_SIZE: u32 = 4096;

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

    /// Start a frame `size` physical pixels big at `scale` physical pixels per logical one.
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

    /// Lay text out without drawing it.
    pub fn layout(&mut self, text: &str, style: &TextStyle, max_width: Option<f32>) -> TextLayout {
        text::layout(&mut self.fonts, text, style, max_width)
    }

    /// The size text takes, wrapped to `max_width` when given.
    pub fn measure(&mut self, text: &str, style: &TextStyle, max_width: Option<f32>) -> Vec2 {
        self.layout(text, style, max_width).size()
    }

    /// How many glyph rasterizations (sizes, sub-pixel offsets and effects) are cached.
    pub fn cached_glyphs(&self) -> usize {
        self.glyphs.len()
    }

    pub fn atlas(&self) -> &crate::atlas::Atlas<GlyphKey> {
        &self.glyphs.atlas
    }

    pub(crate) fn atlas_mut(&mut self) -> &mut crate::atlas::Atlas<GlyphKey> {
        &mut self.glyphs.atlas
    }

    /// What the last frame said and where to press it, in logical pixels: each text with the
    /// smallest widget's rect spanning it end to end at mid-height (else its own box) and
    /// whether one does; a long line merely under a button's middle is not the button's.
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

    /// Which widget has keyboard focus.
    pub fn focused(&self) -> Option<crate::widgets::Id> {
        self.mem.focused
    }

    /// The focusable widget the pointer was over in the frame last built, if any.
    pub fn hovered(&self) -> Option<crate::widgets::Id> {
        self.mem.hovered
    }

    /// Give keyboard focus to a widget (e.g. the first button when a menu opens).
    pub fn set_focus(&mut self, id: Option<crate::widgets::Id>) {
        self.mem.focused = id;
    }
}

/// A text the UI drew and where it can be pressed ([`UiContext::labels`]).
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
    /// The screen in logical pixels.
    pub fn screen(&self) -> Rect {
        Rect::new(0.0, 0.0, self.size.x, self.size.y)
    }

    pub fn scale(&self) -> f32 {
        self.scale
    }

    pub fn input(&self) -> &Input {
        &self.input
    }

    pub fn fonts(&mut self) -> &mut Fonts {
        &mut self.ctx.fonts
    }

    pub fn context(&mut self) -> &mut UiContext {
        self.ctx
    }

    // ---- layers and clipping ----

    /// Draw into layer `z` from now on; higher layers are drawn over lower ones.
    pub fn set_layer(&mut self, z: i32) {
        self.painter.set_layer(z);
    }

    /// Run `f` drawing into layer `z`, then return to the current layer.
    pub fn layer<R>(&mut self, z: i32, f: impl FnOnce(&mut Self) -> R) -> R {
        let old = self.painter.layer();
        self.painter.set_layer(z);
        let r = f(self);
        self.painter.set_layer(old);
        r
    }

    /// Clip everything drawn until the matching [`Ui::pop_clip`] to `rect` (within the
    /// current clip).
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

    /// The current clip in logical pixels.
    pub fn clip_rect(&self) -> Rect {
        let c = self.painter.clip;
        let s = self.scale;
        Rect::new(c[0] / s, c[1] / s, (c[2] - c[0]) / s, (c[3] - c[1]) / s)
    }

    // ---- shapes ----

    /// A filled rectangle with rounded corners (`radius` 0 for square).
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

    /// A border `width` thick inside `rect`'s edge.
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

    /// A box with a fill and a border, as a stylesheet's background and border.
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

    /// A circle's outline, `width` thick, centred on `radius`.
    pub fn ring(&mut self, center: Vec2, radius: f32, width: f32, color: Color) {
        let outer = radius + width * 0.5;
        self.rect_border(
            Rect::centered(center, Vec2::splat(outer * 2.0)),
            color,
            outer,
            width,
        );
    }

    /// A line with round caps.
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

    /// Joined round-capped segments; `closed` joins the last point to the first.
    pub fn polyline(&mut self, points: &[Vec2], width: f32, color: Color, closed: bool) {
        for w in points.windows(2) {
            self.line(w[0], w[1], width, color);
        }
        if closed && points.len() > 2 {
            self.line(points[points.len() - 1], points[0], width, color);
        }
    }

    // ---- images ----

    /// An image stretched over `rect`; `uv` is (u0, v0, u1, v1) of the image, `tint`
    /// multiplies it.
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

    /// A nine-slice: the image's corners (`border` = left, top, right, bottom in image
    /// pixels, drawn `border_scale` logical pixels per image pixel) keep their size, its
    /// edges stretch one way and its middle both.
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
        let xs = [rect.x, rect.x + l, rect.right() - r, rect.right()];
        let ys = [rect.y, rect.y + t, rect.bottom() - b, rect.bottom()];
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

    // ---- text ----

    pub fn layout(&mut self, text: &str, style: &TextStyle, max_width: Option<f32>) -> TextLayout {
        self.ctx.layout(text, style, max_width)
    }

    pub fn measure(&mut self, text: &str, style: &TextStyle, max_width: Option<f32>) -> Vec2 {
        self.ctx.measure(text, style, max_width)
    }

    /// Text with its layout box's top-left at `pos`, unwrapped (lines break at `\n` only).
    /// Returns the box.
    pub fn text(&mut self, pos: Vec2, text: &str, style: &TextStyle) -> Rect {
        let lay = self.ctx.layout(text, style, None);
        self.draw_layout(pos, &lay, style);
        let rect = Rect::new(pos.x, pos.y, lay.width, lay.height);
        self.ctx.mem.texts.push((text.to_string(), rect));
        rect
    }

    /// Text wrapped to `rect`'s width, aligned in it by the style (horizontally) and
    /// `valign`. Returns the layout.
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

    /// Draw a layout with its box's top-left at `origin`: shadow, then outline, then fill,
    /// each pass under the next across the whole string.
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

    /// End the frame: the draw list for the GPU.
    pub fn finish(self) -> DrawList {
        self.ctx.mem.end(&self.input, self.pressed, self.released);
        self.painter.finish()
    }
}
