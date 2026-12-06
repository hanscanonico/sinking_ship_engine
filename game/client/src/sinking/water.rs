//! The water inside her (Unity's `InnerWater`), the water pouring through her openings and her
//! pockets' air (`InnerPours`, `PourPlan`, `PocketPlan`), per piece of her standing, made again
//! on a thread of its own from the levels drawn between two ticks — the CPU half: what comes out is plain
//! meshes in each piece's ship space (`WaterMeshes`), which `WaterGpu` rewrites into the
//! renderer (`Renderer::update_mesh`, ADR 0016) and draws under the piece.
//!
//! Her water's sheets, shallow and deep alike, are see-through water (`Surface::Water`, ADR
//! 0028): the floor, her furniture and the legs standing in it are seen through it, bent by its
//! ripples and lost green-blue the deeper they lie (`INNER_WATER`); under a pocket it glows
//! faintly with the sea's light besides. A front's lip of white water stays opaque, as does a
//! pour: its unit sheet bent by its throw on the CPU (Unity's `Pour.hlsl` vertex arc) in a pale
//! water, its froth matte white. What Unity's pour shader was told besides (strength as
//! opacity, the streaks' scroll, the room fragments are kept to) is not drawn. All on
//! `LAYER_INSIDE | LAYER_NO_SEA`, a pour out in the open air on `LAYER_OPEN_AIR`; none casts a
//! shadow.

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
    MeshHandle, Renderer, Surface, Vertex, Water, Wet, LAYER_INSIDE, LAYER_NO_SEA, LAYER_OPEN_AIR,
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

/// Her water inside: the sea come in through her plating, murky North-Atlantic green-blue
/// (`Water::MURKY`), its still face as smooth as Unity's (smoothness 0.96).
pub const INNER_WATER: Water = Water::MURKY;
pub const INNER_WATER_ROUGHNESS: f32 = 0.04;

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

/// One piece's part of a build: its cells' levels drawn and the piece as it stands.
struct PieceJob {
    index: usize,
    levels: Vec<f64>,
    up: sim::Vec3,
    rise: f64,
    then: Arc<sim::ship_pose::ShipPose>,
    now: Arc<sim::ship_pose::ShipPose>,
    alpha: f64,
    /// The eye in the piece's ship space.
    seen: sim::Vec3,
}

/// A frame's water to make: the pieces standing, at the match's seconds, the pours aged by
/// `poured` (or cleared first, a replay sought back).
struct Job {
    pieces: Vec<PieceJob>,
    seconds: f64,
    poured: f32,
    clear_pours: bool,
}

/// What a build made: each piece's meshes, and the pocket the eye is in (its piece, its point
/// in that piece's ship space, its reach).
struct Built {
    meshes: Vec<(usize, WaterMeshes)>,
    pocket: Option<(usize, sim::Vec3, f64)>,
}

/// Where her water is made: on a thread of its own (the game: a Titanic's flooded cells take
/// milliseconds to sheet, too long for a frame), or in turn on the caller's (the tests).
enum Builder {
    InTurn(Vec<Option<PieceWater>>),
    Aside {
        jobs: std::sync::mpsc::Sender<Job>,
        built: std::sync::mpsc::Receiver<Built>,
        /// A job sent and not yet built: none is sent until it is.
        busy: bool,
    },
}

impl Builder {
    /// A thread of its own making the jobs sent it, the newest first: one waiting behind
    /// another is dropped for it. It ends when the water is dropped.
    fn aside(mut pieces: Vec<Option<PieceWater>>) -> Builder {
        let (jobs, inbox) = std::sync::mpsc::channel::<Job>();
        let (outbox, built) = std::sync::mpsc::channel();
        let _ = std::thread::Builder::new()
            .name("her water".into())
            .spawn(move || {
                while let Ok(mut job) = inbox.recv() {
                    while let Ok(newer) = inbox.try_recv() {
                        job = newer;
                    }
                    if outbox.send(build(&mut pieces, job)).is_err() {
                        break;
                    }
                }
            });
        Builder::Aside {
            jobs,
            built,
            busy: false,
        }
    }
}

