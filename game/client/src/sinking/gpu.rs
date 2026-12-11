//! The thin GPU side of her sinking: what `scene` and `bodies` work out, uploaded once, as it
//! comes or every frame, and a `Frame` made into draw items and lights. Layers as ADR 0004:
//! what looks into her on `LAYER_INSIDE | LAYER_NO_SEA`; her fires light only inside her.

use super::bodies::{Bodies, DeckMeshes};
use super::ice_look::ice_look;
use super::scene::Frame;
use super::water::{self, WaterGpu};
use crate::kit::Finishes;
use crate::{body, paints};
use drawing::fx_cue::Piece;
use drawing::paint::Finish;
use drawing::{gash_rents, MeshBuilder, ShipPaint};
use glam::{Mat4, Vec3, Vec4};
use shoal_jobs::Task;
use shoal_render::{
    lumens_to_candela, DrawItem, LightKind, LocalLight, LodMaking, MaterialDesc, MaterialHandle,
    MeshHandle, MeshLevels, Renderer, Vertex, LAYER_INSIDE, LAYER_NO_SEA, LAYER_OPEN_AIR,
};
use sim::bonus_kind::BonusKind;
use std::collections::HashMap;
use std::sync::Arc;

/// Her furnaces' lights' ids, clear of her lamps' (`lamps`) and her panes' (`daylight`).
pub const FIRST_FIRE_ID: u64 = 1 << 41;

/// How bright a warned deck blinks, in nits, and in what colour (StructureView's Flash).
pub const FLASH: Vec3 = Vec3::new(1.0, 0.2, 0.1);
pub const FLASH_GLOW: f32 = 40.0;

/// A small mesh of a builder's paints, each paint a part, and the material each part is drawn in.
type Parts = Vec<(MeshHandle, MaterialHandle)>;

/// A rent laid, its plating being shaped and its levels of detail made on a thread of their own.
struct RentMaking {
    slot: usize,
    layers: u32,
    task: Task<RentMade>,
}

/// A rent's corners, each paint's triangles over them (the paints with any), and their levels.
struct RentMade {
    vertices: Vec<drawing::DrawVertex>,
    kept: Vec<(usize, Vec<u32>)>,
    levels: MeshLevels,
}

/// A berg carved, with the levels of detail of its mesh and of each growler's (none for an
/// empty one), made off the window's thread (ADR 0085).
pub struct BergMade {
    berg: Arc<drawing::iceberg::Iceberg>,
    levels: Vec<Option<MeshLevels>>,
}

impl BergMade {
    /// Waits for `berg`'s carving and makes its meshes' levels, as a renderer making `making`
    /// does: for a thread of its own.
    pub fn of(berg: Arc<drawing::iceberg::Iceberg>, making: LodMaking) -> Self {
        let levels = |(vertices, indices): (&[drawing::DrawVertex], &[u32])| {
            (!indices.is_empty())
                .then(|| MeshLevels::of(bytemuck::cast_slice(vertices), &[indices], making))
        };
        let growlers = 0..berg.planner().floating().len();
        let levels = std::iter::once(levels(berg.berg_mesh()))
            .chain(growlers.map(|index| levels(berg.growler_mesh(index))))
            .collect();
        BergMade { berg, levels }
    }
}

/// A collapsing deck's items, each in her ship space (the frame places them).
struct DeckItems {
    rim: Vec<DrawItem>,
    shards: Vec<Vec<DrawItem>>,
    loose: Vec<DrawItem>,
    torn: Vec<DrawItem>,
}

/// Every mesh of funnels uploaded (casing, standing).
fn funnels_meshes(funnels: &[(Vec<DrawItem>, Vec<DrawItem>)]) -> Vec<shoal_render::MeshHandle> {
    let items = funnels
        .iter()
        .flat_map(|(casing, standing)| casing.iter().chain(standing));
    items.map(|item| item.mesh).collect()
}

/// Every mesh of a deck uploaded.
fn deck_meshes(deck: &DeckItems) -> Vec<shoal_render::MeshHandle> {
    let items = deck
        .rim
        .iter()
        .chain(deck.shards.iter().flatten())
        .chain(&deck.loose)
        .chain(&deck.torn);
    items.map(|item| item.mesh).collect()
}

