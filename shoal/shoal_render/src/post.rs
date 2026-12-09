//! Colour grading (ADR 0037): a look laid over AgX's picture by a 32³ lookup table, made on the
//! CPU from an ASC CDL (slope, offset, power per channel, then saturation) and read by the
//! tonemap between AgX's curve and its display transform, where colours are in [0, 1]. The
//! neutral grade skips the table, so an ungraded frame is exactly the tonemap's.
//!
//! Bloom's share and how it is laid in are here too: the whole picture goes down the chain, each
//! level is blended into the one above (`BLOOM_SCATTER` of the wider one), and the tonemap mixes
//! the result in by the frame's bloom strength, so bloom moves light and never adds any.

use glam::Vec3;

/// The lookup table's side.
pub const LUT_SIZE: u32 = 32;

/// The format of the table: ten bits a channel.
pub const LUT_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgb10a2Unorm;

/// What enters the bloom chain: pre-exposed light above this (0: all of it, which conserves
/// the picture's light; the chain's ceiling still keeps a sunlit pane from flooding it).
pub const BLOOM_THRESHOLD: f32 = 0.0;

/// How much of each wider level is blended over the narrower one on the way up the chain:
/// near 1 a wide haze, near 0 a tight glow.
pub const BLOOM_SCATTER: f64 = 0.7;

/// An ASC CDL grade, in AgX's display-encoded space: each channel `(c * slope + offset) ^
/// power`, then pulled toward or away from its luma by `saturation`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Grade {
    pub slope: Vec3,
    pub offset: Vec3,
    pub power: Vec3,
    pub saturation: f32,
}

impl Default for Grade {
    fn default() -> Self {
        Grade::NEUTRAL
    }
}

impl Grade {
    /// No grade: the tonemap's picture as it is.
    pub const NEUTRAL: Grade = Grade {
        slope: Vec3::ONE,
        offset: Vec3::ZERO,
        power: Vec3::ONE,
        saturation: 1.0,
    };

    /// Night at sea: cool shadows, a little less colour.
    pub const NIGHT: Grade = Grade {
        slope: Vec3::new(0.95, 0.98, 1.05),
        offset: Vec3::new(-0.004, 0.0, 0.012),
        power: Vec3::new(1.04, 1.0, 0.97),
        saturation: 0.85,
    };

    /// Inside her under lamps: warm, a little more colour.
    pub const INTERIOR: Grade = Grade {
        slope: Vec3::new(1.05, 1.0, 0.92),
        offset: Vec3::new(0.008, 0.003, -0.006),
        power: Vec3::new(0.98, 1.0, 1.04),
        saturation: 1.05,
    };

    /// `a` toward `b` by `t` (0 `a`, 1 `b`): for a look that changes as the eye goes in.
    pub fn mix(a: Grade, b: Grade, t: f32) -> Grade {
        let t = t.clamp(0.0, 1.0);
        Grade {
            slope: a.slope.lerp(b.slope, t),
            offset: a.offset.lerp(b.offset, t),
            power: a.power.lerp(b.power, t),
            saturation: a.saturation + (b.saturation - a.saturation) * t,
        }
    }

    pub fn is_neutral(&self) -> bool {
        *self == Grade::NEUTRAL
    }

    /// A display-encoded colour graded, kept in [0, 1].
    pub fn apply(&self, c: Vec3) -> Vec3 {
        let v = (c * self.slope + self.offset).max(Vec3::ZERO);
        let v = Vec3::new(
            v.x.powf(self.power.x),
            v.y.powf(self.power.y),
            v.z.powf(self.power.z),
        );
        let luma = v.dot(Vec3::new(0.2126, 0.7152, 0.0722));
        (Vec3::splat(luma) + (v - Vec3::splat(luma)) * self.saturation).clamp(Vec3::ZERO, Vec3::ONE)
    }

    /// The table: entry (r, g, b) at index r + 32 (g + 32 b) holds the grade of the colour at
    /// that lattice point (component k of 31), packed as the table's texels.
    pub fn lut(&self) -> Vec<u32> {
        let n = LUT_SIZE;
        let step = 1.0 / (n - 1) as f32;
        let mut out = Vec::with_capacity((n * n * n) as usize);
        for b in 0..n {
            for g in 0..n {
                for r in 0..n {
                    let c = Vec3::new(r as f32, g as f32, b as f32) * step;
                    out.push(pack_rgb10a2(self.apply(c)));
                }
            }
        }
        out
    }
}

/// A colour in [0, 1] as an `Rgb10a2Unorm` texel: red in the low ten bits, alpha (1) on top.
pub fn pack_rgb10a2(c: Vec3) -> u32 {
    let q = |v: f32| (v.clamp(0.0, 1.0) * 1023.0).round() as u32;
    q(c.x) | (q(c.y) << 10) | (q(c.z) << 20) | (3 << 30)
}

