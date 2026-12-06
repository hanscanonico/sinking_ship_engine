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

/// Her faces, gathered on every core: all but what the model kit draws (`fitted`, `says`) —
/// her stairs and their flights' side rails, her boats, vents, gear, the boxes her furniture,
/// her open decks' fittings and her machinery stand in.
pub fn build(layout: &Arc<ShipLayout>) -> MeshBuilder {
    let says = says();
    drawing::bodywork::Bodywork::of(
        layout,
        None,
        says.stairs,
        says.boats,
        says.vents,
        says.furnished(layout).as_ref(),
        None,
        &drawing::bodywork::threads,
    )
    .builder()
}

/// What her body leaves to the kit (`KitSays`): the game's kit has every family's models (the
/// test below holds it to that), so her body is worked out before the kit is read, and on
/// threads of its own (her sinking's pieces). Drawn as boxes as well as models, her flights'
/// side rails stood as white slabs taller than a man down every open stair.
pub fn says() -> drawing::kit_says::KitSays {
    drawing::kit_says::KitSays::of(Some(&drawing::fittings::EveryPart))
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
    upload_chunked(r, &chunked(built), pose, materials)
}

/// A builder cut into the stretches it is drawn in, its open air's and its indoor's, ready to
/// upload: the cutting is the slow half of an upload, and may be done off the window thread.
pub struct Chunked(Vec<(Vec<drawing::mesh_builder::Chunk>, u32)>);

/// See [`Chunked`].
pub fn chunked(built: &MeshBuilder) -> Chunked {
    let parts = std::iter::once((built, LAYER_OPEN_AIR)).chain(
        built
            .indoor
            .as_deref()
            .map(|b| (b, LAYER_INSIDE | LAYER_NO_SEA)),
    );
    Chunked(
        parts
            .map(|(builder, layers)| (builder.to_chunks(STRETCH_ALONG, STRETCH_UP), layers))
            .collect(),
    )
}

/// A [`Chunked`] uploaded a few stretches a frame ([`Uploading::step`]), so no one frame
/// waits on the whole of a hull's upload.
pub struct Uploading {
    chunked: Chunked,
    part: usize,
    chunk: usize,
    /// What is uploaded so far.
    pub items: Vec<DrawItem>,
}

impl Uploading {
    pub fn new(chunked: Chunked) -> Uploading {
        Uploading {
            chunked,
            part: 0,
            chunk: 0,
            items: Vec::new(),
        }
    }

    /// Uploads stretches until about `budget` bytes of corners have gone up (always one at
    /// the least); whether every stretch now has.
    pub fn step(
        &mut self,
        r: &mut Renderer,
        pose: Mat4,
        materials: &[MaterialHandle],
        budget: usize,
    ) -> bool {
        let mut sent = 0;
        while let Some((chunks, layers)) = self.chunked.0.get(self.part) {
            let Some(chunk) = chunks.get(self.chunk) else {
                self.part += 1;
                self.chunk = 0;
                continue;
            };
            if sent > 0 && sent >= budget {
                return false;
            }
            self.chunk += 1;
            let vertices: &[Vertex] = bytemuck::cast_slice(&chunk.vertices);
            let parts: Vec<&[u32]> = chunk.paints.iter().map(|(_, t)| t.as_slice()).collect();
            sent += std::mem::size_of_val(vertices)
                + parts
                    .iter()
                    .map(|p| std::mem::size_of_val(*p))
                    .sum::<usize>();
            let handles = r.add_mesh_parts(vertices, &parts);
            for ((paint, _), mesh) in chunk.paints.iter().zip(handles) {
                self.items
                    .push(DrawItem::new(mesh, materials[*paint], pose).with_layers(*layers));
            }
        }
        true
    }
}

/// [`upload_painted`] of a builder already cut ([`chunked`]).
pub fn upload_chunked(
    r: &mut Renderer,
    chunked: &Chunked,
    pose: Mat4,
    materials: &[MaterialHandle],
) -> Vec<DrawItem> {
    debug_assert_eq!(materials.len(), ShipPaint::COUNT);
    let mut items = Vec::new();
    for (chunks, layers) in &chunked.0 {
        for chunk in chunks {
            let vertices: &[Vertex] = bytemuck::cast_slice(&chunk.vertices);
            let parts: Vec<&[u32]> = chunk.paints.iter().map(|(_, t)| t.as_slice()).collect();
            let handles = r.add_mesh_parts(vertices, &parts);
            for ((paint, _), mesh) in chunk.paints.iter().zip(handles) {
                items.push(DrawItem::new(mesh, materials[*paint], pose).with_layers(*layers));
            }
        }
    }
    items
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::kit::{models_dir, ModelKit};

    /// The game's kit has every family her body leaves to it (`says`): read off the kit itself,
    /// it says what her body is drawn by — her stairs and their side rails left to their models.
    #[test]
    fn her_body_leaves_to_the_kit_what_the_kit_has() {
        let kit = ModelKit::read(&models_dir()).expect("the models");
        let read = drawing::kit_says::KitSays::of(Some(&kit));
        assert_eq!(read, says());
        assert!(!read.stairs, "her stairs are the kit's");
        assert!(read.boats && read.vents && read.furniture && read.gear);
        assert!(read.decks && read.machinery);
    }
}