/// About how many bytes of a body's corners and triangles go up in a frame: a hull's
/// upload, tens of megabytes, spread over frames instead of stalling one.
pub const UPLOAD_BUDGET: usize = 6 << 20;

pub struct SinkingGpu {
    paints: Vec<MaterialHandle>,
    flash: MaterialHandle,
    splinter: Parts,
    chunk: Parts,
    flotsam: [Parts; 4],
    /// A lifebuoy of hers (`loose_view::ring_mesh`), in its two paints; nothing for a ship
    /// with none.
    ring: Parts,
    /// Per kind of the match's bonuses, its look (`bonus_looks`); and the meshes uploaded for
    /// them, its own to free.
    bonuses: Vec<BonusLook>,
    bonus_meshes: Vec<MeshHandle>,
    /// A watertight door's leaf: a unit box in her steel paint (Unity's StructureView, where the
    /// kit has no sliding leaf of its own).
    leaf: Parts,
    lip: MaterialHandle,
    hole: MaterialHandle,
    /// Per rent slot, its parts and the layers it is drawn on.
    rents: Vec<Option<(Parts, u32)>>,
    /// Rents laid whose levels of detail are being made, oldest first: each is uploaded, in
    /// that order, once it is done (ADR 0085).
    rents_making: std::collections::VecDeque<RentMaking>,
    /// Per piece of her, its body's items once uploaded (in her ship space).
    bodies: Vec<Option<Vec<DrawItem>>>,
    decks: Vec<DeckItems>,
    /// Per falling funnel, its casing's items and its standing part's (in her ship space).
    funnels: Vec<(Vec<DrawItem>, Vec<DrawItem>)>,
    /// Meshes of a half-uploaded piece of bodies since replaced, freed at the next upload.
    stale: Vec<shoal_render::MeshHandle>,
    /// The bodies worked out, waiting to be uploaded a piece at a time.
    waiting: Option<Bodies>,
    /// The piece being uploaded, a few of its stretches a frame.
    piece_up: Option<(usize, body::Uploading)>,
    /// The waiting bodies' funnels and decks uploaded so far, one a frame: `funnels` and
    /// `decks` once every one is.
    funnels_up: Vec<(Vec<DrawItem>, Vec<DrawItem>)>,
    decks_up: Vec<DeckItems>,
    /// The berg's paint and its growlers' (`ice_look`).
    ice: MaterialHandle,
    growler_ice: MaterialHandle,
    berg: Option<(Parts, Vec<Parts>)>,
    /// Her water inside, her pours (`water`).
    pub water: WaterGpu,
    /// The looks of the debris and the wreckage, its own to free.
    own: Vec<MaterialHandle>,
}