/// Makes a frame's water: what `SinkingWater::show` did on the window thread before.
fn build(pieces: &mut [Option<PieceWater>], job: Job) -> Built {
    if job.clear_pours {
        for piece in pieces.iter_mut().flatten() {
            piece.pours.clear();
        }
    }
    let mut built = Built {
        meshes: Vec::with_capacity(job.pieces.len()),
        pocket: None,
    };
    for piece in job.pieces {
        let Some(Some(water)) = pieces.get_mut(piece.index) else {
            continue;
        };
        water.water.show(
            &piece.levels,
            piece.up,
            piece.rise,
            Some(&piece.now),
            Some(&piece.then),
            piece.alpha,
            job.seconds,
            Some(piece.seen),
        );
        water.pours.show(
            &piece.levels,
            &piece.then,
            &piece.now,
            piece.up,
            piece.rise,
            job.poured,
        );
        let mut meshes = WaterMeshes::default();
        let (vertices, parts) = water.water.mesh().to_mesh();
        split(bytemuck::cast_slice(&vertices), &parts, &mut meshes.sheets);
        pour_meshes(&water.pours.pours().placed, &mut meshes.pours);
        if built.pocket.is_none() {
            if let Some((at, reach)) = water.pours.light_pocket(piece.seen) {
                built.pocket = Some((piece.index, at, reach));
            }
        }
        built.meshes.push((piece.index, meshes));
    }
    built
}

/// Her water inside, per piece of her.
#[derive(Default)]
pub struct SinkingWater {
    builder: Option<Builder>,
    /// Per piece, whether it has water of its own (a structure).
    has: Vec<bool>,
    /// Per piece, its meshes as last made.
    pub meshes: Vec<WaterMeshes>,
    /// How many builds have come back: the GPU rewrites the meshes when it moves.
    pub made: u64,
    /// The pieces drawn this frame and each one's world matrix.
    pub drawn: Vec<(usize, Mat4)>,
    /// The light cast up into the pocket the eye is in, in the world, and its reach.
    pub pocket: Option<(Vec3, f32)>,
    /// The pocket as last built: its piece, its point in that piece's ship space, its reach.
    pocket_in: Option<(usize, sim::Vec3, f64)>,
    /// The match's seconds last drawn, the pours aged from there.
    poured_at: Option<f64>,
}

impl SinkingWater {
    /// Each piece's water as her plan has it: none for a piece without a structure. Made on a
    /// thread of its own, but in the tests.
    pub fn of(plan: &SinkingPlan) -> SinkingWater {
        let pieces: Vec<Option<PieceWater>> = plan
            .waters
            .iter()
            .map(|of| of.as_ref().map(piece_water))
            .collect();
        let has = pieces.iter().map(Option::is_some).collect();
        let meshes = pieces.iter().map(|_| WaterMeshes::default()).collect();
        let builder = if cfg!(test) {
            Builder::InTurn(pieces)
        } else {
            Builder::aside(pieces)
        };
        SinkingWater {
            builder: Some(builder),
            has,
            meshes,
            ..Default::default()
        }
    }

    /// Whether a build is wanted and none has come back yet (a shot waits for it).
    pub fn waiting(&self) -> bool {
        self.made == 0 && self.has.iter().any(|&has| has) && !self.drawn.is_empty()
    }

