//! A ship drawn as her data declares her, before her drawing proper (C1) lands: her decks as
//! slabs, her blockers as boxes and cylinders, and her shell lofted by `hull_drawing`. Every
//! face goes through `MeshBuilder` and comes out as stretches of her, each uploaded as one
//! set of corners with a part per paint.

use drawing::{MeshBuilder, ShipPaint};
use glam::{Mat4, Vec3, Vec4};
use shoal_render::{DrawItem, MaterialDesc, MaterialHandle, Renderer, Vertex};
use sim::ship_blocker::BlockerShape;
use sim::ship_layout::ShipLayout;

/// How long and how high a stretch of her is, in metres.
const STRETCH_ALONG: f32 = 16.0;
const STRETCH_UP: f32 = 6.0;

/// Her faces, gathered.
pub fn build(layout: &ShipLayout) -> MeshBuilder {
    let mut b = MeshBuilder::new(ShipPaint::COUNT);
    let deck = layout.deck_thickness.max(0.1) as f32;
    for p in &layout.platforms {
        let low = Vec3::new(
            p.area.position.x as f32,
            p.height as f32 - deck,
            p.area.position.y as f32,
        );
        let end = p.area.end();
        let high = Vec3::new(end.x as f32, p.height as f32, end.y as f32);
        b.box_topped(
            ShipPaint::Ceiling.index(),
            ShipPaint::Deck.index(),
            low,
            high,
        );
    }
    for k in &layout.blockers {
        let (bottom, top) = (k.bottom as f32, k.top as f32);
        match k.shape {
            BlockerShape::Box => {
                let end = k.area.end();
                b.cuboid(
                    ShipPaint::House.index(),
                    Vec3::new(k.area.position.x as f32, bottom, k.area.position.y as f32),
                    Vec3::new(end.x as f32, top, end.y as f32),
                );
            }
            BlockerShape::Cylinder => {
                let foot = Vec3::new(k.centre.x as f32, bottom, k.centre.y as f32);
                b.cylinder(
                    ShipPaint::Funnel.index(),
                    foot,
                    k.radius as f32,
                    top - bottom,
                    24,
                    false,
                );
            }
        }
    }
    // Her shell as her drawing lofts it (C1's HullShape and HullDrawing).
    if layout.structure.is_some() {
        let shape = drawing::hull_shape::HullShape::of(layout);
        drawing::hull_drawing::draw(&mut b, layout, &shape);
    }
    b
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
        _ => ([0.8, 0.79, 0.74], 0.6, 0.0),
    };
    MaterialDesc {
        base_color: Vec4::new(rgb[0], rgb[1], rgb[2], 1.0),
        roughness: rough,
        metallic: metal,
        ..Default::default()
    }
}

/// Her stretches uploaded, a draw item for each paint of each, placed by `pose`.
pub fn upload(r: &mut Renderer, built: &MeshBuilder, pose: Mat4) -> Vec<DrawItem> {
    let materials: Vec<MaterialHandle> = ShipPaint::ALL
        .iter()
        .map(|&p| r.add_material(&material(p)))
        .collect();
    let mut items = Vec::new();
    for chunk in built.to_chunks(STRETCH_ALONG, STRETCH_UP) {
        let vertices: &[Vertex] = bytemuck::cast_slice(&chunk.vertices);
        let parts: Vec<&[u32]> = chunk.paints.iter().map(|(_, t)| t.as_slice()).collect();
        let handles = r.add_mesh_parts(vertices, &parts);
        for ((paint, _), mesh) in chunk.paints.iter().zip(handles) {
            items.push(DrawItem::new(mesh, materials[*paint], pose));
        }
    }
    items
}