impl SinkingGpu {
    /// The meshes and looks that need nothing of her plan: `paints` her paints' materials in
    /// `ShipPaint`'s order, `ring` her lifebuoys' size, `kinds` the match's bonus kinds and
    /// `finishes` the kit their models are drawn from, in her dressing's materials.
    pub fn new(
        r: &mut Renderer,
        paints: Vec<MaterialHandle>,
        ring: Option<(f32, f32)>,
        kinds: &[Arc<BonusKind>],
        finishes: Option<&Finishes>,
    ) -> Self {
        let plain = |r: &mut Renderer, paint: ShipPaint| {
            let [red, green, blue] = paints::look(paint).tint.map(paints::linear);
            r.add_material(&MaterialDesc {
                base_color: Vec4::new(red, green, blue, 1.0),
                roughness: 0.8,
                casts_shadow: false,
                ..Default::default()
            })
        };
        let tread = plain(r, ShipPaint::Tread);
        let deck = plain(r, ShipPaint::Deck);
        let white = r.add_material(&MaterialDesc {
            base_color: Vec4::new(0.85, 0.85, 0.82, 1.0),
            roughness: 0.6,
            casts_shadow: false,
            ..Default::default()
        });
        let red = r.add_material(&MaterialDesc {
            base_color: Vec4::new(0.6, 0.06, 0.04, 1.0),
            roughness: 0.6,
            casts_shadow: false,
            ..Default::default()
        });
        let steel = gash_rents::BARE_STEEL.map(paints::linear);
        let lip = r.add_material(&MaterialDesc {
            base_color: Vec4::new(steel[0], steel[1], steel[2], 1.0),
            metallic: 0.6,
            roughness: 0.55,
            emissive: Vec3::from(steel) * gash_rents::LIP_GLOW,
            casts_shadow: false,
            ..Default::default()
        });
        let sea = gash_rents::HOLE_SEA.map(paints::linear);
        let hole = r.add_material(&MaterialDesc {
            base_color: Vec4::new(sea[0], sea[1], sea[2], 1.0),
            roughness: 1.0 - gash_rents::HOLE_SMOOTHNESS,
            emissive: Vec3::from(sea) * gash_rents::HOLE_GLOW,
            casts_shadow: false,
            ..Default::default()
        });
        let flash = r.add_material(&MaterialDesc {
            base_color: Vec4::new(0.4, 0.3, 0.2, 1.0),
            roughness: 0.8,
            emissive: FLASH * FLASH_GLOW,
            ..Default::default()
        });
        let ice = r.add_material(&ice_look(false));
        let growler_ice = r.add_material(&ice_look(true));
        let splinter = upload(r, &drawing::deck_debris::DeckDebris::piece_mesh(), &[tread]);
        let chunk = upload(r, &drawing::deck_debris::DeckDebris::chunk_mesh(), &[deck]);
        let [plank, crate_, chair, belt] = drawing::flotsam::meshes();
        let flotsam = [
            upload(r, &plank, &[deck]),
            upload(r, &crate_, &[deck]),
            upload(r, &chair, &[deck]),
            upload(r, &belt, &[white, red]),
        ];
        // Unity's Lifebuoy and LifebuoyBand materials: sRGB, smoothness 0.35.
        let ring_paint = |r: &mut Renderer, colour: [f32; 3]| {
            let [red, green, blue] = colour.map(paints::linear);
            r.add_material(&MaterialDesc {
                base_color: Vec4::new(red, green, blue, 1.0),
                roughness: 0.65,
                ..Default::default()
            })
        };
        let ring_white = ring_paint(r, RING_WHITE);
        let ring_band = ring_paint(r, RING_BAND);
        let ring = ring.map_or_else(Vec::new, |(radius, tube)| {
            upload(r, &ring_builder(radius, tube), &[ring_white, ring_band])
        });
        // A bonus is its kind's mark, lit from within (Unity's LooseView: the mark as its base,
        // the mark in linear times BONUS_GLOW as its light).
        let bonus_coats: Vec<MaterialHandle> = kinds
            .iter()
            .map(|kind| {
                let mark =
                    [kind.mark.x, kind.mark.y, kind.mark.z].map(|c| paints::linear(c as f32));
                r.add_material(&MaterialDesc {
                    base_color: Vec4::new(mark[0], mark[1], mark[2], 1.0),
                    roughness: 0.5,
                    emissive: Vec3::from(mark) * drawing::loose_view::BONUS_GLOW,
                    ..Default::default()
                })
            })
            .collect();
        let (bonuses, bonus_meshes) = bonus_looks(r, kinds, &bonus_coats, finishes);
        let leaf = {
            let mut built = MeshBuilder::new(drawing::paint::ShipPaint::COUNT);
            built.cuboid(
                drawing::paint::ShipPaint::Steel as usize,
                Vec3::splat(-0.5),
                Vec3::splat(0.5),
            );
            upload(r, &built, &paints)
        };
        let mut own = vec![tread, deck, white, red, ring_white, ring_band];
        own.extend_from_slice(&bonus_coats);
        SinkingGpu {
            paints,
            flash,
            splinter,
            chunk,
            flotsam,
            ring,
            bonuses,
            bonus_meshes,
            leaf,
            lip,
            hole,
            rents: Vec::new(),
            rents_making: std::collections::VecDeque::new(),
            bodies: Vec::new(),
            decks: Vec::new(),
            funnels: Vec::new(),
            waiting: None,
            piece_up: None,
            funnels_up: Vec::new(),
            decks_up: Vec::new(),
            stale: Vec::new(),
            ice,
            growler_ice,
            berg: None,
            water: WaterGpu::new(r),
            own,
        }
    }

