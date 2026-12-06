//! Her body as her drawing makes it (C1's ShipDrawing through Bodywork): her shell, decks,
//! houses, rooms, stairs and trim, worked out on every core. The faces looking into her come in
//! the builder's `indoor` part and are drawn on `LAYER_INSIDE | LAYER_NO_SEA` (ADR 0004): lit by
//! her lamps, not the sky, and never under the sea's face. Each stretch of her is uploaded as
//! one set of corners with a part per paint.

use drawing::{MeshBuilder, ShipPaint};
use glam::{Mat4, Vec4};
use shoal_render::{
    DrawItem, MaterialDesc, MaterialHandle, Renderer, Vertex, LAYER_INSIDE, LAYER_NO_SEA,
    LAYER_OPEN_AIR,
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

/// A paint's look, for the block-out.
fn material(paint: ShipPaint) -> MaterialDesc {
    let (rgb, rough, metal) = match paint {
        ShipPaint::Deck => ([0.42, 0.31, 0.21], 0.8, 0.0),
        ShipPaint::Hull => ([0.03, 0.03, 0.035], 0.45, 0.0),
        ShipPaint::HullBottom => ([0.38, 0.07, 0.04], 0.6, 0.0),
        ShipPaint::Funnel => ([0.72, 0.45, 0.16], 0.5, 0.0),
        ShipPaint::FunnelTop => ([0.03, 0.03, 0.03], 0.6, 0.0),
        ShipPaint::Steel => ([0.12, 0.12, 0.13], 0.5, 0.6),
        ShipPaint::Tread => ([0.25, 0.2, 0.15], 0.7, 0.0),
        ShipPaint::Rail => ([0.45, 0.3, 0.18], 0.5, 0.0),
        ShipPaint::Panelling | ShipPaint::OakPanelling => ([0.45, 0.3, 0.17], 0.5, 0.0),
        ShipPaint::Pine => ([0.6, 0.47, 0.3], 0.6, 0.0),
        ShipPaint::Carpet => ([0.4, 0.08, 0.07], 0.95, 0.0),
        ShipPaint::FloorTile | ShipPaint::QuarryTile => ([0.55, 0.45, 0.38], 0.4, 0.0),
        ShipPaint::HoldWall | ShipPaint::HoldFloor | ShipPaint::HoldLining => {
            ([0.3, 0.26, 0.2], 0.85, 0.0)
        }
        ShipPaint::EngineFloor | ShipPaint::EngineWall => ([0.18, 0.18, 0.18], 0.6, 0.4),
        _ => ([0.8, 0.79, 0.74], 0.6, 0.0),
    };
    MaterialDesc {
        base_color: Vec4::new(rgb[0], rgb[1], rgb[2], 1.0),
        roughness: rough,
        metallic: metal,
        ..Default::default()
    }
}

/// Her stretches uploaded, a draw item for each paint of each, placed by `pose`: her open
/// faces in the open air, the faces looking into her inside and kept from the sea.
pub fn upload(r: &mut Renderer, built: &MeshBuilder, pose: Mat4) -> Vec<DrawItem> {
    let materials: Vec<MaterialHandle> = ShipPaint::ALL
        .iter()
        .map(|&p| r.add_material(&material(p)))
        .collect();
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
