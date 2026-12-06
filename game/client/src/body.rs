//! Her body as her drawing makes it (C1's ShipDrawing through Bodywork): her shell, decks,
//! houses, rooms, stairs and trim, worked out on every core. The faces looking into her come in
//! the builder's `indoor` part and are drawn on `LAYER_INSIDE | LAYER_NO_SEA` (ADR 0004): lit by
//! her lamps, not the sky, and never under the sea's face. Each stretch of her is uploaded as
//! one set of corners with a part per paint, each paint drawn as Unity drew it (`paints`).

use crate::paints;
use drawing::{MeshBuilder, ShipPaint};
use glam::Mat4;
use shoal_render::{
    DrawItem, MaterialHandle, Renderer, Vertex, LAYER_INSIDE, LAYER_NO_SEA, LAYER_OPEN_AIR,
};
use sim::ship_layout::ShipLayout;
use std::sync::Arc;

/// How long and how high a stretch of her is, in metres.
const STRETCH_ALONG: f32 = 16.0;
const STRETCH_UP: f32 = 6.0;

/// Her faces, gathered on every core: her stairs drawn, but not her boats, vents or the boxes
/// her furniture stands in, which the model kit draws (`fitted`).
pub fn build(layout: &Arc<ShipLayout>) -> MeshBuilder {
    let furnished: std::collections::HashSet<usize> =
        drawing::furniture_fittings::furnished(layout)
            .into_iter()
            .enumerate()
            .filter_map(|(index, furnished)| furnished.then_some(index))
            .collect();
    drawing::bodywork::Bodywork::of(
        layout,
        None,
        true,
        false,
        false,
        Some(&furnished),
        None,
        &drawing::bodywork::threads,
    )
    .builder()
}

#[allow(dead_code)]
/// Her stretches uploaded in her paints (`paints`: their textures read from the asset cache,
/// baked first where missing, and uploaded), placed by `pose`. See [`upload_painted`].
pub fn upload(r: &mut Renderer, built: &MeshBuilder, pose: Mat4) -> Vec<DrawItem> {
    let textures =
        paints::PaintTextures::load().unwrap_or_else(|e| panic!("her paints' textures: {e}"));
    let materials = paints::materials(r, &textures);
    upload_painted(r, built, pose, &materials)
}

/// Her stretches uploaded, a draw item for each paint of each in its material of `materials`
/// (`paints::materials`, in `ShipPaint`'s order), placed by `pose`: her open faces in the open
/// air, the faces looking into her inside and kept from the sea.
pub fn upload_painted(
    r: &mut Renderer,
    built: &MeshBuilder,
    pose: Mat4,
    materials: &[MaterialHandle],
) -> Vec<DrawItem> {
    debug_assert_eq!(materials.len(), ShipPaint::COUNT);
    let mut items = Vec::new();
    let parts = std::iter::once((built, LAYER_OPEN_AIR)).chain(
        built
            .indoor
            .as_deref()
            .map(|b| (b, LAYER_INSIDE | LAYER_NO_SEA)),
    );
    for (builder, layers) in parts {
        for chunk in builder.to_chunks(STRETCH_ALONG, STRETCH_UP) {
            let vertices: &[Vertex] = bytemuck::cast_slice(&chunk.vertices);
            let parts: Vec<&[u32]> = chunk.paints.iter().map(|(_, t)| t.as_slice()).collect();
            let handles = r.add_mesh_parts(vertices, &parts);
            for ((paint, _), mesh) in chunk.paints.iter().zip(handles) {
                items.push(DrawItem::new(mesh, materials[*paint], pose).with_layers(layers));
            }
        }
    }
    items
}