    /// Frees every mesh and look it made (not her paints, which it was given).
    pub fn free(&mut self, r: &mut Renderer) {
        let mut meshes: Vec<MeshHandle> = Vec::new();
        let parts = |meshes: &mut Vec<MeshHandle>, parts: &Parts| {
            meshes.extend(parts.iter().map(|&(mesh, _)| mesh));
        };
        let items = |meshes: &mut Vec<MeshHandle>, items: &[DrawItem]| {
            meshes.extend(items.iter().map(|item| item.mesh));
        };
        parts(&mut meshes, &self.splinter);
        parts(&mut meshes, &self.chunk);
        for each in &self.flotsam {
            parts(&mut meshes, each);
        }
        parts(&mut meshes, &self.ring);
        parts(&mut meshes, &self.leaf);
        meshes.append(&mut self.bonus_meshes);
        self.bonuses.clear();
        for (each, _) in self.rents.drain(..).flatten() {
            parts(&mut meshes, &each);
        }
        // Rents still on their way are never uploaded: their tasks end on their own.
        self.rents_making.clear();
        for body in self.bodies.drain(..).flatten() {
            items(&mut meshes, &body);
        }
        if let Some((_, up)) = self.piece_up.take() {
            items(&mut meshes, &up.items);
        }
        meshes.append(&mut self.stale);
        let funnels = self.funnels.drain(..).chain(self.funnels_up.drain(..));
        meshes.extend(funnels_meshes(&funnels.collect::<Vec<_>>()));
        for deck in self.decks.drain(..).chain(self.decks_up.drain(..)) {
            meshes.extend(deck_meshes(&deck));
        }
        if let Some((berg, growlers)) = self.berg.take() {
            parts(&mut meshes, &berg);
            for growler in &growlers {
                parts(&mut meshes, growler);
            }
        }
        meshes.sort_unstable();
        meshes.dedup();
        for mesh in meshes {
            r.remove_mesh(mesh);
        }
        self.splinter.clear();
        self.chunk.clear();
        self.flotsam.iter_mut().for_each(Vec::clear);
        self.waiting = None;
        for material in [self.flash, self.lip, self.hole, self.ice, self.growler_ice]
            .into_iter()
            .chain(self.own.drain(..))
        {
            r.remove_material(material);
        }
        self.water.free(r);
    }

    /// Her pieces' bodies and decks worked out: uploaded from the next frame on, a piece a frame.
    pub fn take_bodies(&mut self, bodies: Bodies) {
        if let Some((_, up)) = self.piece_up.take() {
            // A piece of the last bodies half uploaded: its stretches' meshes freed with
            // the frame's others (gpu's `free` at the end).
            self.stale.extend(up.items.iter().map(|item| item.mesh));
        }
        // Funnels and decks of the last bodies half uploaded: freed likewise.
        self.stale
            .extend(funnels_meshes(&std::mem::take(&mut self.funnels_up)));
        let decks = std::mem::take(&mut self.decks_up);
        self.stale.extend(decks.iter().flat_map(deck_meshes));
        self.bodies = bodies.pieces.iter().map(|_| None).collect();
        self.waiting = Some(bodies);
    }

    /// Whether every piece of her body is uploaded, so hers is drawn here.
    pub fn bodies_ready(&self) -> bool {
        self.waiting.is_none()
            && self.piece_up.is_none()
            && !self.bodies.is_empty()
            && self.bodies.iter().all(Option::is_some)
    }

    /// The berg and its growlers' meshes, uploaded with their levels as made.
    pub fn take_iceberg(&mut self, r: &mut Renderer, made: &BergMade) {
        let parts = |r: &mut Renderer,
                     (vertices, indices): (&[drawing::DrawVertex], &[u32]),
                     levels: &Option<MeshLevels>,
                     look: MaterialHandle| {
            let Some(levels) = levels else {
                return Vec::new();
            };
            let vertices: &[Vertex] = bytemuck::cast_slice(vertices);
            r.add_mesh_parts_made(vertices, &[indices], levels)
                .into_iter()
                .map(|mesh| (mesh, look))
                .collect::<Parts>()
        };
        let BergMade { berg, levels } = made;
        let main = parts(r, berg.berg_mesh(), &levels[0], self.ice);
        let growlers = (0..berg.planner().floating().len())
            .map(|index| {
                parts(
                    r,
                    berg.growler_mesh(index),
                    &levels[index + 1],
                    self.growler_ice,
                )
            })
            .collect();
        self.berg = Some((main, growlers));
    }

