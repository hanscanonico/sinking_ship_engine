//! Her rooms bursting in her walls' own paints: sides bowed, then torn, and what flies (ADR 0322).

use crate::her_frame::Placed;
use drawing::burst_look::{self, BurstLook, Bursting, Felt};
use drawing::burst_skin::Skin;
use drawing::{MeshBuilder, ShipPaint};
use glam::{Mat4, Vec3};
use shoal_render::{
    DrawItem, MaterialHandle, MeshHandle, Renderer, Vertex, LAYER_INSIDE, LAYER_NO_SEA,
    LAYER_OPEN_AIR,
};
use sim::ship_layout::ShipLayout;

const SHARD_KINDS: usize = 3;
/// Metres a wall moves before its mesh is written again.
const MOVES: f32 = 0.0004;

/// Every wall of hers that may bow, copied off `built` as she is dressed.
pub fn skins(layout: &ShipLayout, built: &MeshBuilder) -> Vec<Skin> {
    let places = burst_look::places(layout);
    let skins: Vec<Skin> = places.iter().filter_map(|at| Skin::of(built, at)).collect();
    log::info!(
        "{} of her {} walls that may burst copied to bow",
        skins.len(),
        places.len()
    );
    skins
}

/// Seconds of the match between two frames past which it was sought, not played.
const SOUGHT: f64 = 1.0;

/// What an eye aboard feels of them, frame by frame.
#[derive(Default)]
pub struct Feeling {
    seconds: Option<f64>,
}

impl Feeling {
    /// Since the last frame, its blow's way in the world; nothing while the match stands still.
    pub fn felt(&mut self, at: &Placed, eye: Vec3) -> Felt {
        let bursting = at.bursting();
        let now = bursting.seconds;
        let Some(last) = self.seconds.replace(now) else {
            return Felt::default();
        };
        if !(0.0..SOUGHT).contains(&(now - last)) || now == last {
            return Felt::default();
        }
        let ship = at.aboard(eye);
        let aboard = ship.inverse().transform_point3(eye);
        let felt = burst_look::felt(bursting.looks, aboard, last, now);
        Felt {
            way: ship.transform_vector3(felt.way),
            ..felt
        }
    }
}

struct Bowed {
    /// One to a sheet of its skin.
    meshes: Vec<MeshHandle>,
    stands: (f32, bool),
}

pub struct Bursts {
    skins: Vec<(Skin, Option<Bowed>)>,
    shards: Vec<MeshHandle>,
    rivet: MeshHandle,
}

impl Bursts {
    pub fn new(r: &mut Renderer, skins: Vec<Skin>) -> Bursts {
        let mut upload = |built: &MeshBuilder| {
            let (vertices, triangles) = built.to_mesh();
            r.add_mesh_slices(bytemuck::cast_slice(&vertices), &triangles[0])
        };
        let shards = (0..SHARD_KINDS)
            .map(|kind| upload(&burst_look::shard_mesh(kind)))
            .collect();
        let mut head = MeshBuilder::new(1);
        head.cuboid(0, Vec3::splat(-0.5), Vec3::splat(0.5));
        Bursts {
            skins: skins.into_iter().map(|skin| (skin, None)).collect(),
            shards,
            rivet: upload(&head),
        }
    }

    /// Before her frame: each wall straining or torn stands as it does at this moment.
    pub fn stand(&mut self, r: &mut Renderer, bursting: &Bursting) {
        for (skin, bowed) in &mut self.skins {
            let look = bursting.looks.iter().find(|look| look.name == skin.name);
            let Some(stands) = look.and_then(|look| look.stands(bursting.seconds)) else {
                for mesh in bowed.take().into_iter().flat_map(|bowed| bowed.meshes) {
                    r.remove_mesh(mesh);
                }
                continue;
            };
            let still = bowed.as_ref().is_some_and(|bowed| {
                bowed.stands.1 == stands.1 && (bowed.stands.0 - stands.0).abs() < MOVES
            });
            if still {
                continue;
            }
            let bowed = bowed.get_or_insert_with(|| Bowed {
                meshes: (skin.sheets.iter())
                    .map(|_| r.add_mesh_slices(&[], &[]))
                    .collect(),
                stands,
            });
            bowed.stands = stands;
            for (sheet, &mesh) in skin.sheets.iter().zip(&bowed.meshes) {
                let corners = skin.bowed(sheet, stands.0);
                let corners: &[Vertex] = bytemuck::cast_slice(&corners);
                let triangles = if stands.1 { &sheet.torn } else { &sheet.whole };
                r.update_mesh_slices(mesh, corners, triangles);
            }
        }
    }

    /// `paints` in `ShipPaint`'s order; `piece`: the piece of her `x` along her lies on.
    pub fn drawn(
        &self,
        bursting: &Bursting,
        paints: &[MaterialHandle],
        piece: impl Fn(f32) -> Mat4,
        items: &mut Vec<DrawItem>,
    ) {
        let steel = paints[ShipPaint::Steel.index()];
        for look in bursting.looks {
            if bursting.seconds < look.warned {
                continue;
            }
            let on = piece(look.x as f32);
            let layers = layers(look);
            let mut put = |mesh: MeshHandle, material: MaterialHandle, at: Mat4| {
                items.push(DrawItem::new(mesh, material, at).with_layers(layers));
            };
            let own = self.skins.iter().find(|(skin, _)| skin.name == look.name);
            let mut wall = steel;
            if let Some((skin, bowed)) = own {
                let sheets = skin.sheets.iter();
                let most = sheets.max_by_key(|sheet| sheet.whole.len());
                wall = most.map_or(steel, |sheet| paints[sheet.paint]);
                let meshes = bowed.iter().flat_map(|bowed| &bowed.meshes);
                for (sheet, &mesh) in skin.sheets.iter().zip(meshes) {
                    put(mesh, paints[sheet.paint], on);
                }
            }
            for shard in look.rivets(bursting.seconds) {
                put(self.rivet, steel, on * shard);
            }
            if let Some(since) = look.since(bursting.seconds) {
                for (index, shard) in look.shards(since).enumerate() {
                    let paint = if index % 3 == 0 { steel } else { wall };
                    put(self.shards[index % SHARD_KINDS], paint, on * shard);
                }
            }
        }
    }

    pub fn free(self, r: &mut Renderer) {
        let bowed = self.skins.into_iter().filter_map(|(_, bowed)| bowed);
        let meshes = bowed.flat_map(|bowed| bowed.meshes);
        for mesh in meshes.chain(self.shards).chain([self.rivet]) {
            r.remove_mesh(mesh);
        }
    }
}

/// As her body's faces there are drawn.
fn layers(look: &BurstLook) -> u32 {
    if look.inside {
        LAYER_INSIDE | LAYER_NO_SEA
    } else {
        LAYER_OPEN_AIR
    }
}
