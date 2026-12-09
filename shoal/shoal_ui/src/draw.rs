//! The draw list: a frame's shapes, images and glyphs as quads in one vertex buffer, in
//! physical pixels, sorted by layer. Shapes are signed-distance rounded boxes in the fragment
//! shader, so only a change of image starts a new draw.

use bytemuck::{Pod, Zeroable};
use glam::Vec2;

use crate::geom::{Color, Rect};

/// A texture the UI renderer owns (see `UiRenderer::add_image_rgba8`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ImageId(pub u32);

/// A box turned in the plane (physical pixels): its centre, its unit x axis and its half size.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TurnedBox {
    pub center: Vec2,
    pub axis: Vec2,
    pub half: Vec2,
}

pub const MODE_SHAPE: u32 = 0;
pub const MODE_GLYPH: u32 = 1;
pub const MODE_IMAGE: u32 = 2;

/// Anti-aliasing margin added round shape quads, in physical pixels.
pub const AA: f32 = 1.0;

#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable, PartialEq)]
pub struct UiVertex {
    /// Physical pixels, y down.
    pub pos: [f32; 2],
    /// Atlas pixels for glyphs, 0..1 for images.
    pub uv: [f32; 2],
    /// Position in the shape's own frame, from its centre (physical pixels).
    pub local: [f32; 2],
    pub _pad: [f32; 2],
    /// Half width, half height, corner radius, border width (0 = filled).
    pub shape: [f32; 4],
    /// x0, y0, x1, y1 in physical pixels.
    pub clip: [f32; 4],
    /// sRGB, straight alpha.
    pub color: [u8; 4],
    pub mode: u32,
}

impl UiVertex {
    pub fn layout() -> wgpu::VertexBufferLayout<'static> {
        // `_pad` sits between `local` and `shape`; skip it with explicit offsets.
        const ATTRS: [wgpu::VertexAttribute; 7] = [
            wgpu::VertexAttribute {
                format: wgpu::VertexFormat::Float32x2,
                offset: 0,
                shader_location: 0,
            },
            wgpu::VertexAttribute {
                format: wgpu::VertexFormat::Float32x2,
                offset: 8,
                shader_location: 1,
            },
            wgpu::VertexAttribute {
                format: wgpu::VertexFormat::Float32x2,
                offset: 16,
                shader_location: 2,
            },
            wgpu::VertexAttribute {
                format: wgpu::VertexFormat::Float32x4,
                offset: 32,
                shader_location: 3,
            },
            wgpu::VertexAttribute {
                format: wgpu::VertexFormat::Float32x4,
                offset: 48,
                shader_location: 4,
            },
            wgpu::VertexAttribute {
                format: wgpu::VertexFormat::Unorm8x4,
                offset: 64,
                shader_location: 5,
            },
            wgpu::VertexAttribute {
                format: wgpu::VertexFormat::Uint32,
                offset: 68,
                shader_location: 6,
            },
        ];
        wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<UiVertex>() as u64,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &ATTRS,
        }
    }
}

/// One draw: a range of the index buffer with one image bound (or none).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DrawCmd {
    pub image: Option<ImageId>,
    pub indices: std::ops::Range<u32>,
}

/// A finished frame of UI, ready for the GPU.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct DrawList {
    pub vertices: Vec<UiVertex>,
    pub indices: Vec<u32>,
    pub cmds: Vec<DrawCmd>,
    /// Physical size the vertices are in.
    pub size: [u32; 2],
}

impl DrawList {
    pub fn is_empty(&self) -> bool {
        self.indices.is_empty()
    }

    pub fn quads(&self) -> usize {
        self.indices.len() / 6
    }
}

#[derive(Default)]
struct Layer {
    z: i32,
    vertices: Vec<UiVertex>,
    indices: Vec<u32>,
    cmds: Vec<DrawCmd>,
}

impl Layer {
    fn push_quad(&mut self, v: [UiVertex; 4], image: Option<ImageId>) {
        let base = self.vertices.len() as u32;
        self.vertices.extend_from_slice(&v);
        let i0 = self.indices.len() as u32;
        self.indices
            .extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
        let i1 = self.indices.len() as u32;
        push_cmd(&mut self.cmds, image, i0..i1);
    }
}

/// Append a range to the commands, merging when it can share the last draw: same image, or
/// one of the two binds no image (shapes and glyphs read only the atlas).
fn push_cmd(cmds: &mut Vec<DrawCmd>, image: Option<ImageId>, range: std::ops::Range<u32>) {
    if let Some(last) = cmds.last_mut() {
        if last.indices.end == range.start {
            match (last.image, image) {
                (a, b) if a == b => {
                    last.indices.end = range.end;
                    return;
                }
                (None, Some(b)) => {
                    last.image = Some(b);
                    last.indices.end = range.end;
                    return;
                }
                (Some(_), None) => {
                    last.indices.end = range.end;
                    return;
                }
                _ => {}
            }
        }
    }
    cmds.push(DrawCmd {
        image,
        indices: range,
    });
}