    /// Whether built bodies, decks or rents wait to be uploaded.
    #[cfg(feature = "dev")]
    pub fn uploading(&self) -> bool {
        self.waiting.is_some() || self.piece_up.is_some() || !self.rents_making.is_empty()
    }

    /// Uploads a share of what waits: some stretches of a piece of her body (about
    /// [`UPLOAD_BUDGET`] bytes), or, once every piece is up, one of her funnels, then one of her
    /// collapsing decks, each in its place.
    pub fn upload_some(&mut self, r: &mut Renderer) {
        for mesh in self.stale.drain(..) {
            r.remove_mesh(mesh);
        }
        if let Some((piece, up)) = &mut self.piece_up {
            if up.step(r, Mat4::IDENTITY, &self.paints, UPLOAD_BUDGET) {
                let piece = *piece;
                if let Some((_, mut up)) = self.piece_up.take() {
                    self.bodies[piece] = Some(up.take_items());
                }
            }
            return;
        }
        let Some(mut waiting) = self.waiting.take() else {
            return;
        };
        if let Some(body) = waiting.pieces.pop() {
            self.piece_up = Some((body.piece as usize, body::Uploading::new(body.chunked)));
            self.waiting = Some(waiting);
            return self.upload_some(r);
        }
        if let Some(funnel) = waiting.funnels.get(self.funnels_up.len()) {
            let casing = funnel
                .casing
                .as_ref()
                .map(|casing| body::upload_painted(r, casing, Mat4::IDENTITY, &self.paints))
                .unwrap_or_default();
            let standing = if funnel.standing.is_empty() {
                Vec::new()
            } else {
                body::upload_painted(r, &funnel.standing, Mat4::IDENTITY, &self.paints)
            };
            self.funnels_up.push((casing, standing));
        } else if let Some(deck) = waiting.decks.get(self.decks_up.len()) {
            let items = self.deck_items(r, deck);
            self.decks_up.push(items);
        }
        if self.funnels_up.len() < waiting.funnels.len()
            || self.decks_up.len() < waiting.decks.len()
        {
            self.waiting = Some(waiting);
            return;
        }
        // Every one up: they take the place of the last bodies', whose meshes go.
        let funnels = std::mem::replace(&mut self.funnels, std::mem::take(&mut self.funnels_up));
        let decks = std::mem::replace(&mut self.decks, std::mem::take(&mut self.decks_up));
        self.stale.extend(funnels_meshes(&funnels));
        self.stale.extend(decks.iter().flat_map(deck_meshes));
    }

    fn deck_items(&self, r: &mut Renderer, deck: &DeckMeshes) -> DeckItems {
        let mut painted = |built: &MeshBuilder| {
            if built.is_empty() && built.indoor.as_ref().is_none_or(|b| b.is_empty()) {
                return Vec::new();
            }
            body::upload_painted(r, built, Mat4::IDENTITY, &self.paints)
        };
        DeckItems {
            rim: painted(&deck.rim),
            shards: deck.shards.iter().map(&mut painted).collect(),
            loose: deck.loose.as_ref().map(&mut painted).unwrap_or_default(),
            torn: deck.torn.as_ref().map(&mut painted).unwrap_or_default(),
        }
    }

