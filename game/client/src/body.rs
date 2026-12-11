//! Her body as her drawing makes it (C1's ShipDrawing): shell, decks, houses, rooms, stairs, trim.
//! The faces looking into her are drawn on `LAYER_INSIDE | LAYER_NO_SEA` (ADR 0004): lit by her
//! lamps, not the sky, and never under the sea's face; one set of corners a stretch.

use drawing::{MeshBuilder, ShipPaint};
use glam::Mat4;
use shoal_render::{
    DrawItem, LodMaking, MaterialHandle, MeshHandle, MeshLevels, Renderer, Vertex, LAYER_INSIDE,
    LAYER_NO_SEA, LAYER_OPEN_AIR,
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
        drawing::ship_drawing::BodyScope {
            apart: None,
            stairs: says.stairs,
            boats: says.boats,
            vents: says.vents,
            furnished: says.furnished(layout).as_ref(),
        },
        None,
        &drawing::bodywork::threads,
    )
    .builder()
}

/// What her body leaves to the kit (`KitSays`): the kit has every family's models (the test below
/// holds it to that), so her body is worked out before the kit is read, on threads of its own.
pub fn says() -> drawing::kit_says::KitSays {
    drawing::kit_says::KitSays::of(Some(&drawing::fittings::EveryPart))
}

/// Her stretches uploaded, a draw item for each paint of each in its material of `materials`
/// (`paints::ship_materials`, in `ShipPaint`'s order), placed by `pose`: her open faces in the open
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
/// upload: the cutting and the levels of detail ([`chunked_with_levels`], ADR 0085) are the slow
/// part of an upload, and may be done off the window thread.
#[derive(Default)]
pub struct Chunked(Vec<(Vec<Stretch>, u32)>);

/// A stretch of her, and its paints' levels of detail where they are made already.
struct Stretch {
    chunk: drawing::mesh_builder::Chunk,
    levels: Option<MeshLevels>,
}

impl Stretch {
    fn corners(&self) -> &[Vertex] {
        bytemuck::cast_slice(&self.chunk.vertices)
    }

    fn parts(&self) -> Vec<&[u32]> {
        self.chunk
            .paints
            .iter()
            .map(|(_, t)| t.as_slice())
            .collect()
    }

    /// Uploaded, a mesh to each paint: the upload alone where its levels are made.
    fn upload(&self, r: &mut Renderer) -> Vec<MeshHandle> {
        match &self.levels {
            Some(levels) => r.add_mesh_parts_made(self.corners(), &self.parts(), levels),
            None => r.add_mesh_parts(self.corners(), &self.parts()),
        }
    }
}

/// See [`Chunked`]: the cutting alone, each stretch's levels left to its upload.
pub fn chunked(built: &MeshBuilder) -> Chunked {
    let parts = std::iter::once((built, LAYER_OPEN_AIR)).chain(
        built
            .indoor
            .as_deref()
            .map(|b| (b, LAYER_INSIDE | LAYER_NO_SEA)),
    );
    let stretches = |builder: &MeshBuilder| {
        builder
            .to_chunks(STRETCH_ALONG, STRETCH_UP)
            .into_iter()
            .map(|chunk| Stretch {
                chunk,
                levels: None,
            })
            .collect()
    };
    Chunked(
        parts
            .map(|(builder, layers)| (stretches(builder), layers))
            .collect(),
    )
}

/// [`chunked`], and each stretch's levels of detail made as a renderer making `making` makes
/// them (`Renderer::lod_making`), the stretches shared out by `spread`: its upload is then the
/// upload alone (ADR 0085).
pub fn chunked_with_levels(
    built: &MeshBuilder,
    making: LodMaking,
    spread: drawing::bodywork::Spread,
) -> Chunked {
    let mut cut = chunked(built);
    let made: Vec<std::sync::OnceLock<MeshLevels>> = {
        let stretches: Vec<&Stretch> = cut.0.iter().flat_map(|(s, _)| s).collect();
        let made: Vec<_> = stretches
            .iter()
            .map(|_| std::sync::OnceLock::new())
            .collect();
        spread(stretches.len(), &|k| {
            let stretch = stretches[k];
            let levels = MeshLevels::of(stretch.corners(), &stretch.parts(), making);
            made[k].get_or_init(|| levels);
        });
        made
    };
    let stretches = cut.0.iter_mut().flat_map(|(s, _)| s);
    for (stretch, levels) in stretches.zip(made) {
        stretch.levels = levels.into_inner();
    }
    cut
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

/// Its corners and their levels are freed on a thread of their own: a hull's piece is some
/// hundreds of megabytes in thousands of lists, 22 ms to free for the Titanic's largest.
impl Drop for Uploading {
    fn drop(&mut self) {
        let chunked = std::mem::take(&mut self.chunked);
        // Where no thread is to be had, the closure is dropped here, and they with it.
        let _ = std::thread::Builder::new()
            .name("freeing a body".into())
            .spawn(move || drop(chunked));
    }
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

    /// What is uploaded, taken: the items are left empty.
    pub fn take_items(&mut self) -> Vec<DrawItem> {
        std::mem::take(&mut self.items)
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
        while let Some((stretches, layers)) = self.chunked.0.get(self.part) {
            let Some(stretch) = stretches.get(self.chunk) else {
                self.part += 1;
                self.chunk = 0;
                continue;
            };
            if sent > 0 && sent >= budget {
                return false;
            }
            self.chunk += 1;
            sent += std::mem::size_of_val(stretch.corners())
                + stretch
                    .parts()
                    .iter()
                    .map(|p| std::mem::size_of_val(*p))
                    .sum::<usize>();
            let handles = stretch.upload(r);
            for ((paint, _), mesh) in stretch.chunk.paints.iter().zip(handles) {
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
    for (stretches, layers) in &chunked.0 {
        for stretch in stretches {
            let handles = stretch.upload(r);
            for ((paint, _), mesh) in stretch.chunk.paints.iter().zip(handles) {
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