/// Collects quads into layers; [`Painter::finish`] sorts and merges them.
pub struct Painter {
    layers: Vec<Layer>,
    current: usize,
    pub(crate) clip: [f32; 4],
    size: [u32; 2],
}

impl Painter {
    pub fn new(size: [u32; 2]) -> Self {
        Self {
            layers: vec![Layer::default()],
            current: 0,
            clip: [0.0, 0.0, size[0] as f32, size[1] as f32],
            size,
        }
    }

    /// Draw into layer `z` from now on (higher is in front; equal layers keep call order).
    pub fn set_layer(&mut self, z: i32) {
        self.current = match self.layers.iter().position(|l| l.z == z) {
            Some(i) => i,
            None => {
                self.layers.push(Layer {
                    z,
                    ..Default::default()
                });
                self.layers.len() - 1
            }
        };
    }

    pub fn layer(&self) -> i32 {
        self.layers[self.current].z
    }

    fn clipped_out(&self, min: Vec2, max: Vec2) -> bool {
        let c = self.clip;
        max.x <= c[0]
            || max.y <= c[1]
            || min.x >= c[2]
            || min.y >= c[3]
            || c[2] <= c[0]
            || c[3] <= c[1]
    }

    /// A rounded box (physical pixels): where it is, its corners' radius, its border's width
    /// (0 fills). The quad is grown by [`AA`] for the soft edge.
    pub fn shape(
        &mut self,
        at: TurnedBox,
        radius: f32,
        border: f32,
        color: Color,
        image: Option<(ImageId, [f32; 4])>,
    ) {
        let TurnedBox { center, axis, half } = at;
        if color.is_transparent() || half.x <= 0.0 || half.y <= 0.0 {
            return;
        }
        let ex = half + Vec2::splat(AA);
        let ay = Vec2::new(-axis.y, axis.x);
        let reach = ex.x * axis.abs() + ex.y * ay.abs();
        if self.clipped_out(center - reach, center + reach) {
            return;
        }
        let radius = radius.clamp(0.0, half.x.min(half.y));
        let corners = [
            Vec2::new(-ex.x, -ex.y),
            Vec2::new(ex.x, -ex.y),
            Vec2::new(ex.x, ex.y),
            Vec2::new(-ex.x, ex.y),
        ];
        let (mode, uvr) = match image {
            Some((_, uv)) => (MODE_IMAGE, uv),
            None => (MODE_SHAPE, [0.0; 4]),
        };
        let v = corners.map(|l| {
            let p = center + axis * l.x + ay * l.y;
            // Image uv runs over the shape's box, extrapolated into the margin.
            let t = (l + half) / (2.0 * half);
            UiVertex {
                pos: p.into(),
                uv: [
                    uvr[0] + (uvr[2] - uvr[0]) * t.x,
                    uvr[1] + (uvr[3] - uvr[1]) * t.y,
                ],
                local: l.into(),
                _pad: [0.0; 2],
                shape: [half.x, half.y, radius, border],
                clip: self.clip,
                color: color.to_array(),
                mode,
            }
        });
        self.layers[self.current].push_quad(v, image.map(|(id, _)| id));
    }

    /// An atlas glyph quad (physical pixels) sampling atlas pixels `uv`.
    pub fn glyph(&mut self, rect: Rect, uv: [f32; 4], color: Color) {
        if color.is_transparent() || self.clipped_out(rect.min(), rect.max()) {
            return;
        }
        let pos = [
            [rect.x, rect.y],
            [rect.right(), rect.y],
            [rect.right(), rect.bottom()],
            [rect.x, rect.bottom()],
        ];
        let uvs = [
            [uv[0], uv[1]],
            [uv[2], uv[1]],
            [uv[2], uv[3]],
            [uv[0], uv[3]],
        ];
        let v = [0, 1, 2, 3].map(|i| UiVertex {
            pos: pos[i],
            uv: uvs[i],
            local: [0.0; 2],
            _pad: [0.0; 2],
            shape: [0.0; 4],
            clip: self.clip,
            color: color.to_array(),
            mode: MODE_GLYPH,
        });
        self.layers[self.current].push_quad(v, None);
    }

