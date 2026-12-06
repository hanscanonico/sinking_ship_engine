//! The water inside her (Unity's `InnerWater`), the water pouring through her openings and her
//! pockets' air (`InnerPours`, `PourPlan`, `PocketPlan`), per piece of her standing, made again
//! every frame from the levels drawn between two ticks — the CPU half: what comes out is plain
//! meshes in each piece's ship space (`WaterMeshes`), which `WaterGpu` rewrites into the
//! renderer (`Renderer::update_mesh`, ADR 0016) and draws under the piece.
//!
//! The look is a first step: Shoal has no transparent mesh pass (its sprites are cards), so her
//! water is opaque PBR, dark and glossy, in Unity's four paints (shallow, deep, a front's lip,
//! under a pocket — which glows the sea's light), and a pour is its unit sheet bent by its
//! throw on the CPU (Unity's `Pour.hlsl` vertex arc) in a pale water, its froth matte white.
//! What Unity's pour shader was told besides (strength as opacity, the streaks' scroll, the
//! room fragments are kept to) waits for a transparent pass. All on `LAYER_INSIDE |
//! LAYER_NO_SEA`, a pour out in the open air on `LAYER_OPEN_AIR`; none casts a shadow.

use super::plan::{SinkingPlan, WaterOf};
use crate::match_loop::Seen;
use crate::paints;
use drawing::inner_pours::{self, InnerPours, Placed, Shape};
use drawing::inner_water::{self, InnerWater};
use drawing::pocket_plan::PocketPlan;
use drawing::pour_plan::PourPlan;
use glam::{Mat4, Vec3, Vec4};
use shoal_render::{
    lumens_to_candela, DrawItem, LightKind, LocalLight, MaterialDesc, MaterialHandle, MeshData,
    MeshHandle, Renderer, Vertex, Wet, LAYER_INSIDE, LAYER_NO_SEA, LAYER_OPEN_AIR,
};
use sim::ticks::Ticks;
use std::sync::Arc;

/// The most of the match's time a frame's pours are aged by, in seconds (Unity's `MostPoured`):
/// a replay sought does not burst every bubble at once.
pub const MOST_POURED: f64 = 0.1;
/// The light cast up into the pocket the eye is in: its id, clear of her fires' (`gpu`).
pub const POCKET_LIGHT_ID: u64 = 1 << 42;

/// The world height of the sea's mean face (the ocean's `sea_level`).
pub const SEA_LEVEL: f32 = 0.0;

/// How wet an item of her body is (Unity's `HullWetness` and `DeckWetness`, as a first step):
/// what stands in the open air is soaked up to `hull::REACH` over the sea's face, the band
/// following her draft, her heel and her trim, a deck dipping under soaked with it; inside her
/// is dry (her water there is drawn). Not yet their memory: plating the sea leaves is dry at
/// once, not over `hull::DRY_SECONDS`.
pub fn sea_wet(layers: u32) -> Wet {
    if layers & LAYER_OPEN_AIR != 0 {
        Wet {
            amount: 1.0,
            below: SEA_LEVEL + drawing::wetness::hull::REACH as f32,
        }
    } else {
        Wet::DRY
    }
}

/// The meshes a pour's sheets are drawn in: a fall or froth, inside her or in the open air.
pub const POURS: usize = 4;
pub const FALL: usize = 0;
pub const FROTH: usize = 1;
/// Added to `FALL` or `FROTH` for a pour in the open air.
pub const OUTDOOR: usize = 2;

/// A piece's water and pours, as they keep themselves from frame to frame.
struct PieceWater {
    water: InnerWater,
    pours: InnerPours,
}

/// A piece's meshes as last made, in its ship space: its water's sheets a mesh per paint
/// (`inner_water::PAINTS`), its pours' sheets a mesh per kind (`POURS`).
#[derive(Default)]
pub struct WaterMeshes {
    pub sheets: Vec<MeshData>,
    pub pours: Vec<MeshData>,
}