    /// A frame: each piece standing's water at its cells' levels `alpha` of the way from `then`
    /// to `now`, on the piece as drawn (`matrices`, by piece), seen from `eye` (world). The
    /// meshes drawn are the last build's: on its thread, a build or two behind the frame.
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
        let (poured, clear_pours) = match self.poured_at {
            Some(at) if seconds < at - super::scene::SEEK => (0.0, true),
            Some(at) => ((seconds - at).clamp(0.0, MOST_POURED), false),
            None => (0.0, false),
        };
        self.drawn.clear();
        let mut job = Job {
            pieces: Vec::new(),
            seconds,
            poured: poured as f32,
            clear_pours,
        };
        for &piece in standing {
            let index = piece.max(0) as usize;
            let (Some(true), Some(&matrix)) = (self.has.get(index).copied(), matrices.get(index))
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
            job.pieces.push(PieceJob {
                index,
                levels,
                up: sim_of(to_ship.transform_vector3(Vec3::Y).normalize_or(Vec3::Y)),
                rise: matrix.w_axis.y as f64,
                then: piece_then,
                now: piece_now,
                alpha,
                seen: sim_of(to_ship.transform_point3(eye)),
            });
            self.drawn.push((index, matrix));
        }

        // Sent only when the last has come back: the pours are aged from the seconds sent.
        let mut came = Vec::new();
        let sent = match self.builder.as_mut() {
            Some(Builder::InTurn(pieces)) => {
                came.push(build(pieces, job));
                true
            }
            Some(Builder::Aside { jobs, built, busy }) => {
                while let Ok(done) = built.try_recv() {
                    came.push(done);
                    *busy = false;
                }
                let send = !*busy && !job.pieces.is_empty();
                if send && jobs.send(job).is_ok() {
                    *busy = true;
                    true
                } else {
                    false
                }
            }
            None => false,
        };
        if sent {
            self.poured_at = Some(seconds);
        }
        for done in came {
            for (index, meshes) in done.meshes {
                if let Some(slot) = self.meshes.get_mut(index) {
                    *slot = meshes;
                }
            }
            self.pocket_in = done.pocket;
            self.made += 1;
        }
        self.pocket = self.pocket_in.and_then(|(piece, at, reach)| {
            let matrix = matrices.get(piece)?;
            Some((matrix.transform_point3(glam_of(at)), reach as f32))
        });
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
    /// The water's builds already rewritten into the meshes (`SinkingWater::made`).
    uploaded: u64,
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
        // Shallow and deep are the same see-through water (how deep it is shows through it),
        // a material each so each is freed once; under a pocket it glows besides with 1.5 nits
        // of the sea's light (Unity's InnerWaterPocket); a front's lip is Unity's
        // InnerWaterLip, opaque froth.
        let see_through = |r: &mut Renderer, emissive: Vec3| {
            r.add_material(&MaterialDesc {
                roughness: INNER_WATER_ROUGHNESS,
                emissive,
                casts_shadow: false,
                surface: Surface::Water(INNER_WATER),
                ..Default::default()
            })
        };
        let pocket_glow = Vec3::from(inner_pours::POCKET_COLOUR) * 1.5;
        let sheets = [
            see_through(r, Vec3::ZERO),
            see_through(r, Vec3::ZERO),
            water(r, [0.7, 0.76, 0.76], 0.85, Vec3::ZERO),
            see_through(r, pocket_glow),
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
            uploaded: 0,
        }
    }

    /// The frame's water rewritten into the renderer and drawn: each piece drawn this frame's
    /// meshes under its matrix.
    pub fn draw(&mut self, r: &mut Renderer, water: &SinkingWater, out: &mut Vec<DrawItem>) {
        if self.meshes.len() < water.meshes.len() {
            self.meshes.resize_with(water.meshes.len(), || None);
        }
        // Rewritten when a build has come back since the last frame (or a piece is new).
        let built = water.made != self.uploaded;
        self.uploaded = water.made;
        for &(piece, matrix) in &water.drawn {
            let made = &water.meshes[piece];
            let fresh = built || self.meshes[piece].is_none();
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
                if fresh {
                    r.update_mesh(mesh, data);
                }
                if !data.indices.is_empty() {
                    out.push(
                        DrawItem::new(mesh, self.sheets[paint], matrix)
                            .with_layers(LAYER_INSIDE | LAYER_NO_SEA),
                    );
                }
            }
            for (kind, (&mesh, data)) in pours.iter().zip(&made.pours).enumerate() {
                if fresh {
                    r.update_mesh(mesh, data);
                }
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