    /// The rents torn since the last frame begun on their way up, and those whose plating is
    /// shaped and its levels of detail made uploaded: a rent shows a few frames after it is
    /// torn, and no frame waits on it (some 25 ms a rent of the Titanic's; ADR 0085).
    pub fn lay_rents(&mut self, r: &mut Renderer, rents: &gash_rents::GashRents, laid: &[usize]) {
        for &slot in laid {
            let Some(rent) = rents.torn().get(slot) else {
                continue;
            };
            let layers = if rent.inside {
                LAYER_INSIDE
                    | if rent.kept_from_sea() {
                        LAYER_NO_SEA
                    } else {
                        0
                    }
            } else {
                LAYER_OPEN_AIR
            };
            let (tear, making) = (rent.tear, r.lod_making());
            let task = Task::spawn("rent levels", move || {
                let (vertices, triangles) = tear.mesh().to_mesh();
                let kept: Vec<(usize, Vec<u32>)> = triangles
                    .into_iter()
                    .enumerate()
                    .filter(|(_, t)| !t.is_empty())
                    .collect();
                let levels = {
                    let parts: Vec<&[u32]> = kept.iter().map(|(_, t)| t.as_slice()).collect();
                    MeshLevels::of(bytemuck::cast_slice(&vertices), &parts, making)
                };
                RentMade {
                    vertices,
                    kept,
                    levels,
                }
            });
            self.rents_making
                .push_back(RentMaking { slot, layers, task });
        }
        // In the order they were laid, so a slot laid twice ends as its last.
        while self.rents_making.front().is_some_and(|m| m.task.is_done()) {
            let Some(RentMaking { slot, layers, task }) = self.rents_making.pop_front() else {
                break;
            };
            let Some(Ok(made)) = task.take() else {
                continue;
            };
            if self.rents.len() <= slot {
                self.rents.resize_with(slot + 1, || None);
            }
            // The rent laid again in its slot: its old meshes go (ADR 0016).
            if let Some((old, _)) = self.rents[slot].take() {
                for (mesh, _) in old {
                    r.remove_mesh(mesh);
                }
            }
            let mut materials = [self.lip; gash_rents::PAINTS];
            materials[gash_rents::HOLE] = self.hole;
            materials[gash_rents::PLATE] = self.lip;
            let parts: Vec<&[u32]> = made.kept.iter().map(|(_, t)| t.as_slice()).collect();
            let meshes = if made.vertices.is_empty() {
                Vec::new()
            } else {
                r.add_mesh_parts_made(bytemuck::cast_slice(&made.vertices), &parts, &made.levels)
            };
            let parts = meshes
                .into_iter()
                .zip(&made.kept)
                .map(|(mesh, (paint, _))| (mesh, materials[(*paint).min(materials.len() - 1)]))
                .collect();
            self.rents[slot] = Some((parts, layers));
        }
    }

    /// A frame's draw items and lights. `pieces` draws her body piece by piece (once
    /// `bodies_ready`).
    pub fn items(&self, frame: &Frame, out: &mut Vec<DrawItem>, lights: &mut Vec<LocalLight>) {
        if self.bodies_ready() {
            for &(piece, matrix) in &frame.pieces {
                if let Some(Some(items)) = self.bodies.get(piece as usize) {
                    out.extend(items.iter().map(|item| DrawItem {
                        transform: matrix,
                        wet: water::sea_wet(item.layers),
                        ..*item
                    }));
                }
            }
            for shown in &frame.decks {
                let Some(deck) = self.decks.get(shown.deck) else {
                    continue;
                };
                let flash = |item: &DrawItem, transform: Mat4| DrawItem {
                    transform,
                    material: if shown.lit { self.flash } else { item.material },
                    ..*item
                };
                if shown.rim {
                    out.extend(deck.rim.iter().map(|item| flash(item, shown.node)));
                }
                for (shard, place) in deck.shards.iter().zip(&shown.shards) {
                    out.extend(shard.iter().map(|item| flash(item, shown.node * *place)));
                }
                if shown.loose {
                    out.extend(deck.loose.iter().map(|item| flash(item, shown.node)));
                }
                if shown.torn {
                    out.extend(deck.torn.iter().map(|item| flash(item, shown.piece)));
                }
            }
            for shown in &frame.funnels {
                let Some((casing, standing)) = self.funnels.get(shown.funnel) else {
                    continue;
                };
                let at = |transform: Mat4| move |item: &DrawItem| DrawItem { transform, ..*item };
                out.extend(casing.iter().map(at(shown.piece)));
                out.extend(standing.iter().map(at(shown.standing)));
            }
        }

        let place =
            |out: &mut Vec<DrawItem>, parts: &Parts, at: Mat4, layers: u32| {
                out.extend(parts.iter().map(|&(mesh, material)| {
                    DrawItem::new(mesh, material, at).with_layers(layers)
                }));
            };
        for &at in &frame.splinters {
            place(out, &self.splinter, at, LAYER_OPEN_AIR);
        }
        for &at in &frame.chunks {
            place(out, &self.chunk, at, LAYER_OPEN_AIR | LAYER_INSIDE);
        }
        for &(slot, at) in &frame.rents {
            if let Some(Some((parts, layers))) = self.rents.get(slot) {
                place(out, parts, at, *layers);
            }
        }
        for &(piece, at) in &frame.flotsam {
            place(out, &self.flotsam[flotsam_index(piece)], at, LAYER_OPEN_AIR);
        }
        for &(at, inside) in &frame.rings {
            place(out, &self.ring, at, crate::fitted::layers(inside));
        }
        for &(at, inside) in &frame.leaves {
            place(out, &self.leaf, at, crate::fitted::layers(inside));
        }
        for &(at, kind, inside) in &frame.bonuses {
            if let Some(look) = self.bonuses.get(kind) {
                place(
                    out,
                    &look.parts,
                    at * look.fit,
                    crate::fitted::layers(inside),
                );
            }
        }
        if let (Some((at, growlers)), Some((berg, kept))) = (&frame.iceberg, &self.berg) {
            place(out, berg, *at, LAYER_OPEN_AIR);
            for (parts, at) in kept.iter().zip(growlers) {
                place(out, parts, *at, LAYER_OPEN_AIR);
            }
        }

        lights.extend(fire_lights(frame));
    }
}