/// Her water inside, per piece of her.
#[derive(Default)]
pub struct SinkingWater {
    pieces: Vec<Option<PieceWater>>,
    /// Per piece, its meshes as last made.
    pub meshes: Vec<WaterMeshes>,
    /// The pieces drawn this frame and each one's world matrix.
    pub drawn: Vec<(usize, Mat4)>,
    /// The light cast up into the pocket the eye is in, in the world, and its reach.
    pub pocket: Option<(Vec3, f32)>,
    /// The match's seconds last drawn, the pours aged from there.
    poured_at: Option<f64>,
}

impl SinkingWater {
    /// Each piece's water as her plan has it: none for a piece without a structure.
    pub fn of(plan: &SinkingPlan) -> SinkingWater {
        let pieces: Vec<Option<PieceWater>> = plan
            .waters
            .iter()
            .map(|of| of.as_ref().map(piece_water))
            .collect();
        SinkingWater {
            meshes: pieces.iter().map(|_| WaterMeshes::default()).collect(),
            pieces,
            ..Default::default()
        }
    }

    /// A frame: each piece standing's water at its cells' levels `alpha` of the way from `then`
    /// to `now`, on the piece as drawn (`matrices`, by piece), seen from `eye` (world).
    pub fn show(
        &mut self,
        then: &Seen,
        now: &Seen,
        alpha: f64,
        standing: &[i32],
        matrices: &[Mat4],
        eye: Vec3,
    ) {
        let tick = then.tick as f64 + alpha * (now.tick - then.tick) as f64;
        let seconds = tick * Ticks::SECONDS_PER_TICK;
        let poured = match self.poured_at {
            Some(at) if seconds < at - super::scene::SEEK => {
                for piece in self.pieces.iter_mut().flatten() {
                    piece.pours.clear();
                }
                0.0
            }
            Some(at) => (seconds - at).clamp(0.0, MOST_POURED),
            None => 0.0,
        };
        self.poured_at = Some(seconds);
        self.drawn.clear();
        self.pocket = None;
        for &piece in standing {
            let index = piece.max(0) as usize;
            let (Some(Some(water)), Some(&matrix)) =
                (self.pieces.get_mut(index), matrices.get(index))
            else {
                continue;
            };
            let piece_then = then.pose.of_piece(piece);
            let piece_now = now.pose.of_piece(piece);
            if piece_now.levels.is_empty() {
                continue;
            }
            let levels: Vec<f64> = piece_now
                .levels
                .iter()
                .enumerate()
                .map(|(cell, &level)| {
                    let before = piece_then.levels.get(cell).copied().unwrap_or(level);
                    before + (level - before) * alpha
                })
                .collect();
            let to_ship = matrix.inverse();
            let up = sim_of(to_ship.transform_vector3(Vec3::Y).normalize_or(Vec3::Y));
            let rise = matrix.w_axis.y as f64;
            let seen = sim_of(to_ship.transform_point3(eye));
            water.water.show(
                &levels,
                up,
                rise,
                Some(&piece_now),
                Some(&piece_then),
                alpha,
                seconds,
                Some(seen),
            );
            water
                .pours
                .show(&levels, &piece_then, &piece_now, up, rise, poured as f32);

            let meshes = &mut self.meshes[index];
            let (vertices, parts) = water.water.mesh().to_mesh();
            split(bytemuck::cast_slice(&vertices), &parts, &mut meshes.sheets);
            pour_meshes(&water.pours.pours().placed, &mut meshes.pours);
            if self.pocket.is_none() {
                if let Some((at, reach)) = water.pours.light_pocket(seen) {
                    self.pocket = Some((matrix.transform_point3(glam_of(at)), reach as f32));
                }
            }
            self.drawn.push((index, matrix));
        }
    }

    /// The light cast up into the pocket the eye is in, as Shoal's (InnerPours' client glue):
    /// the sea's colour, on `LAYER_INSIDE`, no shadow.
    pub fn pocket_light(&self) -> Option<LocalLight> {
        let (position, range) = self.pocket?;
        Some(LocalLight {
            id: POCKET_LIGHT_ID,
            kind: LightKind::Point,
            position,
            direction: Vec3::NEG_Y,
            color: Vec3::from(inner_pours::POCKET_COLOUR),
            intensity: lumens_to_candela(inner_pours::POCKET_LUMENS),
            range,
            radius: 0.5,
            shadow: None,
            layers: LAYER_INSIDE,
        })
    }
}

