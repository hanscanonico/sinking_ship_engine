//! Rectangles and colours, in logical pixels and sRGB as a stylesheet writes them.

use glam::Vec2;

/// An axis-aligned rectangle: top-left corner and size, y down.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Rect {
    pub const fn new(x: f32, y: f32, w: f32, h: f32) -> Self {
        Self { x, y, w, h }
    }

    pub fn from_min_max(min: Vec2, max: Vec2) -> Self {
        Self::new(min.x, min.y, max.x - min.x, max.y - min.y)
    }

    /// A rectangle of `size` centred on `c`.
    pub fn centered(c: Vec2, size: Vec2) -> Self {
        Self::new(c.x - size.x * 0.5, c.y - size.y * 0.5, size.x, size.y)
    }

    pub fn min(&self) -> Vec2 {
        Vec2::new(self.x, self.y)
    }

    pub fn max(&self) -> Vec2 {
        Vec2::new(self.x + self.w, self.y + self.h)
    }

    pub fn size(&self) -> Vec2 {
        Vec2::new(self.w, self.h)
    }

    pub fn center(&self) -> Vec2 {
        Vec2::new(self.x + self.w * 0.5, self.y + self.h * 0.5)
    }

    pub fn right(&self) -> f32 {
        self.x + self.w
    }

    pub fn bottom(&self) -> f32 {
        self.y + self.h
    }

    /// Whether `p` is inside (left and top edges in, right and bottom out).
    pub fn contains(&self, p: Vec2) -> bool {
        p.x >= self.x && p.y >= self.y && p.x < self.right() && p.y < self.bottom()
    }

    /// The overlap of two rectangles; empty (zero size) when they do not meet.
    pub fn intersect(&self, o: &Rect) -> Rect {
        let min = self.min().max(o.min());
        let max = self.max().min(o.max()).max(min);
        Rect::from_min_max(min, max)
    }

    pub fn is_empty(&self) -> bool {
        self.w <= 0.0 || self.h <= 0.0
    }

    /// Shrunk by `d` on every side (grown when negative).
    pub fn inset(&self, d: f32) -> Rect {
        self.inset_xy(d, d)
    }

    pub fn inset_xy(&self, dx: f32, dy: f32) -> Rect {
        Rect::new(
            self.x + dx,
            self.y + dy,
            (self.w - 2.0 * dx).max(0.0),
            (self.h - 2.0 * dy).max(0.0),
        )
    }

    pub fn translate(&self, d: Vec2) -> Rect {
        Rect::new(self.x + d.x, self.y + d.y, self.w, self.h)
    }

    /// The left part `w` wide, and the rest.
    pub fn split_left(&self, w: f32) -> (Rect, Rect) {
        let w = w.min(self.w);
        (
            Rect::new(self.x, self.y, w, self.h),
            Rect::new(self.x + w, self.y, self.w - w, self.h),
        )
    }

    /// The top part `h` high, and the rest.
    pub fn split_top(&self, h: f32) -> (Rect, Rect) {
        let h = h.min(self.h);
        (
            Rect::new(self.x, self.y, self.w, h),
            Rect::new(self.x, self.y + h, self.w, self.h - h),
        )
    }

    /// Cut into `n` columns of equal width with `gap` between them.
    pub fn columns(&self, n: usize, gap: f32) -> Vec<Rect> {
        let n = n.max(1);
        let w = (self.w - gap * (n - 1) as f32) / n as f32;
        (0..n)
            .map(|i| Rect::new(self.x + i as f32 * (w + gap), self.y, w, self.h))
            .collect()
    }
}

/// A colour in sRGB with straight alpha, as USS and CSS write it. The UI blends in linear light.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Color {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

impl Color {
    pub const WHITE: Color = Color::rgb(255, 255, 255);
    pub const BLACK: Color = Color::rgb(0, 0, 0);
    pub const TRANSPARENT: Color = Color::rgba(0, 0, 0, 0);

    pub const fn rgb(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b, a: 255 }
    }

    pub const fn rgba(r: u8, g: u8, b: u8, a: u8) -> Self {
        Self { r, g, b, a }
    }

    /// CSS's `rgba(r, g, b, alpha)` with alpha in 0..=1.
    pub fn rgba_f(r: u8, g: u8, b: u8, alpha: f32) -> Self {
        Self::rgba(r, g, b, unit_to_u8(alpha))
    }

    /// The same colour with its alpha multiplied by `k`.
    pub fn fade(self, k: f32) -> Self {
        Self {
            a: unit_to_u8(self.a as f32 / 255.0 * k),
            ..self
        }
    }

    /// The same colour with alpha `a` (0..=1).
    pub fn with_alpha(self, a: f32) -> Self {
        Self {
            a: unit_to_u8(a),
            ..self
        }
    }

    pub fn is_transparent(&self) -> bool {
        self.a == 0
    }

    /// Linear-light RGB premultiplied by alpha: what the shader blends.
    pub fn to_linear_premul(self) -> [f32; 4] {
        let a = self.a as f32 / 255.0;
        [
            srgb_to_linear(self.r) * a,
            srgb_to_linear(self.g) * a,
            srgb_to_linear(self.b) * a,
            a,
        ]
    }

    pub fn to_array(self) -> [u8; 4] {
        [self.r, self.g, self.b, self.a]
    }
}

fn unit_to_u8(v: f32) -> u8 {
    (v.clamp(0.0, 1.0) * 255.0 + 0.5) as u8
}

/// sRGB transfer function, decode.
pub fn srgb_to_linear(c: u8) -> f32 {
    let c = c as f32 / 255.0;
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

/// sRGB transfer function, encode.
pub fn linear_to_srgb(c: f32) -> u8 {
    let c = c.clamp(0.0, 1.0);
    let s = if c <= 0.003_130_8 {
        c * 12.92
    } else {
        1.055 * c.powf(1.0 / 2.4) - 0.055
    };
    (s * 255.0 + 0.5) as u8
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn intersect_and_contain() {
        let a = Rect::new(0.0, 0.0, 10.0, 10.0);
        let b = Rect::new(5.0, 5.0, 10.0, 10.0);
        assert_eq!(a.intersect(&b), Rect::new(5.0, 5.0, 5.0, 5.0));
        assert!(a.intersect(&Rect::new(20.0, 20.0, 1.0, 1.0)).is_empty());
        assert!(a.contains(Vec2::new(0.0, 0.0)));
        assert!(!a.contains(Vec2::new(10.0, 5.0)));
    }

    #[test]
    fn columns_fill_the_width() {
        let cols = Rect::new(10.0, 0.0, 100.0, 20.0).columns(3, 5.0);
        assert_eq!(cols.len(), 3);
        assert!((cols[2].right() - 110.0).abs() < 1e-4);
        assert!((cols[1].x - cols[0].right() - 5.0).abs() < 1e-4);
    }

    #[test]
    fn srgb_round_trips() {
        for v in [0u8, 1, 10, 64, 128, 200, 255] {
            assert_eq!(linear_to_srgb(srgb_to_linear(v)), v);
        }
        let c = Color::rgba_f(15, 23, 33, 0.55).to_linear_premul();
        assert!((c[3] - 0.549).abs() < 0.01);
        assert!(c[0] < c[3]);
    }
}