/// Her fires as Shoal's spots (FurnaceFires' client glue): the fire's out of its mouth, the wash
/// back onto its front, each on `LAYER_INSIDE`, no shadow.
pub fn fire_lights(frame: &Frame) -> impl Iterator<Item = LocalLight> + '_ {
    use drawing::furnace_fires::*;
    frame.fires.iter().flat_map(|fire| {
        let spot = |outer_deg: f32| {
            let outer = (outer_deg * 0.5).to_radians();
            LightKind::Spot {
                inner_cos: (outer * 0.2).cos(),
                outer_cos: outer.cos(),
            }
        };
        let id = FIRST_FIRE_ID + fire.fire as u64 * 2;
        [
            LocalLight {
                id,
                kind: spot(ANGLE),
                position: fire.mouth,
                direction: fire.out,
                color: COLOUR,
                intensity: lumens_to_candela(LUMENS * fire.level),
                range: RANGE,
                radius: 0.3,
                shadow: None,
                layers: LAYER_INSIDE,
            },
            LocalLight {
                id: id + 1,
                kind: spot(WASH_ANGLE),
                position: fire.wash,
                direction: -fire.out,
                color: COLOUR,
                intensity: lumens_to_candela(WASH_LUMENS * fire.level),
                range: WASH_RANGE,
                radius: 0.2,
                shadow: None,
                layers: LAYER_INSIDE,
            },
        ]
    })
}

/// How many sides a bonus's cylinder is drawn with.
const BONUS_SIDES: usize = 24;

/// A kind of bonus as drawn: its pieces, a mesh and a material each, and where they stand from
/// the bonus's foot (`loose_view::bonus_fit`, or `cylinder_fit` for the plain cylinder).
struct BonusLook {
    parts: Parts,
    fit: Mat4,
}