fn piece_water(of: &WaterOf) -> PieceWater {
    let structure = Arc::clone(of.layout.structure.as_ref().expect("a structure"));
    PieceWater {
        water: InnerWater::new(Arc::clone(&structure), Some(Arc::clone(&of.shell))),
        pours: InnerPours::new(
            PourPlan::new(
                Arc::clone(&structure),
                &of.passages,
                &of.failing,
                Some(&of.layout),
            ),
            Some(PocketPlan::new(
                structure,
                of.passages.clone(),
                of.failing.clone(),
            )),
        ),
    }
}

/// One set of corners and an index list per paint as a mesh per paint, each holding only the
/// corners its triangles use (renumbered in the order first used). `out` is reused.
pub fn split(vertices: &[Vertex], parts: &[Vec<u32>], out: &mut Vec<MeshData>) {
    out.resize_with(parts.len(), MeshData::default);
    let mut renumbered = vec![u32::MAX; vertices.len()];
    for (part, mesh) in parts.iter().zip(out.iter_mut()) {
        mesh.vertices.clear();
        mesh.indices.clear();
        renumbered.fill(u32::MAX);
        for &corner in part {
            let slot = &mut renumbered[corner as usize];
            if *slot == u32::MAX {
                *slot = mesh.vertices.len() as u32;
                mesh.vertices.push(vertices[corner as usize]);
            }
            mesh.indices.push(*slot);
        }
    }
}

/// A frame's pours as meshes in her ship space, by `FALL`/`FROTH` (+ `OUTDOOR`): each placed
/// sheet's unit mesh turned, scaled and set where it hangs, a fall bent out by its throw
/// (`Pour.hlsl`: the throw times the square root of how far down it the corner is) and drawn
/// from both faces.
pub fn pour_meshes(placed: &[Placed], out: &mut Vec<MeshData>) {
    out.resize_with(POURS, MeshData::default);
    for mesh in out.iter_mut() {
        mesh.vertices.clear();
        mesh.indices.clear();
    }
    let (fall_corners, fall_uv, fall_triangles) = inner_pours::fall();
    let (patch_corners, patch_uv, patch_triangles) = inner_pours::patch();
    for sheet in placed {
        let kind = match sheet.shape {
            Shape::Fall => FALL,
            Shape::Patch => FROTH,
        } + if sheet.outdoor { OUTDOOR } else { 0 };
        let mesh = &mut out[kind];
        let right = glam_of(sheet.right);
        let up = glam_of(sheet.up);
        let forward = glam_of(sheet.forward);
        let size = glam_of(sheet.size);
        let at = glam_of(sheet.at);
        let thrown = glam_of(sheet.thrown);
        let (corners, uvs, triangles, facing) = match sheet.shape {
            Shape::Fall => (&fall_corners, &fall_uv, &fall_triangles, -forward),
            Shape::Patch => (&patch_corners, &patch_uv, &patch_triangles, up),
        };
        let sides: &[f32] = if sheet.shape == Shape::Fall {
            &[1.0, -1.0]
        } else {
            &[1.0]
        };
        for &side in sides {
            let first = mesh.vertices.len() as u32;
            for (corner, uv) in corners.iter().zip(uvs.iter()) {
                let mut local = Vec3::from(*corner);
                if sheet.shape == Shape::Fall {
                    local += thrown * uv[1].clamp(0.0, 1.0).sqrt();
                }
                let point = at
                    + right * (local.x * size.x)
                    + up * (local.y * size.y)
                    + forward * (local.z * size.z);
                mesh.vertices.push(Vertex {
                    pos: point.into(),
                    normal: (facing * side).into(),
                    tangent: Vec4::new(right.x, right.y, right.z, side).into(),
                    uv: *uv,
                });
            }
            for triangle in triangles.as_chunks::<3>().0 {
                let [a, b, c] = [triangle[0], triangle[1], triangle[2]].map(|i| first + i);
                if side > 0.0 {
                    mesh.indices.extend_from_slice(&[a, b, c]);
                } else {
                    mesh.indices.extend_from_slice(&[a, c, b]);
                }
            }
        }
    }
}

