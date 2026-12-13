//! Her body as C1's ShipDrawing makes it; faces into her kept from the sea (ADR 0004).

use drawing::{MeshBuilder, ShipPaint};
use glam::Mat4;
use shoal_render::{
    DrawItem, LodMaking, MaterialHandle, MeshHandle, MeshLevels, Renderer, Vertex, LAYER_INSIDE,
    LAYER_NO_SEA, LAYER_OPEN_AIR,
};
use sim::ship_layout::ShipLayout;
use std::sync::Arc;

/// Metres.
const STRETCH_ALONG: f32 = 16.0;
const STRETCH_UP: f32 = 6.0;

/// All but what the model kit draws (`fitted`, `says`), gathered on every core.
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

/// What the families take from her body, the kit holding every one (the test holds it to that).
pub fn says() -> drawing::kit_says::KitSays {
    drawing::kit_says::KitSays::of(Some(&drawing::fittings::EveryPart))
}

/// `materials` from `paints::ship_materials`, in `ShipPaint`'s order.
pub fn upload_painted(
    r: &mut Renderer,
    built: &MeshBuilder,
    pose: Mat4,
    materials: &[MaterialHandle],
) -> Vec<DrawItem> {
    upload_chunked(r, &chunked(built), pose, materials)
}

/// Cut into stretches, the slow part of an upload, so it can be done off the window thread.
#[derive(Default)]
pub struct Chunked(Vec<(Vec<Stretch>, u32)>);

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

    /// A mesh to each paint.
    fn upload(&self, r: &mut Renderer) -> Vec<MeshHandle> {
        match &self.levels {
            Some(levels) => r.add_mesh_parts_made(self.corners(), &self.parts(), levels),
            None => r.add_mesh_parts(self.corners(), &self.parts()),
        }
    }
}

/// Each stretch's levels left to its upload.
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

/// Levels made ahead as `Renderer::lod_making` would, so the upload is the upload alone (ADR 0085).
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

/// A few stretches a frame, so no one frame waits on the whole of a hull's upload.
pub struct Uploading {
    chunked: Chunked,
    part: usize,
    chunk: usize,
    pub items: Vec<DrawItem>,
}

/// Freed on a thread of its own: the Titanic's largest piece takes 22 ms to free.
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

    pub fn take_items(&mut self) -> Vec<DrawItem> {
        std::mem::take(&mut self.items)
    }

    /// About `budget` bytes, at least one stretch; true once every stretch is up.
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