/// Each kind's look: its icon's part (`loose_view::bonus_part`) in her dressing's finishes, its
/// Glow pieces in the kind's coat; else the plain cylinder in its coat. With the meshes uploaded
/// for them, a part's once however many kinds draw it.
fn bonus_looks(
    r: &mut Renderer,
    kinds: &[Arc<BonusKind>],
    coats: &[MaterialHandle],
    finishes: Option<&Finishes>,
) -> (Vec<BonusLook>, Vec<MeshHandle>) {
    use drawing::loose_view::{bonus_fit, bonus_part, cylinder_fit};
    let mut meshes = Vec::new();
    let mut pieces: HashMap<usize, Vec<(Finish, MeshHandle)>> = HashMap::new();
    let mut cylinder = None;
    let mut looks = Vec::with_capacity(kinds.len());
    for (kind, &coat) in kinds.iter().zip(coats) {
        let (radius, height) = (kind.radius as f32, kind.height as f32);
        let modelled = finishes.and_then(|f| Some((f, f.kit.part(&bonus_part(kind))?)));
        let Some((finishes, index)) = modelled else {
            let mesh = *cylinder.get_or_insert_with(|| {
                let mut built = MeshBuilder::new(1);
                built.cylinder(0, Vec3::new(0.0, -0.5, 0.0), 1.0, 1.0, BONUS_SIDES, false);
                let mesh = upload(r, &built, &[coat])[0].0;
                meshes.push(mesh);
                mesh
            });
            looks.push(BonusLook {
                parts: vec![(mesh, coat)],
                fit: cylinder_fit(radius, height),
            });
            continue;
        };
        let part = finishes.kit.at(index);
        let uploaded = pieces.entry(index).or_insert_with(|| {
            part.pieces
                .iter()
                .map(|piece| {
                    let mesh = r.add_mesh_slices(&piece.vertices, &piece.indices);
                    meshes.push(mesh);
                    (piece.finish, mesh)
                })
                .collect()
        });
        let paint = |finish: Finish| match finish {
            Finish::Glow => coat,
            _ => finishes.material(finish, true),
        };
        looks.push(BonusLook {
            parts: uploaded.iter().map(|&(f, mesh)| (mesh, paint(f))).collect(),
            fit: bonus_fit(part.min, part.max, radius, height),
        });
    }
    (looks, meshes)
}

/// A lifebuoy's two paints (Unity's `Lifebuoy` and `LifebuoyBand`), sRGB.
pub const RING_WHITE: [f32; 3] = [0.86, 0.85, 0.8];
pub const RING_BAND: [f32; 3] = [0.7, 0.1, 0.07];

/// Her lifebuoys' size, from the first of her layout's props that is one (Unity's
/// `LooseView`: a ring of the prop's radius less its height, its tube the height); `None` for
/// a ship with none.
pub fn ring_size(layout: &sim::ship_layout::ShipLayout) -> Option<(f32, f32)> {
    layout
        .props
        .iter()
        .find(|prop| prop.kind == drawing::ship_drawing::LIFEBUOY)
        .map(|prop| ((prop.radius - prop.height) as f32, prop.height as f32))
}

/// `loose_view::ring_mesh` as a builder of its two paints, each corner with its own normal.
fn ring_builder(radius: f32, tube: f32) -> MeshBuilder {
    let (points, normals, bands) = drawing::loose_view::ring_mesh(radius, tube);
    let mut built = MeshBuilder::new(2);
    for (paint, band) in bands.iter().enumerate() {
        for triangle in band.chunks(3) {
            let corner = |k: usize| triangle[k] as usize;
            built.curved(
                paint,
                [0, 1, 2].map(|k| points[corner(k)]),
                [0, 1, 2].map(|k| normals[corner(k)]),
                [glam::Vec2::ZERO; 3],
            );
        }
    }
    built
}

fn flotsam_index(piece: Piece) -> usize {
    match piece {
        Piece::Plank => 0,
        Piece::Crate => 1,
        Piece::Chair => 2,
        Piece::Lifebelt => 3,
    }
}

/// A small builder uploaded as one set of corners with a part per paint, each part in the
/// material of its paint; nothing for nothing drawn.
fn upload(r: &mut Renderer, built: &MeshBuilder, materials: &[MaterialHandle]) -> Parts {
    let (vertices, triangles) = built.to_mesh();
    if vertices.is_empty() {
        return Vec::new();
    }
    let vertices: &[Vertex] = bytemuck::cast_slice(&vertices);
    let kept: Vec<(usize, &[u32])> = triangles
        .iter()
        .enumerate()
        .filter(|(_, t)| !t.is_empty())
        .map(|(paint, t)| (paint, t.as_slice()))
        .collect();
    let parts: Vec<&[u32]> = kept.iter().map(|(_, t)| *t).collect();
    r.add_mesh_parts(vertices, &parts)
        .into_iter()
        .zip(&kept)
        .map(|(mesh, (paint, _))| (mesh, materials[(*paint).min(materials.len() - 1)]))
        .collect()
}