    /// Everything drawn, layers in z order, draws merged.
    pub fn finish(mut self) -> DrawList {
        self.layers.sort_by_key(|l| l.z);
        let mut out = DrawList {
            size: self.size,
            ..Default::default()
        };
        for layer in self.layers {
            let vbase = out.vertices.len() as u32;
            let ibase = out.indices.len() as u32;
            out.vertices.extend_from_slice(&layer.vertices);
            out.indices.extend(layer.indices.iter().map(|i| i + vbase));
            for cmd in layer.cmds {
                push_cmd(
                    &mut out.cmds,
                    cmd.image,
                    cmd.indices.start + ibase..cmd.indices.end + ibase,
                );
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vertex_layout_matches_struct() {
        assert_eq!(std::mem::size_of::<UiVertex>(), 72);
        assert_eq!(std::mem::offset_of!(UiVertex, shape), 32);
        assert_eq!(std::mem::offset_of!(UiVertex, clip), 48);
        assert_eq!(std::mem::offset_of!(UiVertex, color), 64);
        assert_eq!(std::mem::offset_of!(UiVertex, mode), 68);
        let layout = UiVertex::layout();
        assert_eq!(layout.array_stride, 72);
        let ends: Vec<u64> = layout
            .attributes
            .iter()
            .map(|a| a.offset + a.format.size())
            .collect();
        assert_eq!(ends, vec![8, 16, 24, 48, 64, 68, 72]);
    }

    #[test]
    fn images_split_draws_and_shapes_ride_along() {
        let mut p = Painter::new([100, 100]);
        let red = Color::rgb(255, 0, 0);
        let c = Vec2::splat(10.0);
        let (x, h) = (Vec2::X, Vec2::splat(5.0));
        p.shape(
            TurnedBox {
                center: c,
                axis: x,
                half: h,
            },
            0.0,
            0.0,
            red,
            None,
        );
        p.shape(
            TurnedBox {
                center: c,
                axis: x,
                half: h,
            },
            0.0,
            0.0,
            red,
            Some((ImageId(1), [0.0, 0.0, 1.0, 1.0])),
        );
        p.shape(
            TurnedBox {
                center: c,
                axis: x,
                half: h,
            },
            0.0,
            0.0,
            red,
            None,
        );
        p.shape(
            TurnedBox {
                center: c,
                axis: x,
                half: h,
            },
            0.0,
            0.0,
            red,
            Some((ImageId(2), [0.0, 0.0, 1.0, 1.0])),
        );
        p.shape(
            TurnedBox {
                center: c,
                axis: x,
                half: h,
            },
            0.0,
            0.0,
            red,
            Some((ImageId(2), [0.0, 0.0, 1.0, 1.0])),
        );
        let list = p.finish();
        assert_eq!(list.quads(), 5);
        assert_eq!(
            list.cmds,
            vec![
                DrawCmd {
                    image: Some(ImageId(1)),
                    indices: 0..18
                },
                DrawCmd {
                    image: Some(ImageId(2)),
                    indices: 18..30
                },
            ]
        );
    }

    #[test]
    fn layers_sort_by_z_and_keep_call_order() {
        let mut p = Painter::new([100, 100]);
        let (x, h) = (Vec2::X, Vec2::splat(5.0));
        p.set_layer(5);
        p.shape(
            TurnedBox {
                center: Vec2::splat(1.0),
                axis: x,
                half: h,
            },
            0.0,
            0.0,
            Color::rgb(5, 0, 0),
            None,
        );
        p.set_layer(-1);
        p.shape(
            TurnedBox {
                center: Vec2::splat(2.0),
                axis: x,
                half: h,
            },
            0.0,
            0.0,
            Color::rgb(1, 0, 0),
            None,
        );
        p.set_layer(5);
        p.shape(
            TurnedBox {
                center: Vec2::splat(3.0),
                axis: x,
                half: h,
            },
            0.0,
            0.0,
            Color::rgb(6, 0, 0),
            None,
        );
        p.set_layer(0);
        p.shape(
            TurnedBox {
                center: Vec2::splat(4.0),
                axis: x,
                half: h,
            },
            0.0,
            0.0,
            Color::rgb(2, 0, 0),
            None,
        );
        let list = p.finish();
        let reds: Vec<u8> = list
            .vertices
            .iter()
            .step_by(4)
            .map(|v| v.color[0])
            .collect();
        assert_eq!(reds, vec![1, 2, 5, 6]);
        assert_eq!(list.cmds.len(), 1);
        // Indices point at their own layer's vertices after the merge.
        assert_eq!(&list.indices[6..12], &[4, 5, 6, 4, 6, 7]);
    }

    #[test]
    fn shapes_outside_the_clip_are_dropped() {
        let mut p = Painter::new([100, 100]);
        p.clip = [0.0, 0.0, 50.0, 50.0];
        let (x, h) = (Vec2::X, Vec2::splat(5.0));
        p.shape(
            TurnedBox {
                center: Vec2::splat(80.0),
                axis: x,
                half: h,
            },
            0.0,
            0.0,
            Color::WHITE,
            None,
        );
        p.shape(
            TurnedBox {
                center: Vec2::splat(52.0),
                axis: x,
                half: h,
            },
            0.0,
            0.0,
            Color::WHITE,
            None,
        );
        p.glyph(Rect::new(60.0, 0.0, 5.0, 5.0), [0.0; 4], Color::WHITE);
        let list = p.finish();
        assert_eq!(list.quads(), 1);
        assert_eq!(list.vertices[0].clip, [0.0, 0.0, 50.0, 50.0]);
    }
}