/// An `Rgb10a2Unorm` texel's colour.
#[cfg(test)]
pub fn unpack_rgb10a2(t: u32) -> Vec3 {
    let f = |s: u32| ((t >> s) & 1023) as f32 / 1023.0;
    Vec3::new(f(0), f(10), f(20))
}

/// The table on the GPU, written again whenever the grade changes.
pub(crate) struct GradeLut {
    texture: wgpu::Texture,
    pub view: wgpu::TextureView,
    /// The grade the table holds.
    held: Option<Grade>,
}

impl GradeLut {
    pub fn new(device: &wgpu::Device) -> Self {
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("grade"),
            size: Self::extent(),
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D3,
            format: LUT_FORMAT,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        let view = texture.create_view(&Default::default());
        GradeLut {
            texture,
            view,
            held: None,
        }
    }

    fn extent() -> wgpu::Extent3d {
        wgpu::Extent3d {
            width: LUT_SIZE,
            height: LUT_SIZE,
            depth_or_array_layers: LUT_SIZE,
        }
    }

    /// The table made for `grade` unless it already holds it (a neutral grade is never read).
    pub fn write(&mut self, queue: &wgpu::Queue, grade: &Grade) {
        if grade.is_neutral() || self.held == Some(*grade) {
            return;
        }
        queue.write_texture(
            self.texture.as_image_copy(),
            bytemuck::cast_slice(&grade.lut()),
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(LUT_SIZE * 4),
                rows_per_image: Some(LUT_SIZE),
            },
            Self::extent(),
        );
        self.held = Some(*grade);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_neutral_grade_changes_nothing() {
        for c in [
            Vec3::ZERO,
            Vec3::ONE,
            Vec3::new(0.2, 0.5, 0.9),
            Vec3::splat(0.18),
        ] {
            assert!(
                (Grade::NEUTRAL.apply(c) - c).abs().max_element() < 1e-6,
                "{c}"
            );
        }
        // Its table is the lattice itself, to the table's precision.
        let lut = Grade::NEUTRAL.lut();
        assert_eq!(lut.len(), (LUT_SIZE * LUT_SIZE * LUT_SIZE) as usize);
        let at = |r: u32, g: u32, b: u32| {
            unpack_rgb10a2(lut[(r + LUT_SIZE * (g + LUT_SIZE * b)) as usize])
        };
        let want = |k: u32| k as f32 / (LUT_SIZE - 1) as f32;
        for (r, g, b) in [(0, 0, 0), (31, 31, 31), (5, 17, 30), (31, 0, 12)] {
            let d = at(r, g, b) - Vec3::new(want(r), want(g), want(b));
            assert!(
                d.abs().max_element() <= 0.5 / 1023.0 + 1e-6,
                "{r} {g} {b}: {d}"
            );
        }
        assert!(Grade::default().is_neutral());
    }

    #[test]
    fn texels_pack_as_the_format_lays_them() {
        assert_eq!(pack_rgb10a2(Vec3::ZERO), 3 << 30);
        assert_eq!(pack_rgb10a2(Vec3::new(1.0, 0.0, 0.0)), 1023 | (3 << 30));
        assert_eq!(
            pack_rgb10a2(Vec3::new(0.0, 1.0, 0.0)),
            (1023 << 10) | (3 << 30)
        );
        assert_eq!(
            pack_rgb10a2(Vec3::new(0.0, 0.0, 1.0)),
            (1023 << 20) | (3 << 30)
        );
        let c = Vec3::new(0.25, 0.5, 0.75);
        assert!((unpack_rgb10a2(pack_rgb10a2(c)) - c).abs().max_element() < 1.0 / 1023.0);
        // Out of range is held to it.
        assert_eq!(pack_rgb10a2(Vec3::splat(2.0)), pack_rgb10a2(Vec3::ONE));
    }

    #[test]
    fn night_is_cool_and_the_interior_warm() {
        let grey = Vec3::splat(0.4);
        let night = Grade::NIGHT.apply(grey);
        let warm = Grade::INTERIOR.apply(grey);
        assert!(night.z > night.x, "{night}");
        assert!(warm.x > warm.z, "{warm}");
        // Halfway is between them.
        let half = Grade::mix(Grade::NIGHT, Grade::INTERIOR, 0.5).apply(grey);
        assert!(half.x > night.x && half.x < warm.x);
        assert_eq!(Grade::mix(Grade::NIGHT, Grade::INTERIOR, 0.0), Grade::NIGHT);
    }
}