/// Her water's renderer half: a mesh per paint and per pour kind for each piece, made empty
/// at its first frame and rewritten every frame after; the looks made once.
pub struct WaterGpu {
    sheets: [MaterialHandle; inner_water::PAINTS],
    pours: [MaterialHandle; 2],
    meshes: Vec<Option<(Vec<MeshHandle>, Vec<MeshHandle>)>>,
}

impl WaterGpu {
    pub fn new(r: &mut Renderer) -> Self {
        let srgb = |[red, green, blue]: [f32; 3]| {
            Vec4::new(
                paints::linear(red),
                paints::linear(green),
                paints::linear(blue),
                1.0,
            )
        };
        let water = |r: &mut Renderer, colour: [f32; 3], roughness: f32, emissive: Vec3| {
            r.add_material(&MaterialDesc {
                base_color: srgb(colour),
                roughness,
                emissive,
                casts_shadow: false,
                ..Default::default()
            })
        };
        // Unity's InnerWaterShallow, InnerWater, InnerWaterLip (froth) and InnerWaterPocket
        // (1.5 nits of the sea's light), their alpha left out; smoothness 0.96 for the water.
        let pocket_glow = Vec3::from(inner_pours::POCKET_COLOUR) * 1.5;
        let sheets = [
            water(r, [0.06, 0.13, 0.12], 0.08, Vec3::ZERO),
            water(r, [0.03, 0.09, 0.085], 0.05, Vec3::ZERO),
            water(r, [0.7, 0.76, 0.76], 0.85, Vec3::ZERO),
            water(r, [0.03, 0.09, 0.09], 0.05, pocket_glow),
        ];
        // Pour.hlsl's water and foam halfway for a fall (streaked white in Unity), its foam for
        // the froth.
        let pours = [
            water(r, [0.48, 0.59, 0.6], 0.3, Vec3::ZERO),
            water(r, [0.85, 0.88, 0.88], 0.7, Vec3::ZERO),
        ];
        WaterGpu {
            sheets,
            pours,
            meshes: Vec::new(),
        }
    }

    /// The frame's water rewritten into the renderer and drawn: each piece drawn this frame's
    /// meshes under its matrix.
    pub fn draw(&mut self, r: &mut Renderer, water: &SinkingWater, out: &mut Vec<DrawItem>) {
        if self.meshes.len() < water.meshes.len() {
            self.meshes.resize_with(water.meshes.len(), || None);
        }
        for &(piece, matrix) in &water.drawn {
            let made = &water.meshes[piece];
            let (sheets, pours) = self.meshes[piece].get_or_insert_with(|| {
                let empty = MeshData::default();
                (
                    (0..inner_water::PAINTS)
                        .map(|_| r.add_mesh(&empty))
                        .collect(),
                    (0..POURS).map(|_| r.add_mesh(&empty)).collect(),
                )
            });
            for (paint, (&mesh, data)) in sheets.iter().zip(&made.sheets).enumerate() {
                r.update_mesh(mesh, data);
                if !data.indices.is_empty() {
                    out.push(
                        DrawItem::new(mesh, self.sheets[paint], matrix)
                            .with_layers(LAYER_INSIDE | LAYER_NO_SEA),
                    );
                }
            }
            for (kind, (&mesh, data)) in pours.iter().zip(&made.pours).enumerate() {
                r.update_mesh(mesh, data);
                if !data.indices.is_empty() {
                    let layers = if kind >= OUTDOOR {
                        LAYER_OPEN_AIR
                    } else {
                        LAYER_INSIDE | LAYER_NO_SEA
                    };
                    out.push(
                        DrawItem::new(mesh, self.pours[kind % OUTDOOR], matrix).with_layers(layers),
                    );
                }
            }
        }
    }

    /// Frees every mesh and look it made.
    pub fn free(&mut self, r: &mut Renderer) {
        for (sheets, pours) in self.meshes.drain(..).flatten() {
            for mesh in sheets.into_iter().chain(pours) {
                r.remove_mesh(mesh);
            }
        }
        for material in self.sheets.into_iter().chain(self.pours) {
            r.remove_material(material);
        }
    }
}

fn glam_of(v: sim::Vec3) -> Vec3 {
    Vec3::new(v.x as f32, v.y as f32, v.z as f32)
}

fn sim_of(v: Vec3) -> sim::Vec3 {
    sim::Vec3::new(v.x as f64, v.y as f64, v.z as f64)
}
