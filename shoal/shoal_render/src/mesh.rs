//! The mesh types (plain data in `shoal_mesh`, re-exported here) and the vertex buffer layouts
//! the pipelines bind them with.

pub use shoal_mesh::{AttrFormat, MaterialFactors, MeshData, SkinnedVertex, Vertex, VertexAttr};

use crate::MaterialDesc;

/// A vertex type's buffer layout as the pipelines bind it; held to the type's `ATTRIBUTES`,
/// which the asset cache's layout hash is made from.
pub trait VertexLayout {
    const LAYOUT: wgpu::VertexBufferLayout<'static>;
}

impl VertexLayout for Vertex {
    const LAYOUT: wgpu::VertexBufferLayout<'static> = wgpu::VertexBufferLayout {
        array_stride: std::mem::size_of::<Vertex>() as u64,
        step_mode: wgpu::VertexStepMode::Vertex,
        attributes: &wgpu::vertex_attr_array![
            0 => Float32x3, 1 => Float32x3, 2 => Float32x4, 3 => Float32x2, 6 => Unorm16x2
        ],
    };
}

impl VertexLayout for SkinnedVertex {
    const LAYOUT: wgpu::VertexBufferLayout<'static> = wgpu::VertexBufferLayout {
        array_stride: std::mem::size_of::<SkinnedVertex>() as u64,
        step_mode: wgpu::VertexStepMode::Vertex,
        attributes: &wgpu::vertex_attr_array![
            0 => Float32x3, 1 => Float32x3, 2 => Float32x4, 3 => Float32x2, 6 => Unorm16x2,
            4 => Uint32x4, 5 => Float32x4
        ],
    };
}

/// A glTF material's factors, untextured, as everything else defaults.
impl From<MaterialFactors> for MaterialDesc {
    fn from(f: MaterialFactors) -> Self {
        MaterialDesc {
            base_color: f.base_color,
            metallic: f.metallic,
            roughness: f.roughness,
            emissive: f.emissive,
            normal_scale: f.normal_scale,
            occlusion_strength: f.occlusion_strength,
            alpha_cutoff: f.alpha_cutoff,
            uv_scale: f.uv_scale,
            uv_offset: f.uv_offset,
            casts_shadow: f.casts_shadow,
            ..Default::default()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn held_to<V: VertexLayout>(size: usize, attributes: &[VertexAttr]) {
        let layout = V::LAYOUT;
        assert_eq!(layout.array_stride, size as u64);
        assert_eq!(layout.attributes.len(), attributes.len());
        for (wgpu, ours) in layout.attributes.iter().zip(attributes) {
            let format = match ours.format {
                AttrFormat::Float32x2 => wgpu::VertexFormat::Float32x2,
                AttrFormat::Float32x3 => wgpu::VertexFormat::Float32x3,
                AttrFormat::Float32x4 => wgpu::VertexFormat::Float32x4,
                AttrFormat::Uint32x4 => wgpu::VertexFormat::Uint32x4,
                AttrFormat::Unorm16x2 => wgpu::VertexFormat::Unorm16x2,
            };
            assert_eq!(wgpu.shader_location, ours.location);
            assert_eq!(wgpu.format, format);
            assert_eq!(wgpu.offset, ours.offset as u64);
        }
    }

    #[test]
    fn the_layouts_are_the_attributes_the_cache_hashes() {
        held_to::<Vertex>(Vertex::SIZE, &Vertex::ATTRIBUTES);
        held_to::<SkinnedVertex>(SkinnedVertex::SIZE, &SkinnedVertex::ATTRIBUTES);
    }

    #[test]
    fn default_factors_make_the_default_material() {
        let (a, b) = (
            MaterialDesc::from(MaterialFactors::default()),
            MaterialDesc::default(),
        );
        assert_eq!(format!("{a:?}"), format!("{b:?}"));
    }
}
